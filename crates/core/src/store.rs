use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use crate::mvp::{MVP_SCHEMA_VERSION, ScanError, ScanReport, ScanSummary};
use crate::report::to_json_pretty;

#[cfg(windows)]
mod desktop;

const PREVIEW_SCHEMA_VERSION: i64 = 2;
const MAX_HISTORY_PAGE: u32 = 100;
const MAX_REPORT_BYTES: i64 = 64 * 1024 * 1024;
#[cfg(windows)]
const DESKTOP_DATABASE_NAME: &str = "scan-preview.sqlite3";

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScanHistoryEntry {
    pub id: i64,
    pub created_at: String,
    pub project_key: Option<String>,
    pub summary: ScanSummary,
}

/// Prepares the final component of the desktop app data directory on local NTFS.
/// Its parent must already exist and every ancestor must pass restricted validation.
#[cfg(windows)]
pub fn prepare_desktop_data_dir(data_dir: &Path) -> Result<(), ScanError> {
    use crate::mvp_windows::Directory;

    let (parent, name) = desktop_path_parts(data_dir)?;
    let directory = Directory::open_root(parent, None)?;
    let opened = directory.open_or_create_directory(name, data_dir)?;
    // Confirm the final name still refers to the directory reached by the handle.
    let reopened = Directory::open_root(data_dir, None)?;
    if opened.object_id(data_dir)? != reopened.object_id(data_dir)? {
        return Err(database_error(
            "app_data_unavailable",
            data_dir,
            "应用数据目录在初始化期间发生变化",
        ));
    }
    Ok(())
}

/// Checks the desktop database and SQLite sidecars that currently exist.
/// This is an advisory preflight; desktop operations re-open through
/// handle-bound staging instead of relying on the earlier check.
#[cfg(windows)]
pub fn validate_desktop_database(database: &Path) -> Result<(), ScanError> {
    use crate::mvp_windows::Directory;
    use std::ffi::OsStr;

    let (parent, name) = desktop_path_parts(database)?;
    if name != OsStr::new(DESKTOP_DATABASE_NAME) {
        return Err(database_error(
            "database_path_invalid",
            database,
            "桌面预览数据库必须使用固定文件名",
        ));
    }
    let directory = Directory::open_root(parent, None)?;
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let name = format!("{DESKTOP_DATABASE_NAME}{suffix}");
        let path = parent.join(&name);
        let file = match directory.open_file(OsStr::new(&name), &path) {
            Ok(file) => file,
            Err(error) if error.code == "root_missing" => continue,
            Err(error) => return Err(error),
        };
        if file.identity(&path)?.links != 1 {
            return Err(database_error(
                "database_multiple_links",
                &path,
                "桌面预览数据库及其辅助文件必须只有一个硬链接",
            ));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn desktop_path_parts(path: &Path) -> Result<(&Path, &std::ffi::OsStr), ScanError> {
    if path.is_absolute()
        && !has_directory_suffix(path)
        && let (Some(parent), Some(name)) = (path.parent(), path.file_name())
    {
        return Ok((parent, name));
    }
    Err(database_error(
        "database_path_invalid",
        path,
        "桌面预览需要绝对本地路径和明确的文件或目录名",
    ))
}

#[cfg(not(windows))]
pub fn prepare_desktop_data_dir(data_dir: &Path) -> Result<(), ScanError> {
    Err(unsupported_desktop_database(data_dir))
}

#[cfg(not(windows))]
pub fn validate_desktop_database(database: &Path) -> Result<(), ScanError> {
    Err(unsupported_desktop_database(database))
}

#[cfg(not(windows))]
fn unsupported_desktop_database(path: &Path) -> ScanError {
    database_error(
        "unsupported_platform",
        path,
        "此平台没有桌面预览数据库的受限文件系统后端",
    )
}

/// Appends one complete report to an explicitly selected Preview database.
///
/// This is an isolated preview format, not the T02 product persistence schema.
pub fn save_scan_report(db_path: impl AsRef<Path>, report: &ScanReport) -> Result<(), ScanError> {
    append_scan_report(db_path, report).map(|_| ())
}

/// Appends a report through the restricted NTFS backend used by the desktop app.
#[cfg(windows)]
pub fn append_desktop_scan_report(
    db_path: impl AsRef<Path>,
    report: &ScanReport,
) -> Result<i64, ScanError> {
    desktop::append(db_path.as_ref(), report, None)
}

#[cfg(windows)]
pub fn append_desktop_scan_report_for_project(
    db_path: impl AsRef<Path>,
    report: &ScanReport,
    project_key: Option<&str>,
) -> Result<i64, ScanError> {
    desktop::append(db_path.as_ref(), report, project_key)
}

#[cfg(not(windows))]
pub fn append_desktop_scan_report(
    db_path: impl AsRef<Path>,
    _report: &ScanReport,
) -> Result<i64, ScanError> {
    Err(unsupported_desktop_database(db_path.as_ref()))
}

#[cfg(not(windows))]
pub fn append_desktop_scan_report_for_project(
    db_path: impl AsRef<Path>,
    _report: &ScanReport,
    _project_key: Option<&str>,
) -> Result<i64, ScanError> {
    Err(unsupported_desktop_database(db_path.as_ref()))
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
    let timestamp = finish_append_payload(path, &json)?;
    runtime.block_on(save(&database, path, report, &json, timestamp, None))
}

#[cfg(windows)]
fn prepare_append(path: &Path, report: &ScanReport) -> Result<(String, i64), ScanError> {
    let json = to_json_pretty(report)?;
    let timestamp = finish_append_payload(path, &json)?;
    Ok((json, timestamp))
}

fn finish_append_payload(path: &Path, json: &str) -> Result<i64, ScanError> {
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
    Ok(timestamp)
}

/// Lists up to 100 records in descending ID order, exclusively below `before`.
/// A missing database has no history and is not created.
pub fn list_scan_history(
    db_path: impl AsRef<Path>,
    before: Option<i64>,
    limit: u32,
) -> Result<Vec<ScanHistoryEntry>, ScanError> {
    let path = db_path.as_ref();
    validate_history_page(path, before, limit)?;
    let page = read_history(path, async |connection| {
        query_history_page(connection, path, before, limit).await
    })?;
    Ok(page.unwrap_or_default())
}

/// Lists history through the restricted NTFS backend used by the desktop app.
#[cfg(windows)]
pub fn list_desktop_scan_history(
    db_path: impl AsRef<Path>,
    before: Option<i64>,
    limit: u32,
) -> Result<Vec<ScanHistoryEntry>, ScanError> {
    desktop::list(db_path.as_ref(), before, limit)
}

#[cfg(not(windows))]
pub fn list_desktop_scan_history(
    db_path: impl AsRef<Path>,
    _before: Option<i64>,
    _limit: u32,
) -> Result<Vec<ScanHistoryEntry>, ScanError> {
    Err(unsupported_desktop_database(db_path.as_ref()))
}

/// Loads a single committed Preview report by its positive ID.
pub fn load_scan_report(db_path: impl AsRef<Path>, id: i64) -> Result<ScanReport, ScanError> {
    let path = db_path.as_ref();
    validate_report_id(path, id)?;
    let report = read_history(path, async |connection| {
        query_report(connection, path, id).await
    })?;
    report.flatten().ok_or_else(|| {
        database_error(
            "database_report_not_found",
            path,
            "找不到指定的历史扫描报告",
        )
    })
}

/// Loads a report together with its opaque project identity key.
pub fn load_scan_report_with_project(
    db_path: impl AsRef<Path>,
    id: i64,
) -> Result<(ScanReport, Option<String>), ScanError> {
    let path = db_path.as_ref();
    validate_report_id(path, id)?;
    let record = read_history(path, async |connection| {
        query_report_record(connection, path, id).await
    })?;
    match record {
        Some(Some((report, project_key))) => Ok((report, project_key)),
        _ => Err(database_error(
            "database_report_not_found",
            path,
            "找不到指定的历史扫描报告",
        )),
    }
}

/// Loads a report through the restricted NTFS backend used by the desktop app.
#[cfg(windows)]
pub fn load_desktop_scan_report(
    db_path: impl AsRef<Path>,
    id: i64,
) -> Result<ScanReport, ScanError> {
    desktop::load(db_path.as_ref(), id)
}

#[cfg(windows)]
pub fn load_desktop_scan_report_with_project(
    db_path: impl AsRef<Path>,
    id: i64,
) -> Result<(ScanReport, Option<String>), ScanError> {
    desktop::load_with_project(db_path.as_ref(), id)
}

#[cfg(not(windows))]
pub fn load_desktop_scan_report(
    db_path: impl AsRef<Path>,
    _id: i64,
) -> Result<ScanReport, ScanError> {
    Err(unsupported_desktop_database(db_path.as_ref()))
}

#[cfg(not(windows))]
pub fn load_desktop_scan_report_with_project(
    db_path: impl AsRef<Path>,
    _id: i64,
) -> Result<(ScanReport, Option<String>), ScanError> {
    Err(unsupported_desktop_database(db_path.as_ref()))
}

fn validate_history_page(path: &Path, before: Option<i64>, limit: u32) -> Result<(), ScanError> {
    if !(1..=MAX_HISTORY_PAGE).contains(&limit) || before.is_some_and(|id| id <= 0) {
        return Err(database_error(
            "database_history_invalid_page",
            path,
            "历史记录页大小必须为 1 至 100，游标必须为正数",
        ));
    }
    Ok(())
}

fn validate_report_id(path: &Path, id: i64) -> Result<(), ScanError> {
    if id <= 0 {
        return Err(database_error(
            "database_history_invalid_id",
            path,
            "历史记录 ID 必须为正数",
        ));
    }
    Ok(())
}

async fn query_history_page(
    connection: &mut SqliteConnection,
    path: &Path,
    before: Option<i64>,
    limit: u32,
) -> Result<Vec<ScanHistoryEntry>, ScanError> {
    let newest_id = before.map_or(i64::MAX, |id| id - 1);
    let project_column = if has_project_key_column(connection, path).await? {
        "project_key"
    } else {
        "NULL"
    };
    let query = format!(
        "WITH page AS (
            SELECT id, created_at_unix_ns,
                CASE WHEN typeof(report_json) = 'text' AND octet_length(report_json) <= ?3
                     THEN report_json END AS data,
                {project_column} AS project_key
            FROM main.preview_runs WHERE id <= ?1 ORDER BY id DESC LIMIT ?2
         ), summaries AS (
            SELECT id, created_at_unix_ns, project_key,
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
                CASE WHEN octet_length(summary) <= 4096 THEN summary END,
                project_key
         FROM summaries ORDER BY id DESC"
    );
    let rows = sqlx::query_as::<_, (i64, Option<String>, Option<String>, Option<String>)>(
        sqlx::AssertSqlSafe(query),
    )
    .bind(newest_id)
    .bind(limit)
    .bind(MAX_REPORT_BYTES)
    .bind(MVP_SCHEMA_VERSION)
    .fetch_all(connection)
    .await
    .map_err(|error| sql_error("database_history_read_failed", path, error))?;
    rows.into_iter()
        .map(|(id, created_at, summary, project_key)| {
            let (Some(created_at), Some(summary)) = (created_at, summary) else {
                return Err(invalid_report(path));
            };
            if id <= 0 {
                return Err(invalid_report(path));
            }
            validate_stored_project_key(path, project_key.as_deref())?;
            let summary = serde_json::from_str(&summary).map_err(|_| invalid_report(path))?;
            Ok(ScanHistoryEntry {
                id,
                created_at,
                project_key,
                summary,
            })
        })
        .collect()
}

async fn query_report(
    connection: &mut SqliteConnection,
    path: &Path,
    id: i64,
) -> Result<Option<ScanReport>, ScanError> {
    query_report_record(connection, path, id)
        .await
        .map(|record| record.map(|(report, _)| report))
}

async fn query_report_record(
    connection: &mut SqliteConnection,
    path: &Path,
    id: i64,
) -> Result<Option<(ScanReport, Option<String>)>, ScanError> {
    let project_column = if has_project_key_column(connection, path).await? {
        "project_key"
    } else {
        "NULL"
    };
    let query = format!(
        "SELECT CASE WHEN typeof(report_json) = 'text' AND octet_length(report_json) <= ?2
                     THEN report_json END,
                {project_column} AS project_key
         FROM main.preview_runs WHERE id = ?1"
    );
    let stored = sqlx::query_as::<_, (Option<String>, Option<String>)>(sqlx::AssertSqlSafe(query))
        .bind(id)
        .bind(MAX_REPORT_BYTES)
        .fetch_optional(connection)
        .await
        .map_err(|error| sql_error("database_history_read_failed", path, error))?;
    stored
        .map(|(json, project_key)| {
            let json = json.ok_or_else(|| invalid_report(path))?;
            validate_stored_project_key(path, project_key.as_deref())?;
            let report: ScanReport =
                serde_json::from_str(&json).map_err(|_| invalid_report(path))?;
            if report.schema_version != MVP_SCHEMA_VERSION {
                return Err(invalid_report(path));
            }
            Ok((report, project_key))
        })
        .transpose()
}

async fn has_project_key_column(
    connection: &mut SqliteConnection,
    path: &Path,
) -> Result<bool, ScanError> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
            SELECT 1 FROM pragma_table_info('preview_runs') WHERE name = 'project_key'
         )",
    )
    .fetch_one(connection)
    .await
    .map_err(|error| sql_error("database_schema_read_failed", path, error))
}

fn validate_stored_project_key(path: &Path, project_key: Option<&str>) -> Result<(), ScanError> {
    if project_key
        .is_some_and(|key| key.len() != 64 || !key.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err(invalid_report(path));
    }
    Ok(())
}

async fn read_committed<T>(
    connection: &mut SqliteConnection,
    path: &Path,
    read: impl for<'a> AsyncFnOnce(&'a mut SqliteConnection) -> Result<T, ScanError>,
) -> Result<T, ScanError> {
    let mut transaction = connection
        .begin()
        .await
        .map_err(|error| sql_error("database_transaction_failed", path, error))?;
    let version = read_schema_version(&mut transaction, path).await?;
    require_read_schema(version, path)?;
    let value = read(&mut transaction).await?;
    transaction
        .commit()
        .await
        .map_err(|error| sql_error("database_history_read_failed", path, error))?;
    Ok(value)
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
        let result = read_committed(&mut connection, path, read).await.map(Some);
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

fn require_read_schema(version: i64, path: &Path) -> Result<(), ScanError> {
    if (1..=PREVIEW_SCHEMA_VERSION).contains(&version) {
        return Ok(());
    }
    if version > PREVIEW_SCHEMA_VERSION {
        return Err(database_error(
            "database_newer_schema",
            path,
            format!("数据库 schema 版本 {version} 高于支持的版本 {PREVIEW_SCHEMA_VERSION}"),
        ));
    }
    Err(database_error(
        "database_schema_invalid",
        path,
        format!("数据库 schema 版本 {version} 无效"),
    ))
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
    project_key: Option<&str>,
) -> Result<i64, ScanError> {
    let options = SqliteConnectOptions::new()
        .filename(database)
        .create_if_missing(true)
        .foreign_keys(true);
    let mut connection = SqliteConnection::connect_with(&options)
        .await
        .map_err(|error| sql_error("database_open_failed", path, error))?;
    let result =
        save_on_connection(&mut connection, path, report, json, timestamp, project_key).await;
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
    project_key: Option<&str>,
) -> Result<i64, ScanError> {
    validate_stored_project_key(path, project_key)
        .map_err(|_| database_error("database_project_key_invalid", path, "项目身份键无效"))?;
    // Reserve the writer before reading the schema so SQLite can wait for other writers.
    let mut transaction = connection
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|error| sql_error("database_transaction_failed", path, error))?;
    let result = async {
        let version = read_schema_version(&mut transaction, path).await?;
        match version {
            0 => initialize_schema(&mut transaction, path).await?,
            1 => migrate_v1_to_v2(&mut transaction, path).await?,
            _ => require_preview_schema(version, path)?,
        }

        let inserted = sqlx::query(
            "INSERT INTO preview_runs
                (created_at_unix_ns, schema_version, tool_version, report_json, project_key)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(timestamp)
        .bind(&report.schema_version)
        .bind(&report.tool_version)
        .bind(json)
        .bind(project_key)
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

async fn initialize_schema(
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
            report_json TEXT NOT NULL,
            project_key TEXT
        )",
    )
    .execute(&mut **transaction)
    .await
    .map_err(|error| sql_error("database_migration_failed", path, error))?;
    sqlx::query("PRAGMA user_version = 2")
        .execute(&mut **transaction)
        .await
        .map_err(|error| sql_error("database_migration_failed", path, error))?;
    Ok(())
}

async fn migrate_v1_to_v2(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    path: &Path,
) -> Result<(), ScanError> {
    sqlx::query("ALTER TABLE preview_runs ADD COLUMN project_key TEXT")
        .execute(&mut **transaction)
        .await
        .map_err(|error| sql_error("database_migration_failed", path, error))?;
    sqlx::query("PRAGMA user_version = 2")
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
