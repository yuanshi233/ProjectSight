use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::mvp::{ScanError, ScanReport};

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn to_json_pretty(report: &ScanReport) -> Result<String, ScanError> {
    to_json_pretty_value(report)
}

pub fn to_json_pretty_value<T: serde::Serialize>(value: &T) -> Result<String, ScanError> {
    let mut json = serde_json::to_string_pretty(value).map_err(|error| {
        ScanError::new(
            "report_serialize_failed",
            "<memory>",
            format!("无法序列化报告: {error}"),
        )
    })?;
    json.push('\n');
    Ok(json)
}

pub fn write_report(path: impl AsRef<Path>, report: &ScanReport) -> Result<(), ScanError> {
    write_json_new(path, report)
}

pub fn write_json_new(
    path: impl AsRef<Path>,
    value: &impl serde::Serialize,
) -> Result<(), ScanError> {
    let path = path.as_ref();
    let json = to_json_pretty_value(value)?;
    let parent = existing_parent(path)?;
    reject_existing_or_linked_target(path)?;

    let (temporary_path, mut temporary) = create_temporary(&parent, path)?;
    let result = write_temporary(&mut temporary, json.as_bytes(), path);
    drop(temporary);

    if let Err(error) = result {
        let _ = fs::remove_file(&temporary_path);
        return Err(error);
    }
    let published = fs::hard_link(&temporary_path, path).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            ScanError::new(
                "report_exists",
                path.display().to_string(),
                "报告路径已存在，拒绝覆盖",
            )
        } else {
            io_error("report_publish_failed", path, error)
        }
    });
    // Publishing is final even if the temporary name cannot be removed.
    let _ = fs::remove_file(&temporary_path);
    published
}

fn existing_parent(path: &Path) -> Result<PathBuf, ScanError> {
    let file_name = path.file_name().ok_or_else(|| {
        ScanError::new(
            "report_path_invalid",
            path.display().to_string(),
            "报告路径必须包含文件名",
        )
    })?;
    if file_name.is_empty() {
        return Err(ScanError::new(
            "report_path_invalid",
            path.display().to_string(),
            "报告路径必须包含文件名",
        ));
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let metadata = fs::metadata(parent).map_err(|error| {
        let code = if error.kind() == io::ErrorKind::NotFound {
            "report_parent_missing"
        } else {
            "report_parent_unavailable"
        };
        io_error(code, parent, error)
    })?;
    if !metadata.is_dir() {
        return Err(ScanError::new(
            "report_parent_not_directory",
            parent.display().to_string(),
            "报告父路径不是目录",
        ));
    }
    Ok(parent.to_path_buf())
}

fn reject_existing_or_linked_target(path: &Path) -> Result<(), ScanError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(ScanError::new(
            "report_is_symlink",
            path.display().to_string(),
            "报告路径是符号链接，拒绝跟随或覆盖",
        )),
        Ok(_) => Err(ScanError::new(
            "report_exists",
            path.display().to_string(),
            "报告路径已存在，拒绝覆盖",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_error("report_target_unavailable", path, error)),
    }
}

fn create_temporary(parent: &Path, target: &Path) -> Result<(PathBuf, fs::File), ScanError> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    for _ in 0..128 {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary_path = parent.join(format!(
            ".projectsight-report-{}-{nonce}-{sequence}.tmp",
            std::process::id()
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
        {
            Ok(file) => return Ok((temporary_path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(io_error("report_temp_create_failed", target, error));
            }
        }
    }
    Err(ScanError::new(
        "report_temp_create_failed",
        target.display().to_string(),
        "无法分配唯一的报告临时文件",
    ))
}

fn write_temporary(temporary: &mut fs::File, json: &[u8], target: &Path) -> Result<(), ScanError> {
    temporary
        .write_all(json)
        .and_then(|()| temporary.flush())
        .and_then(|()| temporary.sync_all())
        .map_err(|error| io_error("report_write_failed", target, error))
}

fn io_error(code: &str, path: &Path, error: io::Error) -> ScanError {
    ScanError::new(
        code,
        path.display().to_string(),
        format!("报告文件操作失败: {error}"),
    )
}
