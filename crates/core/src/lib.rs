//! Shared Core bootstrap. Application use cases belong at this crate's public
//! boundary; domain IDs and error types are deferred until their contracts.

/// Returns the runtime version of the SQLite library bundled into Core.
///
/// This calls SQLite's native version API without opening a database.
///
/// ```
/// assert!(projectsight_core::linked_sqlite_version().starts_with("3."));
/// ```
pub fn linked_sqlite_version() -> &'static str {
    rusqlite::version()
}

#[cfg(test)]
mod tests {
    use super::linked_sqlite_version;

    #[test]
    fn reports_the_linked_sqlite_version() {
        let number = rusqlite::version_number();
        assert!(number >= 3_000_000);
        assert_eq!(
            linked_sqlite_version(),
            format!(
                "{}.{}.{}",
                number / 1_000_000,
                number / 1_000 % 1_000,
                number % 1_000
            )
        );
    }
}
