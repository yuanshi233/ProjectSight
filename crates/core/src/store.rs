use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use crate::mvp::{ScanError, ScanReport};
use crate::report::to_json_pretty;

const PREVIEW_SCHEMA_VERSION: i64 = 1;

/// Appends one complete report to an explicitly selected Preview database.
///
/// This is an isolated preview format, not the T02 product persistence schema.
pub fn save_scan_report(db_path: impl AsRef<Path>, report: &ScanReport) -> Result<(), ScanError> {
    let path = db_path.as_ref();
    if path.file_name().is_none() || has_directory_suffix(path) {
        return Err(database_error(
            "database_path_invalid",
            path,
            "数据库路径必须包含文件名",
        ));
    }
    // Give SQLite a filesystem path, even when the relative name resembles a URI.
    let absolute;
    let database = if path.is_absolute() {
        path
    } else {
        #[cfg(unix)]
        let resolved = std::env::current_dir().map(|directory| directory.join(path));
        #[cfg(not(unix))]
        let resolved = std::path::absolute(path);
        absolute = resolved.map_err(|error| sql_error("database_open_failed", path, error))?;
        absolute.as_path()
    };
    validate_database_path(database, path)?;
    let json = to_json_pretty(report)?;
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(database_error(
            "database_runtime_conflict",
            path,
            "不能在已有 Tokio runtime 内同步保存报告",
        ));
    }
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| {
            database_error(
                "database_timestamp_failed",
                path,
                format!("无法生成报告时间戳: {error}"),
            )
        })?
        .as_nanos();
    let timestamp = i64::try_from(timestamp).map_err(|_| {
        database_error(
            "database_timestamp_failed",
            path,
            "报告时间戳超出 SQLite 整数范围",
        )
    })?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|error| sql_error("database_runtime_failed", path, error))?;
    runtime.block_on(save(database, path, report, &json, timestamp))
}

async fn save(
    database: &Path,
    path: &Path,
    report: &ScanReport,
    json: &str,
    timestamp: i64,
) -> Result<(), ScanError> {
    let options = SqliteConnectOptions::new()
        .filename(database)
        .create_if_missing(true)
        .foreign_keys(true);
    let mut connection = SqliteConnection::connect_with(&options)
        .await
        .map_err(|error| sql_error("database_open_failed", path, error))?;
    let result = save_on_connection(&mut connection, path, report, json, timestamp).await;
    let close = connection.close().await;
    result?;
    close.map_err(|error| sql_error("database_close_failed", path, error))
}

async fn save_on_connection(
    connection: &mut SqliteConnection,
    path: &Path,
    report: &ScanReport,
    json: &str,
    timestamp: i64,
) -> Result<(), ScanError> {
    // Reserve the writer before reading the schema so SQLite can wait for other writers.
    let mut transaction = connection
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|error| sql_error("database_transaction_failed", path, error))?;
    let result = async {
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut *transaction)
            .await
            .map_err(|error| sql_error("database_schema_read_failed", path, error))?;
        match version {
            0 => migrate(&mut transaction, path).await?,
            PREVIEW_SCHEMA_VERSION => {}
            newer if newer > PREVIEW_SCHEMA_VERSION => {
                return Err(database_error(
                    "database_newer_schema",
                    path,
                    format!("数据库 schema 版本 {newer} 高于支持的版本 {PREVIEW_SCHEMA_VERSION}"),
                ));
            }
            _ => {
                return Err(database_error(
                    "database_schema_invalid",
                    path,
                    format!("数据库 schema 版本 {version} 无效"),
                ));
            }
        }

        sqlx::query(
            "INSERT INTO preview_runs
                (created_at_unix_ns, schema_version, tool_version, report_json)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(timestamp)
        .bind(&report.schema_version)
        .bind(&report.tool_version)
        .bind(json)
        .execute(&mut *transaction)
        .await
        .map_err(|error| sql_error("database_insert_failed", path, error))?;
        Ok(())
    }
    .await;

    match result {
        Ok(()) => transaction
            .commit()
            .await
            .map_err(|error| sql_error("database_commit_failed", path, error)),
        Err(error) => {
            transaction
                .rollback()
                .await
                .map_err(|rollback| sql_error("database_rollback_failed", path, rollback))?;
            Err(error)
        }
    }
}

async fn migrate(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    path: &Path,
) -> Result<(), ScanError> {
    let has_existing_schema: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sqlite_schema)")
            .fetch_one(&mut **transaction)
            .await
            .map_err(|error| sql_error("database_schema_read_failed", path, error))?;
    if has_existing_schema {
        return Err(database_error(
            "database_schema_invalid",
            path,
            "版本为 0 的数据库已有 schema，拒绝初始化为 Preview 数据库",
        ));
    }

    sqlx::query(
        "CREATE TABLE preview_runs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            created_at_unix_ns INTEGER NOT NULL,
            schema_version TEXT NOT NULL,
            tool_version TEXT NOT NULL,
            report_json TEXT NOT NULL
        )",
    )
    .execute(&mut **transaction)
    .await
    .map_err(|error| sql_error("database_migration_failed", path, error))?;
    sqlx::query("PRAGMA user_version = 1")
        .execute(&mut **transaction)
        .await
        .map_err(|error| sql_error("database_migration_failed", path, error))?;
    Ok(())
}

fn validate_database_path(database: &Path, path: &Path) -> Result<(), ScanError> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    match fs::metadata(database.parent().unwrap_or(database)) {
        Ok(metadata) if !metadata.is_dir() => {
            return Err(database_error(
                "database_parent_not_directory",
                parent,
                "数据库父路径不是目录",
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(sql_error("database_parent_missing", parent, error));
        }
        Err(error) => return Err(sql_error("database_parent_unavailable", parent, error)),
    }
    match fs::symlink_metadata(database) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(database_error(
            "database_is_symlink",
            path,
            "数据库路径是符号链接，拒绝跟随",
        )),
        Ok(metadata) if !metadata.is_file() => Err(database_error(
            "database_not_file",
            path,
            "数据库路径不是普通文件",
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(sql_error("database_target_unavailable", path, error)),
    }
}

fn has_directory_suffix(path: &Path) -> bool {
    // Path::file_name ignores trailing separators and dot components.
    let bytes = path.as_os_str().as_encoded_bytes();
    let native_separator = std::path::MAIN_SEPARATOR as u8;
    bytes.ends_with(b"/")
        || bytes.ends_with(b"/.")
        || bytes.ends_with(&[native_separator])
        || bytes.ends_with(&[native_separator, b'.'])
}

fn database_error(code: &str, path: &Path, message: impl Into<String>) -> ScanError {
    ScanError::new(code, path.display().to_string(), message)
}

fn sql_error(code: &str, path: &Path, error: impl std::fmt::Display) -> ScanError {
    database_error(code, path, format!("SQLite 操作失败: {error}"))
}
