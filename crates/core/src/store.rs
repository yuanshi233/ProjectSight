use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use crate::mvp::{MVP_SCHEMA_VERSION, ScanError, ScanReport, ScanSummary};
use crate::report::to_json_pretty;

const PREVIEW_SCHEMA_VERSION: i64 = 1;
const MAX_HISTORY_PAGE: u32 = 100;
const MAX_REPORT_BYTES: i64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScanHistoryEntry {
    pub id: i64,
    pub created_at: String,
    pub summary: ScanSummary,
}

/// Appends one complete report to an explicitly selected Preview database.
///
/// This is an isolated preview format, not the T02 product persistence schema.
pub fn save_scan_report(db_path: impl AsRef<Path>, report: &ScanReport) -> Result<(), ScanError> {
    append_scan_report(db_path, report).map(|_| ())
}

/// Appends a Preview report and returns its committed record ID.
pub fn append_scan_report(
    db_path: impl AsRef<Path>,
    report: &ScanReport,
) -> Result<i64, ScanError> {
    let path = db_path.as_ref();
    let database = database_path(path)?;
    validate_database_path(&database, path)?;
    let json = to_json_pretty(report)?;
    let runtime = database_runtime(path)?;
    if json.len() > MAX_REPORT_BYTES as usize {
        return Err(database_error(
            "database_report_too_large",
            path,
            "报告超过 Preview 存储大小上限",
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
    runtime.block_on(save(&database, path, report, &json, timestamp))
}

/// Lists up to 100 records in descending ID order, exclusively below `before`.
/// A missing database has no history and is not created.
pub fn list_scan_history(
    db_path: impl AsRef<Path>,
    before: Option<i64>,
    limit: u32,
) -> Result<Vec<ScanHistoryEntry>, ScanError> {
    let path = db_path.as_ref();
    if !(1..=MAX_HISTORY_PAGE).contains(&limit) || before.is_some_and(|id| id <= 0) {
        return Err(database_error(
            "database_history_invalid_page",
            path,
            "历史记录页大小必须为 1 至 100，游标必须为正数",
        ));
    }
    let newest_id = before.map_or(i64::MAX, |id| id - 1);
    let page = read_history(path, async |connection| {
        let rows = sqlx::query_as::<_, (i64, Option<String>, Option<String>)>(
            "WITH page AS (
                SELECT id, created_at_unix_ns,
                    CASE WHEN typeof(report_json) = 'text' AND octet_length(report_json) <= ?3
                         THEN report_json END AS data
                FROM main.preview_runs WHERE id <= ?1 ORDER BY id DESC LIMIT ?2
             ), summaries AS (
                SELECT id, created_at_unix_ns,
                    CASE WHEN json_valid(data) THEN
                        CASE WHEN json_extract(data, '$.schema_version') = ?4
                                   AND json_type(data, '$.summary') = 'object'
                             THEN json_extract(data, '$.summary') END
                    END AS summary
                FROM page
             )
             SELECT id,
                CASE WHEN typeof(created_at_unix_ns) = 'integer' AND created_at_unix_ns >= 0
                     THEN strftime('%Y-%m-%dT%H:%M:%S', created_at_unix_ns / 1000000000, 'unixepoch')
                          || printf('.%09dZ', created_at_unix_ns % 1000000000) END,
                CASE WHEN octet_length(summary) <= 4096 THEN summary END
             FROM summaries ORDER BY id DESC",
        )
        .bind(newest_id)
        .bind(limit)
        .bind(MAX_REPORT_BYTES)
        .bind(MVP_SCHEMA_VERSION)
        .fetch_all(connection)
        .await
        .map_err(|error| sql_error("database_history_read_failed", path, error))?;
        rows.into_iter()
            .map(|(id, created_at, summary)| {
                let (Some(created_at), Some(summary)) = (created_at, summary) else {
                    return Err(invalid_report(path));
                };
                if id <= 0 {
                    return Err(invalid_report(path));
                }
                let summary = serde_json::from_str(&summary).map_err(|_| invalid_report(path))?;
                Ok(ScanHistoryEntry {
                    id,
                    created_at,
                    summary,
                })
            })
            .collect()
    })?;
    Ok(page.unwrap_or_default())
}

/// Loads a single committed Preview report by its positive ID.
pub fn load_scan_report(db_path: impl AsRef<Path>, id: i64) -> Result<ScanReport, ScanError> {
    let path = db_path.as_ref();
    if id <= 0 {
        return Err(database_error(
            "database_history_invalid_id",
            path,
            "历史记录 ID 必须为正数",
        ));
    }
    let report = read_history(path, async |connection| {
        let stored = sqlx::query_scalar::<_, Option<String>>(
            "SELECT CASE WHEN typeof(report_json) = 'text' AND octet_length(report_json) <= ?2
                         THEN report_json END
             FROM main.preview_runs WHERE id = ?1",
        )
        .bind(id)
        .bind(MAX_REPORT_BYTES)
        .fetch_optional(connection)
        .await
        .map_err(|error| sql_error("database_history_read_failed", path, error))?;
        stored
            .map(|json| {
                let json = json.ok_or_else(|| invalid_report(path))?;
                let report: ScanReport =
                    serde_json::from_str(&json).map_err(|_| invalid_report(path))?;
                if report.schema_version != MVP_SCHEMA_VERSION {
                    return Err(invalid_report(path));
                }
                Ok(report)
            })
            .transpose()
    })?;
    report.flatten().ok_or_else(|| {
        database_error(
            "database_report_not_found",
            path,
            "找不到指定的历史扫描报告",
        )
    })
}

fn read_history<T>(
    path: &Path,
    read: impl for<'a> AsyncFnOnce(&'a mut SqliteConnection) -> Result<T, ScanError>,
) -> Result<Option<T>, ScanError> {
    let database = database_path(path)?;
    match validate_database_path(&database, path) {
        Ok(false) => return Ok(None),
        Err(error) if error.code == "database_parent_missing" => return Ok(None),
        result => {
            result?;
        }
    }
    database_runtime(path)?.block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(&database)
            .read_only(true)
            .pragma("trusted_schema", "OFF");
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|error| sql_error("database_open_failed", path, error))?;
        let result = async {
            let mut transaction = connection
                .begin()
                .await
                .map_err(|error| sql_error("database_transaction_failed", path, error))?;
            let version = read_schema_version(&mut transaction, path).await?;
            require_preview_schema(version, path)?;
            let value = read(&mut transaction).await?;
            transaction
                .commit()
                .await
                .map_err(|error| sql_error("database_history_read_failed", path, error))?;
            Ok(Some(value))
        }
        .await;
        let _ = connection.close().await;
        result
    })
}

async fn read_schema_version(
    connection: &mut SqliteConnection,
    path: &Path,
) -> Result<i64, ScanError> {
    sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(connection)
        .await
        .map_err(|error| sql_error("database_schema_read_failed", path, error))
}

fn require_preview_schema(version: i64, path: &Path) -> Result<(), ScanError> {
    match version {
        PREVIEW_SCHEMA_VERSION => Ok(()),
        newer if newer > PREVIEW_SCHEMA_VERSION => Err(database_error(
            "database_newer_schema",
            path,
            format!("数据库 schema 版本 {newer} 高于支持的版本 {PREVIEW_SCHEMA_VERSION}"),
        )),
        _ => Err(database_error(
            "database_schema_invalid",
            path,
            format!("数据库 schema 版本 {version} 无效"),
        )),
    }
}

fn invalid_report(path: &Path) -> ScanError {
    database_error(
        "database_report_invalid",
        path,
        "历史报告损坏、版本不受支持或超出读取大小上限",
    )
}

async fn save(
    database: &Path,
    path: &Path,
    report: &ScanReport,
    json: &str,
    timestamp: i64,
) -> Result<i64, ScanError> {
    let options = SqliteConnectOptions::new()
        .filename(database)
        .create_if_missing(true)
        .foreign_keys(true);
    let mut connection = SqliteConnection::connect_with(&options)
        .await
        .map_err(|error| sql_error("database_open_failed", path, error))?;
    let result = save_on_connection(&mut connection, path, report, json, timestamp).await;
    // Wait for shutdown without changing the result of the transaction.
    let _ = connection.close().await;
    result
}

async fn save_on_connection(
    connection: &mut SqliteConnection,
    path: &Path,
    report: &ScanReport,
    json: &str,
    timestamp: i64,
) -> Result<i64, ScanError> {
    // Reserve the writer before reading the schema so SQLite can wait for other writers.
    let mut transaction = connection
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|error| sql_error("database_transaction_failed", path, error))?;
    let result = async {
        let version = read_schema_version(&mut transaction, path).await?;
        match version {
            0 => migrate(&mut transaction, path).await?,
            _ => require_preview_schema(version, path)?,
        }

        let inserted = sqlx::query(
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
        Ok(inserted.last_insert_rowid())
    }
    .await;

    match result {
        Ok(id) => transaction
            .commit()
            .await
            .map(|()| id)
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

fn database_path(path: &Path) -> Result<Cow<'_, Path>, ScanError> {
    if path.file_name().is_none() || has_directory_suffix(path) {
        return Err(database_error(
            "database_path_invalid",
            path,
            "数据库路径必须包含文件名",
        ));
    }
    if path.is_absolute() {
        return Ok(Cow::Borrowed(path));
    }
    // Give SQLite a filesystem path, even when the relative name resembles a URI.
    #[cfg(unix)]
    let resolved = std::env::current_dir().map(|directory| directory.join(path));
    #[cfg(not(unix))]
    let resolved = std::path::absolute(path);
    resolved
        .map(Cow::Owned)
        .map_err(|error| sql_error("database_open_failed", path, error))
}

fn database_runtime(path: &Path) -> Result<tokio::runtime::Runtime, ScanError> {
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(database_error(
            "database_runtime_conflict",
            path,
            "不能在已有 Tokio runtime 内同步访问 Preview 数据库",
        ));
    }
    tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|error| sql_error("database_runtime_failed", path, error))
}

fn validate_database_path(database: &Path, path: &Path) -> Result<bool, ScanError> {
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
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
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
