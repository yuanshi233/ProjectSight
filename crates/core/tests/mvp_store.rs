use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use projectsight_core::{
    MVP_SCHEMA_VERSION, MVP_TOOL_VERSION, ScanReport, ScanSummary, report, store,
};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, Row, SqliteConnection};

static NEXT_SCRATCH: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let sequence = NEXT_SCRATCH.fetch_add(1, Ordering::Relaxed);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "projectsight-mvp-report-{}-{nonce}-{sequence}",
            std::process::id(),
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn join(&self, name: impl AsRef<Path>) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(windows)]
#[test]
fn desktop_database_preflight_accepts_missing_and_regular_files() {
    let scratch = Scratch::new();
    let directory = scratch.join("desktop");
    let database = directory.join("scan-preview.sqlite3");
    assert_eq!(
        store::validate_desktop_database(&database)
            .unwrap_err()
            .code,
        "root_missing"
    );
    assert!(store::prepare_desktop_data_dir(&directory.join("nested")).is_err());
    assert!(!directory.exists());
    store::prepare_desktop_data_dir(&directory).unwrap();
    store::prepare_desktop_data_dir(&directory).unwrap();
    store::validate_desktop_database(&database).unwrap();
    assert!(!database.exists());
    store::append_scan_report(&database, &sample_report()).unwrap();
    for suffix in ["-journal", "-wal", "-shm"] {
        fs::write(
            directory.join(format!("scan-preview.sqlite3{suffix}")),
            "fixture",
        )
        .unwrap();
    }
    store::validate_desktop_database(&database).unwrap();
}

#[cfg(windows)]
#[test]
fn desktop_database_preflight_rejects_nonregular_and_multiply_linked_files() {
    let scratch = Scratch::new();
    let database = scratch.join("scan-preview.sqlite3");
    let regular = scratch.join("regular.fixture");
    fs::write(&regular, "fixture").unwrap();
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let path = scratch.join(format!("scan-preview.sqlite3{suffix}"));
        fs::create_dir(&path).unwrap();
        assert_eq!(
            store::validate_desktop_database(&database)
                .unwrap_err()
                .code,
            "not_regular_file"
        );
        fs::remove_dir(&path).unwrap();
        fs::hard_link(&regular, &path).unwrap();
        assert_eq!(
            store::validate_desktop_database(&database)
                .unwrap_err()
                .code,
            "database_multiple_links"
        );
        fs::remove_file(&path).unwrap();
    }
}

#[cfg(windows)]
#[test]
fn desktop_database_preflight_refuses_junction_directories() {
    let scratch = Scratch::new();
    let ordinary = scratch.join("ordinary");
    fs::create_dir(&ordinary).unwrap();
    let output = std::process::Command::new("cmd.exe")
        .current_dir(&scratch.0)
        .args(["/d", "/c", "mklink", "/J", "linked", "ordinary"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let linked = scratch.join("linked");
    for result in [
        store::validate_desktop_database(&linked.join("scan-preview.sqlite3")),
        store::prepare_desktop_data_dir(&linked),
        store::prepare_desktop_data_dir(&linked.join("new")),
    ] {
        assert_eq!(result.unwrap_err().code, "reparse_point");
    }
    assert_eq!(
        store::append_desktop_scan_report(linked.join("scan-preview.sqlite3"), &sample_report())
            .unwrap_err()
            .code,
        "reparse_point"
    );
    assert_eq!(fs::read_dir(ordinary).unwrap().count(), 0);
    fs::remove_dir(linked).unwrap();
}

#[cfg(windows)]
#[test]
fn desktop_preview_store_round_trips_without_sidecars() {
    let scratch = Scratch::new();
    let directory = scratch.join("desktop");
    store::prepare_desktop_data_dir(&directory).unwrap();
    let database = directory.join("scan-preview.sqlite3");
    let orphan = directory.join(format!(
        ".projectsight-preview-stage-{}.sqlite3",
        "0".repeat(32)
    ));
    fs::write(&orphan, b"unfinished staging copy").unwrap();
    let first = store::append_desktop_scan_report(&database, &sample_report()).unwrap();
    let second = store::append_desktop_scan_report(&database, &sample_report()).unwrap();
    assert!(first > 0 && second > first);
    assert!(!orphan.exists());

    let history = store::list_desktop_scan_history(&database, None, 10).unwrap();
    assert_eq!(
        history.iter().map(|entry| entry.id).collect::<Vec<_>>(),
        [second, first]
    );
    let loaded = store::load_desktop_scan_report(&database, first).unwrap();
    assert_eq!(loaded, sample_report());

    let mut names: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["scan-preview.sqlite3"]);
}

#[cfg(windows)]
#[test]
fn desktop_preview_store_persists_opaque_project_identity() {
    let scratch = Scratch::new();
    let directory = scratch.join("desktop");
    store::prepare_desktop_data_dir(&directory).unwrap();
    let database = directory.join("scan-preview.sqlite3");
    let project_key = "a".repeat(64);
    let id = store::append_desktop_scan_report_for_project(
        &database,
        &sample_report(),
        Some(&project_key),
    )
    .unwrap();
    let history = store::list_desktop_scan_history(&database, None, 10).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(
        history[0].project_key.as_deref(),
        Some(project_key.as_str())
    );
    let (loaded, loaded_key) = store::load_desktop_scan_report_with_project(&database, id).unwrap();
    assert_eq!(loaded, sample_report());
    assert_eq!(loaded_key.as_deref(), Some(project_key.as_str()));
}

#[cfg(windows)]
#[test]
fn desktop_preview_reads_v1_history_before_migration() {
    let scratch = Scratch::new();
    let directory = scratch.join("desktop");
    store::prepare_desktop_data_dir(&directory).unwrap();
    let database = directory.join("scan-preview.sqlite3");
    let report = sample_report();
    let json = report::to_json_pretty(&report).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let options = SqliteConnectOptions::new()
        .filename(&database)
        .create_if_missing(true);
    runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::raw_sql(
            "CREATE TABLE preview_runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at_unix_ns INTEGER NOT NULL,
                schema_version TEXT NOT NULL,
                tool_version TEXT NOT NULL,
                report_json TEXT NOT NULL
            );
            PRAGMA user_version = 1;",
        )
        .execute(&mut connection)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO preview_runs
                (created_at_unix_ns, schema_version, tool_version, report_json)
             VALUES (1, ?1, ?2, ?3)",
        )
        .bind(MVP_SCHEMA_VERSION)
        .bind(MVP_TOOL_VERSION)
        .bind(&json)
        .execute(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();
    });

    let history = store::list_desktop_scan_history(&database, None, 10).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].project_key, None);
    assert_eq!(
        store::load_desktop_scan_report(&database, 1).unwrap(),
        report
    );
    runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut connection)
            .await
            .unwrap();
        assert_eq!(version, 1);
        connection.close().await.unwrap();
    });
    store::append_desktop_scan_report(&database, &report).unwrap();
    runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut connection)
            .await
            .unwrap();
        assert_eq!(version, 2);
        connection.close().await.unwrap();
    });
}

#[cfg(windows)]
#[test]
fn desktop_preview_store_fails_closed_on_invalid_objects_and_sidecars() {
    let scratch = Scratch::new();
    let directory = scratch.join("desktop");
    store::prepare_desktop_data_dir(&directory).unwrap();
    let database = directory.join("scan-preview.sqlite3");
    store::append_desktop_scan_report(&database, &sample_report()).unwrap();
    let original = fs::read(&database).unwrap();

    let wal = directory.join("scan-preview.sqlite3-wal");
    fs::write(&wal, b"uncheckpointed").unwrap();
    let error = store::append_desktop_scan_report(&database, &sample_report()).unwrap_err();
    assert_eq!(error.code, "database_wal_unsupported");
    assert_eq!(fs::read(&database).unwrap(), original);
    assert_eq!(fs::read(&wal).unwrap(), b"uncheckpointed");
    fs::remove_file(&wal).unwrap();

    let journal = directory.join("scan-preview.sqlite3-journal");
    fs::write(&journal, b"pending").unwrap();
    let error = store::append_desktop_scan_report(&database, &sample_report()).unwrap_err();
    assert_eq!(error.code, "database_recovery_required");
    assert_eq!(fs::read(&database).unwrap(), original);
    fs::remove_file(&journal).unwrap();

    let mut wal_header = original.clone();
    wal_header[18] = 2;
    wal_header[19] = 2;
    fs::write(&database, &wal_header).unwrap();
    let error = store::append_desktop_scan_report(&database, &sample_report()).unwrap_err();
    assert_eq!(error.code, "database_wal_unsupported");
    assert_eq!(fs::read(&database).unwrap(), wal_header);

    fs::remove_file(&database).unwrap();
    let sentinel = scratch.join("sentinel.txt");
    fs::write(&sentinel, b"unchanged sentinel").unwrap();
    fs::hard_link(&sentinel, &database).unwrap();
    let error = store::append_desktop_scan_report(&database, &sample_report()).unwrap_err();
    assert_eq!(error.code, "database_multiple_links");
    assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged sentinel");
    fs::remove_file(&database).unwrap();

    fs::create_dir(&database).unwrap();
    let error = store::append_desktop_scan_report(&database, &sample_report()).unwrap_err();
    assert_eq!(error.code, "not_regular_file");
    assert!(database.is_dir());
    assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged sentinel");
}

#[cfg(windows)]
#[test]
fn desktop_preview_store_serializes_concurrent_writers() {
    let scratch = Scratch::new();
    let directory = scratch.join("desktop");
    store::prepare_desktop_data_dir(&directory).unwrap();
    let database = directory.join("scan-preview.sqlite3");
    let ids = std::thread::scope(|threads| {
        let first = threads.spawn({
            let database = database.clone();
            move || store::append_desktop_scan_report(&database, &sample_report())
        });
        let second = threads.spawn({
            let database = database.clone();
            move || store::append_desktop_scan_report(&database, &sample_report())
        });
        [
            first.join().unwrap().unwrap(),
            second.join().unwrap().unwrap(),
        ]
    });
    assert_ne!(ids[0], ids[1]);
    let history = store::list_desktop_scan_history(&database, None, 10).unwrap();
    assert_eq!(history.len(), 2);
    let mut names: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["scan-preview.sqlite3"]);
}

#[cfg(windows)]
#[test]
fn desktop_preview_store_serializes_across_processes() {
    use std::process::{Command, Stdio};

    const CHILD: &str = "PROJECTSIGHT_DESKTOP_WRITER_CHILD";
    const DATABASE: &str = "PROJECTSIGHT_DESKTOP_WRITER_DATABASE";
    if std::env::var_os(CHILD).is_some() {
        let database = PathBuf::from(std::env::var_os(DATABASE).unwrap());
        assert!(store::append_desktop_scan_report(&database, &sample_report()).unwrap() > 0);
        return;
    }

    let scratch = Scratch::new();
    let directory = scratch.join("desktop");
    store::prepare_desktop_data_dir(&directory).unwrap();
    let database = directory.join("scan-preview.sqlite3");
    let exe = std::env::current_exe().unwrap();
    let spawn = || {
        Command::new(&exe)
            .args([
                "--exact",
                "desktop_preview_store_serializes_across_processes",
            ])
            .env(CHILD, "1")
            .env(DATABASE, &database)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = spawn();
    let second = spawn();
    let first = first.wait_with_output().unwrap();
    let second = second.wait_with_output().unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    let history = store::list_desktop_scan_history(&database, None, 10).unwrap();
    assert_eq!(history.len(), 2);
}

#[cfg(not(windows))]
#[test]
fn desktop_database_preflight_refuses_unsupported_platforms() {
    let scratch = Scratch::new();
    let directory = scratch.join("desktop");
    let database = directory.join("scan-preview.sqlite3");
    for result in [
        store::prepare_desktop_data_dir(&directory),
        store::validate_desktop_database(&database),
    ] {
        assert_eq!(result.unwrap_err().code, "unsupported_platform");
    }
    assert!(!directory.exists());
}

fn sample_report() -> ScanReport {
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
        extensions: vec![],
        findings: vec![],
        duplicates: vec![],
        errors: vec![],
        limitations: vec!["preview".to_owned()],
    }
}

#[test]
fn report_is_pretty_utf8_with_one_trailing_newline() {
    let json = report::to_json_pretty(&sample_report()).unwrap();
    assert!(json.ends_with("}\n"));
    assert!(!json.ends_with("}\n\n"));
    assert!(json.contains("\n  \"schema_version\": \"projectsight.scan.preview.v1\","));
    assert_eq!(json, report::to_json_pretty(&sample_report()).unwrap());
}

#[test]
fn report_writes_new_file_and_preserves_existing_file() {
    let scratch = Scratch::new();
    let output = scratch.join("report.json");
    report::write_report(&output, &sample_report()).unwrap();
    assert_eq!(
        fs::read_to_string(&output).unwrap(),
        report::to_json_pretty(&sample_report()).unwrap()
    );

    let error = report::write_report(&output, &sample_report()).unwrap_err();
    assert_eq!(error.code, "report_exists");
    assert!(!fs::read_to_string(&output).unwrap().is_empty());
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
}

#[test]
fn concurrent_report_writers_publish_one_complete_file() {
    let scratch = Scratch::new();
    let output = scratch.join("report.json");
    let barrier = std::sync::Barrier::new(2);
    let results = std::thread::scope(|threads| {
        let publish = |mode: &str| {
            let mut report = sample_report();
            report.mode = mode.to_owned();
            barrier.wait();
            report::write_report(&output, &report)
                .map(|()| report::to_json_pretty(&report).unwrap())
        };
        let first = threads.spawn(move || publish("first"));
        let second = publish("second");
        (first.join().unwrap(), second)
    });
    let (json, rejected) = match results {
        (Ok(json), Err(rejected)) | (Err(rejected), Ok(json)) => (json, rejected),
        unexpected => panic!("expected exactly one writer to succeed: {unexpected:?}"),
    };
    assert_eq!(rejected.code, "report_exists");
    assert_eq!(fs::read_to_string(&output).unwrap(), json);
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
}

#[test]
fn report_rejects_missing_or_non_directory_parent() {
    let scratch = Scratch::new();
    let missing = scratch.join("missing/report.json");
    let error = report::write_report(&missing, &sample_report()).unwrap_err();
    assert_eq!(error.code, "report_parent_missing");

    let file = scratch.join("plain.txt");
    fs::write(&file, "unchanged").unwrap();
    let error = report::write_report(file.join("report.json"), &sample_report()).unwrap_err();
    assert!(matches!(
        error.code.as_str(),
        "report_parent_not_directory" | "report_parent_unavailable"
    ));
    assert_eq!(fs::read_to_string(file).unwrap(), "unchanged");
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn report_does_not_follow_a_final_symlink() {
    use std::os::unix::fs::symlink;

    let scratch = Scratch::new();
    let target = scratch.join("target.json");
    let link = scratch.join("report.json");
    fs::write(&target, "unchanged").unwrap();
    symlink(&target, &link).unwrap();

    let error = report::write_report(&link, &sample_report()).unwrap_err();
    assert_eq!(error.code, "report_is_symlink");
    assert_eq!(fs::read_to_string(target).unwrap(), "unchanged");
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 2);
}

#[test]
fn store_appends_duplicate_reports_in_a_real_sqlite_database() {
    let scratch = Scratch::new();
    let database = scratch.join("preview.sqlite");
    let report = sample_report();
    store::save_scan_report(&database, &report).unwrap();
    store::save_scan_report(&database, &report).unwrap();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime.block_on(async {
        let options = SqliteConnectOptions::new().filename(&database);
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        let rows = sqlx::query(
            "SELECT created_at_unix_ns, schema_version, tool_version, report_json
             FROM preview_runs ORDER BY id",
        )
        .fetch_all(&mut connection)
        .await
        .unwrap();
        assert_eq!(rows.len(), 2);
        for row in rows {
            assert!(row.get::<i64, _>("created_at_unix_ns") > 0);
            assert_eq!(row.get::<String, _>("schema_version"), MVP_SCHEMA_VERSION);
            assert_eq!(row.get::<String, _>("tool_version"), MVP_TOOL_VERSION);
            assert_eq!(
                row.get::<String, _>("report_json"),
                report::to_json_pretty(&report).unwrap()
            );
        }
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut connection)
            .await
            .unwrap();
        assert_eq!(version, 2);
    });
}

#[test]
fn store_waits_for_active_writer_before_reading_schema() {
    let scratch = Scratch::new();
    let database = scratch.join("preview.sqlite");
    store::save_scan_report(&database, &sample_report()).unwrap();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let options = SqliteConnectOptions::new().filename(&database);
    let mut connection = runtime
        .block_on(SqliteConnection::connect_with(&options))
        .unwrap();
    let writer = runtime
        .block_on(connection.begin_with("BEGIN IMMEDIATE"))
        .unwrap();
    std::thread::scope(|threads| {
        let (finished, result) = std::sync::mpsc::channel();
        let database = &database;
        threads.spawn(move || {
            finished
                .send(store::save_scan_report(database, &sample_report()))
                .unwrap();
        });

        // A deferred transaction can read the schema but cannot upgrade its lock.
        let early_result = result.recv_timeout(Duration::from_secs(1));
        runtime.block_on(writer.commit()).unwrap();
        early_result
            .unwrap_or_else(|_| result.recv().unwrap())
            .unwrap();
    });

    let rows: i64 = runtime
        .block_on(
            sqlx::query_scalar("SELECT COUNT(*) FROM preview_runs").fetch_one(&mut connection),
        )
        .unwrap();
    assert_eq!(rows, 2);
}

#[test]
fn store_opens_a_relative_database_filename_literally() {
    use std::process::Command;

    // A child isolates the working directory from the other tests.
    #[cfg(unix)]
    const DATABASE_NAME: &str = "file:preview.sqlite";
    #[cfg(not(unix))]
    const DATABASE_NAME: &str = "preview.sqlite";
    const CHILD: &str = "PROJECTSIGHT_PREVIEW_LITERAL_FILENAME_CHILD";
    if std::env::var_os(CHILD).is_some() {
        store::save_scan_report(DATABASE_NAME, &sample_report()).unwrap();
        for invalid in [format!("{DATABASE_NAME}/."), "missing.sqlite/.".to_owned()] {
            let error = store::save_scan_report(&invalid, &sample_report()).unwrap_err();
            assert_eq!(error.code, "database_path_invalid");
            assert_eq!(error.path, invalid);
        }
        assert!(!Path::new("missing.sqlite").exists());
        return;
    }

    let scratch = Scratch::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "store_opens_a_relative_database_filename_literally",
        ])
        .current_dir(&scratch.0)
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");

    let database = scratch.join(DATABASE_NAME);
    assert!(database.is_file(), "expected the literal database filename");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime.block_on(async {
        let options = SqliteConnectOptions::new().filename(&database);
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        let stored: Vec<String> = sqlx::query_scalar("SELECT report_json FROM preview_runs")
            .fetch_all(&mut connection)
            .await
            .unwrap();
        assert_eq!(stored, [report::to_json_pretty(&sample_report()).unwrap()]);
    });
}

#[test]
fn store_preserves_existing_preview_v1_rows_when_appending() {
    let scratch = Scratch::new();
    let database = scratch.join("legacy.sqlite");
    let mut previous = sample_report();
    previous.limitations.push("existing v1 report".to_owned());
    let previous_json = report::to_json_pretty(&previous).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let options = SqliteConnectOptions::new()
        .filename(&database)
        .create_if_missing(true);
    runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::raw_sql(
            "CREATE TABLE preview_runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at_unix_ns INTEGER NOT NULL,
                schema_version TEXT NOT NULL,
                tool_version TEXT NOT NULL,
                report_json TEXT NOT NULL
            );
            PRAGMA user_version = 1;",
        )
        .execute(&mut connection)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO preview_runs
                (created_at_unix_ns, schema_version, tool_version, report_json)
             VALUES (1, ?1, ?2, ?3)",
        )
        .bind(MVP_SCHEMA_VERSION)
        .bind(MVP_TOOL_VERSION)
        .bind(&previous_json)
        .execute(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();
    });

    let next = sample_report();
    store::save_scan_report(&database, &next).unwrap();
    runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        let stored: Vec<String> =
            sqlx::query_scalar("SELECT report_json FROM preview_runs ORDER BY id")
                .fetch_all(&mut connection)
                .await
                .unwrap();
        assert_eq!(
            stored,
            [previous_json, report::to_json_pretty(&next).unwrap()]
        );
    });
}

#[test]
fn store_reads_v1_history_before_write_migration() {
    let scratch = Scratch::new();
    let database = scratch.join("legacy-read.sqlite");
    let report = sample_report();
    let json = report::to_json_pretty(&report).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let options = SqliteConnectOptions::new()
        .filename(&database)
        .create_if_missing(true);
    runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::raw_sql(
            "CREATE TABLE preview_runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at_unix_ns INTEGER NOT NULL,
                schema_version TEXT NOT NULL,
                tool_version TEXT NOT NULL,
                report_json TEXT NOT NULL
            );
            PRAGMA user_version = 1;",
        )
        .execute(&mut connection)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO preview_runs
                (created_at_unix_ns, schema_version, tool_version, report_json)
             VALUES (1, ?1, ?2, ?3)",
        )
        .bind(MVP_SCHEMA_VERSION)
        .bind(MVP_TOOL_VERSION)
        .bind(&json)
        .execute(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();
    });

    let history = store::list_scan_history(&database, None, 10).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].project_key, None);
    assert_eq!(store::load_scan_report(&database, 1).unwrap(), report);
    runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut connection)
            .await
            .unwrap();
        assert_eq!(version, 1);
        connection.close().await.unwrap();
    });

    store::save_scan_report(&database, &report).unwrap();
    runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut connection)
            .await
            .unwrap();
        assert_eq!(version, 2);
        connection.close().await.unwrap();
    });
}

#[test]
fn store_rejects_invalid_paths_without_modifying_existing_data() {
    let scratch = Scratch::new();
    for invalid in [Path::new(""), Path::new(".")] {
        let error = store::save_scan_report(invalid, &sample_report()).unwrap_err();
        assert_eq!(error.code, "database_path_invalid");
    }

    let missing = scratch.join("missing/preview.sqlite");
    let error = store::save_scan_report(&missing, &sample_report()).unwrap_err();
    assert_eq!(error.code, "database_parent_missing");
    assert!(!missing.exists());

    let existing = scratch.join("existing.txt");
    fs::write(&existing, "not sqlite").unwrap();
    let error = store::save_scan_report(&existing, &sample_report()).unwrap_err();
    assert!(error.code.starts_with("database_"));
    assert_eq!(fs::read_to_string(&existing).unwrap(), "not sqlite");

    let error = store::save_scan_report(&scratch.0, &sample_report()).unwrap_err();
    assert_eq!(error.code, "database_not_file");
}

#[test]
fn store_rolls_back_migration_when_existing_schema_is_incompatible() {
    let scratch = Scratch::new();
    let database = scratch.join("occupied.sqlite");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime.block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(&database)
            .create_if_missing(true);
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::query("CREATE TABLE preview_runs (unexpected TEXT NOT NULL)")
            .execute(&mut connection)
            .await
            .unwrap();
        connection.close().await.unwrap();
    });

    let error = store::save_scan_report(&database, &sample_report()).unwrap_err();
    assert!(error.code.starts_with("database_"));
    runtime.block_on(async {
        let options = SqliteConnectOptions::new().filename(&database);
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut connection)
            .await
            .unwrap();
        assert_eq!(version, 0);
        let columns = sqlx::query("PRAGMA table_info(preview_runs)")
            .fetch_all(&mut connection)
            .await
            .unwrap();
        assert_eq!(columns.len(), 1);
        assert_eq!(columns[0].get::<String, _>("name"), "unexpected");
    });
}

#[test]
fn store_preserves_unrecognized_version_zero_database() {
    let scratch = Scratch::new();
    let database = scratch.join("unrecognized.sqlite");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let options = SqliteConnectOptions::new()
        .filename(&database)
        .create_if_missing(true);
    let mut connection = runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::query("CREATE TABLE existing_data (value TEXT NOT NULL)")
            .execute(&mut connection)
            .await
            .unwrap();
        sqlx::query("INSERT INTO existing_data VALUES ('keep me')")
            .execute(&mut connection)
            .await
            .unwrap();
        connection
    });

    let error = store::save_scan_report(&database, &sample_report()).unwrap_err();
    assert_eq!(error.code, "database_schema_invalid");
    runtime.block_on(async {
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut connection)
            .await
            .unwrap();
        let tables: Vec<String> =
            sqlx::query_scalar("SELECT name FROM sqlite_schema ORDER BY name")
                .fetch_all(&mut connection)
                .await
                .unwrap();
        let value: String = sqlx::query_scalar("SELECT value FROM existing_data")
            .fetch_one(&mut connection)
            .await
            .unwrap();
        assert_eq!(version, 0);
        assert_eq!(tables, ["existing_data"]);
        assert_eq!(value, "keep me");
    });
}

#[test]
fn store_preserves_a_newer_schema_and_its_history() {
    let scratch = Scratch::new();
    let database = scratch.join("future.sqlite");
    let report = sample_report();
    store::save_scan_report(&database, &report).unwrap();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let options = SqliteConnectOptions::new().filename(&database);
    runtime.block_on(async {
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::query("PRAGMA user_version = 3")
            .execute(&mut connection)
            .await
            .unwrap();
        connection.close().await.unwrap();
    });
    let before = fs::read(&database).unwrap();

    let error = store::save_scan_report(&database, &report).unwrap_err();
    assert_eq!(error.code, "database_newer_schema");
    assert_eq!(
        store::list_scan_history(&database, None, 10)
            .unwrap_err()
            .code,
        "database_newer_schema"
    );
    assert_eq!(
        store::load_scan_report(&database, 1).unwrap_err().code,
        "database_newer_schema"
    );
    assert_eq!(fs::read(&database).unwrap(), before);
}

#[test]
fn history_pages_committed_reports_and_reopens_legacy_rows() {
    let scratch = Scratch::new();
    let database = scratch.join("history.sqlite");
    let old_report = sample_report();
    store::save_scan_report(&database, &old_report).unwrap();
    let mut new_report = sample_report();
    new_report.summary.complete = false;
    let second = store::append_scan_report(&database, &new_report).unwrap();
    let third = store::append_scan_report(&database, &old_report).unwrap();
    assert!(third > second);
    let first_page = store::list_scan_history(&database, None, 2).unwrap();
    assert_eq!(
        first_page.iter().map(|entry| entry.id).collect::<Vec<_>>(),
        [third, second]
    );
    assert_eq!(first_page[1].summary, new_report.summary);
    let created_at = &first_page[1].created_at;
    assert_eq!(created_at.len(), 30);
    assert!(created_at.ends_with('Z'));

    let later = store::append_scan_report(&database, &new_report).unwrap();
    assert!(later > third);
    let older = store::list_scan_history(&database, Some(second), 2).unwrap();
    assert_eq!(older.len(), 1);
    assert!(older[0].id < second);
    assert_eq!(older[0].summary, old_report.summary);
    assert_eq!(
        store::load_scan_report(&database, older[0].id).unwrap(),
        old_report
    );
    assert_eq!(
        store::load_scan_report(&database, second).unwrap(),
        new_report
    );
    assert!(
        store::list_scan_history(&database, Some(older[0].id), 2)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store::load_scan_report(&database, later + 1)
            .unwrap_err()
            .code,
        "database_report_not_found"
    );
}

#[test]
fn history_missing_database_does_not_create_one_and_checks_pagination() {
    let scratch = Scratch::new();
    for database in [
        scratch.join("missing.sqlite"),
        scratch.join("missing/preview.sqlite"),
    ] {
        assert!(
            store::list_scan_history(&database, None, 1)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            store::load_scan_report(&database, 1).unwrap_err().code,
            "database_report_not_found"
        );
        assert!(!database.exists());
    }
    let database = scratch.join("invalid.sqlite");
    for (before, limit) in [(None, 0), (Some(0), 1), (None, 101)] {
        assert_eq!(
            store::list_scan_history(&database, before, limit)
                .unwrap_err()
                .code,
            "database_history_invalid_page"
        );
    }
    assert_eq!(
        store::load_scan_report(&database, 0).unwrap_err().code,
        "database_history_invalid_id"
    );
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 0);
}

#[test]
fn history_rejects_malformed_and_oversized_sqlite_reports() {
    let scratch = Scratch::new();
    let database = scratch.join("history-invalid.sqlite");
    let id = store::append_scan_report(&database, &sample_report()).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let options = SqliteConnectOptions::new().filename(&database);
    for oversized in [false, true] {
        runtime.block_on(async {
            let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
            sqlx::query(
                "UPDATE preview_runs
                 SET report_json = CASE WHEN ?2 THEN CAST(zeroblob(?3) AS TEXT) ELSE ?4 END
                 WHERE id = ?1",
            )
            .bind(id)
            .bind(oversized)
            .bind(64_i64 * 1024 * 1024 + 1)
            .bind("{invalid")
            .execute(&mut connection)
            .await
            .unwrap();
            connection.close().await.unwrap();
        });
        assert_eq!(
            store::list_scan_history(&database, None, 1)
                .unwrap_err()
                .code,
            "database_report_invalid"
        );
        assert_eq!(
            store::load_scan_report(&database, id).unwrap_err().code,
            "database_report_invalid"
        );
    }
}
