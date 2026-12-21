//! Shared Core bootstrap. Application use cases belong at this crate's public
//! boundary; domain IDs and error types are deferred until their contracts.

use sqlx::{Connection, SqliteConnection};

mod mvp;
#[cfg(any(windows, target_os = "linux", test))]
mod mvp_quality;
#[cfg(any(windows, target_os = "linux", test))]
mod mvp_text;
#[cfg(target_os = "linux")]
mod mvp_unix;
#[cfg(windows)]
mod mvp_windows;

pub use mvp::{
    ExtensionStat, Finding, MVP_SCHEMA_VERSION, MVP_TOOL_VERSION, ScanError, ScanOptions,
    ScanReport, ScanSummary,
};

pub mod duplicates;
pub mod history_diff;
pub mod report;
pub mod scan;
pub mod store;

/// The bundled SQLite runtime version probe could not complete.
#[derive(Debug)]
pub struct SqliteVersionUnavailable;

impl std::fmt::Display for SqliteVersionUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("bundled SQLite version unavailable")
    }
}

impl std::error::Error for SqliteVersionUnavailable {}

/// Queries the SQLite library linked into Core through a transient SQLx
/// connection, without touching a database file or running migrations.
///
/// This synchronous bootstrap probe returns an error inside a Tokio runtime
/// rather than nesting a runtime and panicking.
///
/// ```
/// let version = projectsight_core::linked_sqlite_version().unwrap();
/// assert!(version.starts_with("3."));
/// ```
pub fn linked_sqlite_version() -> Result<String, SqliteVersionUnavailable> {
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(SqliteVersionUnavailable);
    }
    tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|_| SqliteVersionUnavailable)?
        .block_on(query_sqlite_version())
        .map_err(|_| SqliteVersionUnavailable)
}

async fn query_sqlite_version() -> Result<String, sqlx::Error> {
    let mut connection = SqliteConnection::connect("sqlite::memory:").await?;
    let version = sqlx::query_scalar("SELECT sqlite_version()")
        .fetch_one(&mut connection)
        .await;
    let closed = connection.close().await;
    let version = version?;
    closed?;
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::linked_sqlite_version;

    #[test]
    fn reports_the_linked_sqlite_version() {
        let version = linked_sqlite_version().expect("query bundled SQLite");
        let components: Vec<u32> = version
            .split('.')
            .map(|component| component.parse().expect("numeric SQLite version component"))
            .collect();
        assert!(matches!(components.as_slice(), [3, _, _]), "{version}");
    }

    #[test]
    fn version_probe_returns_an_error_inside_a_tokio_runtime() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(async {
            let error = linked_sqlite_version().unwrap_err();
            assert_eq!(error.to_string(), "bundled SQLite version unavailable");
        });
    }
}
