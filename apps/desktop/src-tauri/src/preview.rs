use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use projectsight_core::{
    ScanError, ScanOptions, ScanReport, ScanSummary, history_diff, history_diff::ReportDiff,
    report, scan, store,
};
use rfd::{AsyncFileDialog, AsyncMessageDialog, MessageButtons, MessageDialogResult};
use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewWindow, Window, WindowEvent, ipc::Channel};

const PAGE_SIZE: u32 = 20;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(125);

#[derive(Debug, Serialize)]
pub(crate) struct PreviewError {
    code: String,
    message: &'static str,
}

impl PreviewError {
    fn new(code: impl Into<String>, message: &'static str) -> Self {
        Self {
            code: code.into(),
            message,
        }
    }

    fn scan(error: ScanError) -> Self {
        let message = match error.code.as_str() {
            "scan_cancelled" => "扫描已取消。",
            "unsupported_platform" | "unsupported_filesystem" => {
                "当前预览仅支持本地 NTFS（Windows）或本地 ext4（Linux）文件夹。"
            }
            "project_overlaps_app_data" => "项目文件夹不能与 ProjectSight 应用数据目录重叠。",
            "project_root_changed" => "项目文件夹已被替换。请重新选择项目文件夹。",
            "app_data_unavailable" => "无法验证应用数据目录。请检查目录权限和文件系统后重新启动。",
            "analysis_incomplete" => "项目扫描不完整，无法发布重复文件分析。",
            "duplicate_verification_failed" => "精确重复文件复核失败，结果未发布。",
            "resource_limit" => "扫描或重复文件复核超过资源预算，结果未发布。",
            _ => "无法在当前预览的受限访问范围内扫描此文件夹。请检查目录、权限和文件系统。",
        };
        Self::new(error.code, message)
    }

    fn storage(error: ScanError) -> Self {
        let message = match error.code.as_str() {
            "database_report_not_found" => "这条扫描记录已不可用。请刷新历史。",
            "database_newer_schema" => "请保留数据库并用支持此数据库版本的 ProjectSight 打开。",
            "database_schema_invalid" => "此版本无法读取该扫描历史数据库。",
            "database_report_invalid" => "历史报告损坏、版本不受支持或超出读取大小上限。",
            "database_recovery_required" => {
                "历史数据库存在未清理的事务辅助文件。原文件已保留，未继续写入。"
            }
            "database_wal_unsupported" => {
                "当前预览不支持 WAL 模式的扫描历史数据库。原文件已保留，未继续写入。"
            }
            "database_source_changed"
            | "database_target_changed"
            | "database_identity_changed"
            | "database_stage_changed" => "扫描历史数据库在操作期间发生变化。已停止并保留原数据。",
            "database_integrity_failed" => "扫描历史数据库完整性检查未通过，未保存本次变化。",
            "database_busy" => "另一个 ProjectSight 进程正在访问扫描历史，请稍后重试。",
            "database_too_large" => {
                "扫描历史数据库超过 1 GiB 快照上限。原文件已保留，请归档或迁移历史后重试。"
            }
            _ => "无法访问扫描历史。请检查应用数据目录的权限、磁盘空间或数据库状态。",
        };
        Self::new(error.code, message)
    }

    fn export(error: ScanError) -> Self {
        let message = match error.code.as_str() {
            "report_exists" | "report_is_symlink" => "目标已存在。请选择一个新文件名。",
            "report_publish_failed" => {
                "无法发布报告。请选择受支持的本地 NTFS 或 ext4 目录，并检查权限和空间。"
            }
            _ => "报告未写入。请检查目标文件夹的权限和磁盘空间。",
        };
        Self::new(error.code, message)
    }
}

type Result<T> = std::result::Result<T, PreviewError>;

#[derive(Clone)]
pub(crate) struct PreviewState {
    data_dir: PathBuf,
    session: Arc<Mutex<Session>>,
}

#[derive(Default)]
struct Session {
    project: Option<scan::PreviewProject>,
    report: Option<Arc<ScanReport>>,
    activity: Option<Activity>,
    close_prompt: bool,
    close_after_work: bool,
}

enum Activity {
    Dialog,
    Background,
    Scanning(Arc<AtomicBool>),
    Publishing,
}

impl Session {
    fn begin_close_prompt(&mut self) -> Option<&'static str> {
        if self.close_prompt || self.close_after_work {
            return None;
        }
        let message = match self.activity.as_ref()? {
            Activity::Dialog => return None,
            Activity::Background => "操作正在进行。是否等待操作结束后退出？",
            Activity::Publishing => "报告正在保存。是否等待保存结束后退出？",
            Activity::Scanning(_) => {
                "是否退出 ProjectSight？仍在运行的扫描将取消。若已开始保存，将等待保存完成。"
            }
        };
        self.close_prompt = true;
        Some(message)
    }

    fn request_cancel(&self) -> Result<()> {
        match &self.activity {
            Some(Activity::Scanning(cancelled)) => {
                cancelled.store(true, Ordering::Release);
                Ok(())
            }
            Some(Activity::Publishing) => {
                Err(PreviewError::new("too_late", "扫描已进入保存阶段。"))
            }
            _ => Err(PreviewError::new("too_late", "当前扫描已结束。")),
        }
    }

    fn begin_publishing(&mut self) -> Result<()> {
        let Some(Activity::Scanning(cancelled)) = &self.activity else {
            return Err(PreviewError::new(
                "worker_failed",
                "扫描状态已失效。请重试。",
            ));
        };
        if cancelled.load(Ordering::Acquire) {
            return Err(PreviewError::new("scan_cancelled", "扫描已取消。"));
        }
        self.activity = Some(Activity::Publishing);
        Ok(())
    }
}

struct Work {
    state: PreviewState,
    app: AppHandle,
}

impl PreviewState {
    pub(crate) fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            session: Arc::default(),
        }
    }

    fn session(&self) -> MutexGuard<'_, Session> {
        self.session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn checked_database(&self) -> Result<PathBuf> {
        let database = self.data_dir.join("scan-preview.sqlite3");
        store::validate_desktop_database(&database).map_err(|error| {
            let message = if error.code == "unsupported_platform" {
                "当前平台尚未提供受限历史存储；当前报告、重复分析和 JSON 导出仍可使用。"
            } else {
                "无法验证应用数据目录或历史文件。请检查目录和文件权限。"
            };
            PreviewError::new(error.code, message)
        })?;
        Ok(database)
    }

    fn begin(&self, app: &AppHandle, activity: Activity) -> Result<Work> {
        let mut session = self.session();
        if session.activity.is_some() || session.close_prompt || session.close_after_work {
            return Err(PreviewError::new("busy", "请等待当前操作结束。"));
        }
        session.activity = Some(activity);
        Ok(Work {
            state: self.clone(),
            app: app.clone(),
        })
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let exit = {
            let mut session = self.state.session();
            session.activity = None;
            session.close_after_work
        };
        if exit {
            self.app.exit(0);
        }
    }
}

#[derive(Serialize)]
pub(crate) struct ProjectSelection {
    name: String,
}

#[derive(Serialize)]
pub(crate) struct Progress {
    files: u64,
    directories: u64,
    bytes: u64,
    skipped_entries: u64,
}

#[derive(Serialize)]
pub(crate) struct ScanOutcome {
    id: Option<String>,
    report: ScanReport,
    history_error: Option<&'static str>,
}

#[derive(Serialize)]
struct HistoryEntry {
    id: String,
    created_at: String,
    project_key: Option<String>,
    summary: ScanSummary,
}

#[derive(Serialize)]
pub(crate) struct HistoryPage {
    entries: Vec<HistoryEntry>,
    next_before: Option<String>,
}

fn record_id(value: &str) -> Result<i64> {
    value
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0 && id.to_string() == value)
        .ok_or_else(|| PreviewError::new("invalid_record", "扫描记录编号无效。"))
}

async fn background<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    // Core's synchronous SQLite API owns its runtime and needs a non-Tokio thread.
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    std::thread::Builder::new()
        .name("projectsight-preview".into())
        .spawn(move || {
            let _ = sender.blocking_send(operation());
        })
        .map_err(|_| PreviewError::new("worker_unavailable", "无法启动后台工作。"))?;
    receiver.recv().await.unwrap_or_else(|| {
        Err(PreviewError::new(
            "worker_failed",
            "后台操作意外结束。请重试。",
        ))
    })
}

#[tauri::command]
pub(crate) async fn choose_preview_project(
    window: WebviewWindow,
    state: State<'_, PreviewState>,
) -> Result<Option<ProjectSelection>> {
    let _work = state.begin(window.app_handle(), Activity::Dialog)?;
    let Some(folder) = AsyncFileDialog::new()
        .set_title("选择用于只读扫描的项目文件夹")
        .set_parent(&window)
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let path = folder.path();
    let Some(name) = path.file_name().and_then(|component| component.to_str()) else {
        return Err(PreviewError::new(
            "invalid_project",
            "请选择一个名称为 Unicode 的本地项目文件夹。",
        ));
    };
    let selection = ProjectSelection {
        name: name.to_owned(),
    };
    let path = path.to_owned();
    let data_dir = state.data_dir.clone();
    state.session().activity = Some(Activity::Background);
    let project = background(move || {
        scan::select_preview_project(&path, &data_dir).map_err(PreviewError::scan)
    })
    .await?;
    let mut session = state.session();
    session.project = Some(project);
    session.report = None;
    Ok(Some(selection))
}

#[tauri::command]
pub(crate) async fn start_preview_scan(
    window: WebviewWindow,
    state: State<'_, PreviewState>,
    progress: Channel<Progress>,
) -> Result<ScanOutcome> {
    start_preview_operation(window, state, progress, false).await
}

#[tauri::command]
pub(crate) async fn start_preview_duplicate_analysis(
    window: WebviewWindow,
    state: State<'_, PreviewState>,
    progress: Channel<Progress>,
) -> Result<ScanOutcome> {
    start_preview_operation(window, state, progress, true).await
}

async fn start_preview_operation(
    window: WebviewWindow,
    state: State<'_, PreviewState>,
    progress: Channel<Progress>,
    analyze_duplicates: bool,
) -> Result<ScanOutcome> {
    let cancelled = Arc::new(AtomicBool::new(false));
    let work = state.begin(window.app_handle(), Activity::Scanning(cancelled.clone()))?;
    let project = state
        .session()
        .project
        .clone()
        .ok_or_else(|| PreviewError::new("project_required", "请先选择项目文件夹。"))?;
    background(move || run_scan(work, &project, &cancelled, &progress, analyze_duplicates)).await
}

fn run_scan(
    work: Work,
    project: &scan::PreviewProject,
    cancelled: &AtomicBool,
    progress: &Channel<Progress>,
    analyze_duplicates: bool,
) -> Result<ScanOutcome> {
    let mut last_update: Option<Instant> = None;
    let publish_progress = |snapshot: scan::ScanProgress| {
        let now = Instant::now();
        if last_update.is_none_or(|last| now.duration_since(last) >= PROGRESS_INTERVAL) {
            last_update = Some(now);
            let _ = progress.send(Progress {
                files: snapshot.files,
                directories: snapshot.directories,
                bytes: snapshot.bytes,
                skipped_entries: snapshot.skipped_entries,
            });
        }
    };
    let report = if analyze_duplicates {
        scan::analyze_selected_preview_project_observed(
            project,
            &work.state.data_dir,
            &ScanOptions::default(),
            cancelled,
            publish_progress,
        )
        .map_err(PreviewError::scan)?
        .report
    } else {
        scan::scan_selected_preview_project_observed(
            project,
            &work.state.data_dir,
            &ScanOptions::default(),
            cancelled,
            publish_progress,
        )
        .map_err(PreviewError::scan)?
    };
    work.state.session().begin_publishing()?;
    let _ = progress.send(Progress {
        files: report.summary.files,
        directories: report.summary.directories,
        bytes: report.summary.bytes,
        skipped_entries: report.summary.skipped_entries,
    });
    let saved = scan::validate_selected_preview_project(project, &work.state.data_dir)
        .map_err(PreviewError::scan)
        .and_then(|()| {
            let project_key = project.storage_key();
            store::append_desktop_scan_report_for_project(
                work.state.checked_database()?,
                &report,
                Some(&project_key),
            )
            .map_err(PreviewError::storage)
        });
    work.state.session().report = Some(Arc::new(report.clone()));
    Ok(ScanOutcome {
        id: saved.as_ref().ok().map(i64::to_string),
        report,
        history_error: saved.err().map(|error| error.message),
    })
}

#[tauri::command]
pub(crate) fn cancel_preview_scan(state: State<'_, PreviewState>) -> Result<()> {
    state.session().request_cancel()
}

#[tauri::command]
pub(crate) async fn list_preview_history(
    window: WebviewWindow,
    state: State<'_, PreviewState>,
    before: Option<String>,
) -> Result<HistoryPage> {
    let before = before.as_deref().map(record_id).transpose()?;
    let work = state.begin(window.app_handle(), Activity::Background)?;
    background(move || {
        let database = work.state.checked_database()?;
        let mut history = store::list_desktop_scan_history(database, before, PAGE_SIZE + 1)
            .map_err(PreviewError::storage)?;
        let next_before = if history.len() > PAGE_SIZE as usize {
            history.pop();
            history.last().map(|entry| entry.id.to_string())
        } else {
            None
        };
        let entries = history
            .into_iter()
            .map(|entry| HistoryEntry {
                id: entry.id.to_string(),
                created_at: entry.created_at,
                project_key: entry.project_key,
                summary: entry.summary,
            })
            .collect();
        Ok(HistoryPage {
            entries,
            next_before,
        })
    })
    .await
}

#[tauri::command]
pub(crate) async fn load_preview_report(
    window: WebviewWindow,
    state: State<'_, PreviewState>,
    id: String,
) -> Result<ScanReport> {
    let id = record_id(&id)?;
    let work = state.begin(window.app_handle(), Activity::Background)?;
    background(move || {
        store::load_desktop_scan_report(work.state.checked_database()?, id)
            .map_err(PreviewError::storage)
    })
    .await
}

#[tauri::command]
pub(crate) async fn compare_preview_reports(
    window: WebviewWindow,
    state: State<'_, PreviewState>,
    previous_id: String,
    current_id: String,
    same_project_confirmed: bool,
) -> Result<ReportDiff> {
    let previous_id = record_id(&previous_id)?;
    let current_id = record_id(&current_id)?;
    let work = state.begin(window.app_handle(), Activity::Background)?;
    background(move || {
        let database = work.state.checked_database()?;
        let (previous, previous_key) =
            store::load_desktop_scan_report_with_project(&database, previous_id)
                .map_err(PreviewError::storage)?;
        let (current, current_key) =
            store::load_desktop_scan_report_with_project(&database, current_id)
                .map_err(PreviewError::storage)?;
        let same_project = match (previous_key.as_deref(), current_key.as_deref()) {
            (Some(previous), Some(current)) => previous == current,
            _ => same_project_confirmed,
        };
        Ok(history_diff::diff_scan_reports(
            &previous,
            &current,
            same_project,
        ))
    })
    .await
}

#[tauri::command]
pub(crate) async fn export_preview_report(
    window: WebviewWindow,
    state: State<'_, PreviewState>,
    id: Option<String>,
) -> Result<bool> {
    let id = id.as_deref().map(record_id).transpose()?;
    let work = state.begin(window.app_handle(), Activity::Dialog)?;
    let current = state.session().report.clone();
    if id.is_none() && current.is_none() {
        return Err(PreviewError::new(
            "report_required",
            "请先运行扫描或打开历史报告。",
        ));
    }
    let Some(file) = AsyncFileDialog::new()
        .set_title("导出 ProjectSight JSON 报告")
        .set_parent(&window)
        .set_file_name("projectsight-report.json")
        .add_filter("JSON", &["json"])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    let path = file.path().to_owned();
    state.session().activity = Some(Activity::Background);
    background(move || {
        let report = match id {
            Some(id) => Arc::new(
                store::load_desktop_scan_report(work.state.checked_database()?, id)
                    .map_err(PreviewError::storage)?,
            ),
            None => current
                .ok_or_else(|| PreviewError::new("report_required", "当前没有可导出的报告。"))?,
        };
        report::write_report(path, &report).map_err(PreviewError::export)?;
        Ok(true)
    })
    .await
}

pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let state = window.state::<PreviewState>().inner().clone();
    let message = {
        let mut session = state.session();
        if session.activity.is_none() && !session.close_prompt && !session.close_after_work {
            return;
        }
        api.prevent_close();
        let Some(message) = session.begin_close_prompt() else {
            return;
        };
        message
    };
    let app = window.app_handle().clone();
    let dialog = AsyncMessageDialog::new()
        .set_title("退出 ProjectSight")
        .set_parent(window)
        .set_buttons(MessageButtons::YesNo)
        .set_description(message);
    tauri::async_runtime::spawn(async move {
        let close = dialog.show().await == MessageDialogResult::Yes;
        let exit = {
            let mut session = state.session();
            session.close_prompt = false;
            if close {
                session.close_after_work = true;
                let _ = session.request_cancel();
            }
            close && session.activity.is_none()
        };
        if exit {
            app.exit(0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_work_allows_one_close_prompt_but_native_dialog_does_not() {
        let mut session = Session {
            activity: Some(Activity::Dialog),
            ..Session::default()
        };
        assert!(session.begin_close_prompt().is_none());
        session.activity = Some(Activity::Background);
        assert!(session.begin_close_prompt().is_some());
        assert!(session.begin_close_prompt().is_none());
    }

    #[test]
    fn accepted_cancel_prevents_publishing() {
        let mut session = Session {
            activity: Some(Activity::Scanning(Arc::default())),
            ..Session::default()
        };
        session.request_cancel().unwrap();
        assert_eq!(
            session.begin_publishing().unwrap_err().code,
            "scan_cancelled"
        );
        assert!(matches!(session.activity, Some(Activity::Scanning(_))));
    }

    #[test]
    fn publishing_rejects_late_cancellation() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let mut session = Session {
            activity: Some(Activity::Scanning(Arc::clone(&cancelled))),
            ..Session::default()
        };
        let prompt = session.begin_close_prompt().unwrap();
        assert!(prompt.contains("若已开始保存，将等待保存完成"));
        session.begin_publishing().unwrap();
        assert_eq!(session.request_cancel().unwrap_err().code, "too_late");
        assert!(!cancelled.load(Ordering::Acquire));
    }
}
