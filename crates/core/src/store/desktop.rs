use std::ffi::{OsStr, OsString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr;

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use crate::mvp::{ScanError, ScanReport};
use crate::mvp_windows::{File, Identity, PinnedDirectory, sqlite_file_matches};

use super::{
    DESKTOP_DATABASE_NAME, database_error, database_path, database_runtime, desktop_path_parts,
    prepare_append, query_history_page, query_report_record, read_committed, save_on_connection,
    sql_error, validate_history_page, validate_report_id,
};

const SQLITE_FCNTL_FILE_POINTER: c_int = 7;
const LOCK_TIMEOUT_MS: u32 = 5_000;
const MAX_PREVIEW_DATABASE_BYTES: u64 = 1024 * 1024 * 1024;

unsafe extern "C" {
    fn sqlite3_file_control(
        database: *mut c_void,
        database_name: *const c_char,
        operation: c_int,
        argument: *mut c_void,
    ) -> c_int;
}

pub(super) fn append(
    path: &Path,
    report: &ScanReport,
    project_key: Option<&str>,
) -> Result<i64, ScanError> {
    append_inner(path, report, project_key, |_| Ok(()))
}

fn append_inner(
    path: &Path,
    report: &ScanReport,
    project_key: Option<&str>,
    mut before_publish: impl FnMut(&Path) -> Result<(), ScanError>,
) -> Result<i64, ScanError> {
    let runtime = database_runtime(path)?;
    let (json, timestamp) = prepare_append(path, report)?;
    let locked = LockedDirectory::open(path)?;
    let source = locked.open_source(path)?;
    let (stage_file, stage_name) = locked.directory.create_stage(path)?;
    let stage = StageFile::new(&locked.directory, stage_file, stage_name, path);

    let source_identity = match source {
        Some((source, identity)) => {
            let _ = source.copy_to(stage.guard(), path)?;
            if source.identity(path)? != identity {
                return Err(database_error(
                    "database_source_changed",
                    path,
                    "源数据库在快照期间发生变化，已放弃写入",
                ));
            }
            Some(identity)
        }
        None => None,
    };
    let stage_identity = stage.identity(path)?;

    let result = runtime.block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(&stage.path)
            .create_if_missing(false);
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|error| sql_error("database_open_failed", path, error))?;
        let operation = async {
            verify_open_handle(&mut connection, &stage_identity, path).await?;
            sqlx::raw_sql(
                "PRAGMA locking_mode = EXCLUSIVE;
                 PRAGMA journal_mode = MEMORY;
                 PRAGMA synchronous = FULL;
                 PRAGMA trusted_schema = OFF;",
            )
            .execute(&mut connection)
            .await
            .map_err(|error| sql_error("database_open_failed", path, error))?;
            let id =
                save_on_connection(&mut connection, path, report, &json, timestamp, project_key)
                    .await?;
            let checks: Vec<String> = sqlx::query_scalar("PRAGMA quick_check")
                .fetch_all(&mut connection)
                .await
                .map_err(|error| sql_error("database_integrity_failed", path, error))?;
            if checks.len() != 1 || checks[0] != "ok" {
                return Err(database_error(
                    "database_integrity_failed",
                    path,
                    "暂存数据库完整性检查未通过，未发布结果",
                ));
            }
            Ok(id)
        }
        .await;
        let closed = connection.close().await;
        match (operation, closed) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(sql_error("database_close_failed", path, error)),
            (Ok(id), Ok(())) => Ok(id),
        }
    })?;

    stage.flush(path)?;
    before_publish(path)?;
    locked.verify_final(path, source_identity.as_ref())?;
    stage.publish(path, OsStr::new(DESKTOP_DATABASE_NAME))?;
    Ok(result)
}

pub(super) fn list(
    path: &Path,
    before: Option<i64>,
    limit: u32,
) -> Result<Vec<super::ScanHistoryEntry>, ScanError> {
    validate_history_page(path, before, limit)?;
    let locked = LockedDirectory::open(path)?;
    let source = locked.open_source(path)?;
    let Some((source, identity)) = source else {
        return Ok(Vec::new());
    };
    let (stage_file, stage_name) = locked.directory.create_stage(path)?;
    let stage = StageFile::new(&locked.directory, stage_file, stage_name, path);
    let _ = source.copy_to(stage.guard(), path)?;
    if source.identity(path)? != identity {
        return Err(database_error(
            "database_source_changed",
            path,
            "源数据库在快照期间发生变化，已放弃读取",
        ));
    }
    drop(source);
    let stage_identity = stage.identity(path)?;
    let runtime = database_runtime(path)?;
    let result = runtime.block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(&stage.path)
            .read_only(true)
            .immutable(true);
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|error| sql_error("database_open_failed", path, error))?;
        let operation = async {
            verify_open_handle(&mut connection, &stage_identity, path).await?;
            read_committed(&mut connection, path, async |connection| {
                query_history_page(connection, path, before, limit).await
            })
            .await
        }
        .await;
        let closed = connection.close().await;
        match (operation, closed) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(sql_error("database_close_failed", path, error)),
            (Ok(value), Ok(())) => Ok(value),
        }
    })?;
    stage.discard(path)?;
    Ok(result)
}

pub(super) fn load(path: &Path, id: i64) -> Result<ScanReport, ScanError> {
    load_with_project(path, id).map(|(report, _)| report)
}

pub(super) fn load_with_project(
    path: &Path,
    id: i64,
) -> Result<(ScanReport, Option<String>), ScanError> {
    validate_report_id(path, id)?;
    let locked = LockedDirectory::open(path)?;
    let source = locked.open_source(path)?;
    let Some((source, identity)) = source else {
        return Err(database_error(
            "database_report_not_found",
            path,
            "找不到指定的历史扫描报告",
        ));
    };
    let (stage_file, stage_name) = locked.directory.create_stage(path)?;
    let stage = StageFile::new(&locked.directory, stage_file, stage_name, path);
    let _ = source.copy_to(stage.guard(), path)?;
    if source.identity(path)? != identity {
        return Err(database_error(
            "database_source_changed",
            path,
            "源数据库在快照期间发生变化，已放弃读取",
        ));
    }
    drop(source);
    let stage_identity = stage.identity(path)?;
    let runtime = database_runtime(path)?;
    let record = runtime.block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(&stage.path)
            .read_only(true)
            .immutable(true);
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|error| sql_error("database_open_failed", path, error))?;
        let operation = async {
            verify_open_handle(&mut connection, &stage_identity, path).await?;
            read_committed(&mut connection, path, async |connection| {
                query_report_record(connection, path, id).await
            })
            .await
        }
        .await;
        let closed = connection.close().await;
        match (operation, closed) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(sql_error("database_close_failed", path, error)),
            (Ok(value), Ok(())) => Ok(value),
        }
    })?;
    stage.discard(path)?;
    record.ok_or_else(|| {
        database_error(
            "database_report_not_found",
            path,
            "找不到指定的历史扫描报告",
        )
    })
}

struct LockedDirectory {
    directory: PinnedDirectory,
    _lock: crate::mvp_windows::StoreMutex,
}

impl LockedDirectory {
    fn open(path: &Path) -> Result<Self, ScanError> {
        let database = database_path(path)?;
        let (parent, name) = desktop_path_parts(&database)?;
        if name != OsStr::new(DESKTOP_DATABASE_NAME) {
            return Err(database_error(
                "database_path_invalid",
                path,
                "桌面预览数据库必须使用固定文件名",
            ));
        }
        let directory = PinnedDirectory::open(parent).map_err(|error| {
            let code = match error.code.as_str() {
                "root_missing" => "database_parent_missing",
                "root_not_directory" => "database_parent_not_directory",
                _ => error.code.as_str(),
            };
            database_error(code, path, error.message)
        })?;
        let lock = directory.lock(path, LOCK_TIMEOUT_MS)?;
        directory.cleanup_stages(path)?;
        Ok(Self {
            directory,
            _lock: lock,
        })
    }

    fn open_source(&self, path: &Path) -> Result<Option<(File, Identity)>, ScanError> {
        self.validate_sidecars(path)?;
        let file = match self
            .directory
            .open_existing_file(OsStr::new(DESKTOP_DATABASE_NAME), path)?
        {
            Some(file) => file,
            None => return Ok(None),
        };
        let identity = file.identity(path)?;
        if identity.links != 1 {
            return Err(database_error(
                "database_multiple_links",
                path,
                "桌面预览数据库必须只有一个硬链接",
            ));
        }
        if identity.length > MAX_PREVIEW_DATABASE_BYTES {
            return Err(database_error(
                "database_too_large",
                path,
                "桌面预览数据库超过快照写入大小上限",
            ));
        }
        let header = file.read_prefix(20, path)?;
        if header.len() >= 20 && (header[18] == 2 || header[19] == 2) {
            return Err(database_error(
                "database_wal_unsupported",
                path,
                "桌面预览不支持 WAL 模式数据库，已保留原文件",
            ));
        }
        Ok(Some((file, identity)))
    }

    fn validate_sidecars(&self, path: &Path) -> Result<(), ScanError> {
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        for suffix in ["-journal", "-wal", "-shm"] {
            let name = format!("{DESKTOP_DATABASE_NAME}{suffix}");
            let sidecar_path = parent.join(&name);
            let Some(sidecar) = self
                .directory
                .open_existing_file(OsStr::new(&name), &sidecar_path)?
            else {
                continue;
            };
            let identity = sidecar.identity(&sidecar_path)?;
            if identity.links != 1 {
                return Err(database_error(
                    "database_multiple_links",
                    &sidecar_path,
                    "预览数据库辅助文件必须只有一个硬链接",
                ));
            }
            if identity.length != 0 {
                let (code, message) = if suffix == "-wal" {
                    (
                        "database_wal_unsupported",
                        "桌面预览数据库存在 WAL 文件，已保留原文件",
                    )
                } else {
                    (
                        "database_recovery_required",
                        "桌面预览数据库存在未清理的事务辅助文件，已保留原文件",
                    )
                };
                return Err(database_error(code, path, message));
            }
        }
        Ok(())
    }

    fn verify_final(&self, path: &Path, expected: Option<&Identity>) -> Result<(), ScanError> {
        let current = self
            .directory
            .open_existing_file(OsStr::new(DESKTOP_DATABASE_NAME), path)?;
        match (expected, current) {
            (None, None) => Ok(()),
            (Some(expected), Some(current)) => {
                let actual = current.identity(path)?;
                if actual == *expected && actual.links == 1 {
                    Ok(())
                } else {
                    Err(database_error(
                        "database_target_changed",
                        path,
                        "扫描历史数据库在发布前发生变化，未替换该文件",
                    ))
                }
            }
            _ => Err(database_error(
                "database_target_changed",
                path,
                "扫描历史数据库在发布前出现或消失，未替换该路径",
            )),
        }
    }
}

struct StageFile<'a> {
    directory: &'a PinnedDirectory,
    file: Option<File>,
    expected: Option<Identity>,
    name: OsString,
    path: PathBuf,
    finished: bool,
}

impl<'a> StageFile<'a> {
    fn new(directory: &'a PinnedDirectory, file: File, name: OsString, path_hint: &Path) -> Self {
        let parent = path_hint.parent().unwrap_or_else(|| Path::new("."));
        Self {
            directory,
            file: Some(file),
            expected: None,
            path: parent.join(&name),
            name,
            finished: false,
        }
    }

    fn identity(&self, path_hint: &Path) -> Result<Identity, ScanError> {
        self.file
            .as_ref()
            .expect("stage guard remains open")
            .identity(path_hint)
    }

    fn guard(&self) -> &File {
        self.file.as_ref().expect("stage guard remains open")
    }

    fn flush(&self, path_hint: &Path) -> Result<(), ScanError> {
        self.file
            .as_ref()
            .expect("stage guard remains open")
            .flush(path_hint)
    }

    fn discard(mut self, path_hint: &Path) -> Result<(), ScanError> {
        let identity = self.identity(path_hint)?;
        self.expected = Some(identity);
        let _ = self.file.take();
        let file = self
            .directory
            .reopen_stage_for_delete(&self.name, path_hint, &identity)?;
        file.mark_delete(path_hint)?;
        self.finished = true;
        Ok(())
    }

    fn publish(mut self, path_hint: &Path, final_name: &OsStr) -> Result<(), ScanError> {
        let identity = self.identity(path_hint)?;
        self.expected = Some(identity);
        let _ = self.file.take();
        let file = self
            .directory
            .reopen_stage_for_delete(&self.name, path_hint, &identity)?;
        match self.directory.rename_over(&file, final_name, path_hint) {
            Ok(()) => {
                self.finished = true;
                Ok(())
            }
            Err(error) => {
                drop(file);
                if let Ok(delete) = self
                    .directory
                    .reopen_stage_for_delete(&self.name, path_hint, &identity)
                {
                    let _ = delete.mark_delete(path_hint);
                }
                Err(error)
            }
        }
    }
}

impl Drop for StageFile<'_> {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        if let Some(file) = self.file.take()
            && self.expected.is_none()
        {
            self.expected = file.identity(&self.path).ok();
        }
        if let Some(identity) = self.expected
            && let Ok(file) = self
                .directory
                .reopen_stage_for_delete(&self.name, &self.path, &identity)
        {
            let _ = file.mark_delete(&self.path);
        }
    }
}

async fn verify_open_handle(
    connection: &mut SqliteConnection,
    expected: &Identity,
    path: &Path,
) -> Result<(), ScanError> {
    let mut locked = connection
        .lock_handle()
        .await
        .map_err(|error| sql_error("database_identity_unavailable", path, error))?;
    let raw = locked.as_raw_handle().as_ptr().cast::<c_void>();
    let mut os_file = ptr::null_mut::<c_void>();
    // SAFETY: SQLite is locked, name is a static NUL-terminated string, and os_file is writable.
    let code = unsafe {
        sqlite3_file_control(
            raw,
            c"main".as_ptr(),
            SQLITE_FCNTL_FILE_POINTER,
            (&mut os_file as *mut *mut c_void).cast(),
        )
    };
    drop(locked);
    if code != 0 || os_file.is_null() {
        return Err(database_error(
            "database_identity_unavailable",
            path,
            "SQLite 未暴露主数据库文件对象",
        ));
    }
    if !sqlite_file_matches(os_file, expected, path)? {
        return Err(database_error(
            "database_identity_changed",
            path,
            "SQLite 打开的文件对象与受限校验对象不一致，已中止操作",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::mvp::{MVP_SCHEMA_VERSION, MVP_TOOL_VERSION, ScanReport, ScanSummary};
    use crate::store;

    use super::*;

    fn scratch(label: &str) -> PathBuf {
        static NEXT_SCRATCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let sequence = NEXT_SCRATCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "projectsight-desktop-store-{label}-{}-{nonce}-{sequence}",
            std::process::id(),
        ));
        fs::create_dir(&path).unwrap();
        path
    }

    fn report() -> ScanReport {
        ScanReport {
            schema_version: MVP_SCHEMA_VERSION.to_owned(),
            tool_version: MVP_TOOL_VERSION.to_owned(),
            mode: "scan".to_owned(),
            summary: ScanSummary {
                directories: 1,
                files: 0,
                bytes: 0,
                text_files: 0,
                binary_files: 0,
                unreadable_files: 0,
                skipped_entries: 0,
                physical_lines: 0,
                findings: 0,
                errors: 0,
                complete: true,
            },
            extensions: Vec::new(),
            findings: Vec::new(),
            duplicates: Vec::new(),
            errors: Vec::new(),
            limitations: vec!["race test".to_owned()],
        }
    }

    #[test]
    fn replacement_before_publish_is_rejected_and_preserves_the_replacement() {
        let root = scratch("race");
        let directory = root.join("desktop");
        store::prepare_desktop_data_dir(&directory).unwrap();
        let database = directory.join(DESKTOP_DATABASE_NAME);
        append(&database, &report(), None).unwrap();

        let replacement = root.join("replacement.sqlite3");
        store::save_scan_report(&replacement, &report()).unwrap();
        let replacement_before = fs::read(&replacement).unwrap();

        let error = append_inner(&database, &report(), None, |target| {
            fs::remove_file(target).unwrap();
            fs::hard_link(&replacement, target).unwrap();
            Ok(())
        })
        .unwrap_err();
        assert_eq!(error.code, "database_target_changed");
        assert_eq!(fs::read(&replacement).unwrap(), replacement_before);

        let mut names: Vec<_> = fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, [OsString::from(DESKTOP_DATABASE_NAME)]);
        let _ = fs::remove_dir_all(root);
    }
}
