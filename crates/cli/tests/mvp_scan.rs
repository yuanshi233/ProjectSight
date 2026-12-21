use std::{
    ffi::OsString,
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(windows)]
use projectsight_core::MVP_SCHEMA_VERSION;
#[cfg(windows)]
use serde_json::Value;

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str) -> Self {
        let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "projectsight-cli-{name}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&root).expect("create isolated CLI fixture");
        Self(root)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn scan(&self, extra: &[&str]) -> Output {
        let mut arguments = vec![OsString::from("scan"), self.0.clone().into_os_string()];
        arguments.extend(extra.iter().map(OsString::from));
        run(&arguments)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[OsString]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_projectsight"))
        .args(args)
        .output()
        .expect("run ProjectSight CLI")
}

#[cfg(windows)]
fn parse_stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "stdout must be one JSON document: {error}; stderr={}",
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

#[cfg(windows)]
#[test]
fn scan_outputs_real_json_and_a_human_summary() {
    let fixture = Fixture::new("formats");
    fs::write(fixture.path("sample.txt"), "short\n").unwrap();

    let json = fixture.scan(&["--json", "--max-depth", "2"]);
    assert_eq!(
        json.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&json.stderr)
    );
    let report = parse_stdout_json(&json);
    assert_eq!(report["schema_version"], MVP_SCHEMA_VERSION);
    assert!(report["summary"]["files"].as_u64().unwrap() >= 1);
    assert!(
        report["extensions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["extension"] == "txt")
    );

    let text = fixture.scan(&[]);
    assert_eq!(
        text.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    let stdout = String::from_utf8(text.stdout).unwrap();
    assert!(stdout.contains("Status: complete"), "{stdout}");
    assert!(stdout.contains("Files: 1"), "{stdout}");
}

#[cfg(windows)]
#[test]
fn output_writes_json_to_file() {
    let fixture = Fixture::new("output");
    fs::write(fixture.path("sample.rs"), "fn main() {}\n").unwrap();
    let output_path = fixture.path("report.json");
    let output = run(&[
        OsString::from("scan"),
        fixture.0.clone().into_os_string(),
        OsString::from("--output"),
        output_path.into_os_string(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    let report: Value =
        serde_json::from_slice(&fs::read(fixture.path("report.json")).unwrap()).unwrap();
    assert_eq!(report["schema_version"], MVP_SCHEMA_VERSION);
}

#[test]
fn limits_reject_invalid_values() {
    let fixture = Fixture::new("invalid-limits");
    for option in [
        "--max-files",
        "--max-bytes",
        "--max-file-bytes",
        "--max-text-bytes",
        "--max-depth",
        "--max-findings",
        "--max-line-length",
    ] {
        let invalid = fixture.scan(&[option, "not-a-number"]);
        assert_eq!(invalid.status.code(), Some(2), "{option}");
        assert!(invalid.stdout.is_empty());
        assert!(String::from_utf8_lossy(&invalid.stderr).contains(option));
    }
}

#[cfg(windows)]
#[test]
fn invalid_root_and_output_failure_are_distinguished() {
    let fixture = Fixture::new("errors");
    let missing = fixture.path("missing");
    let input = run(&[OsString::from("scan"), missing.into_os_string()]);
    assert_eq!(input.status.code(), Some(2));
    assert!(input.stdout.is_empty());
    assert!(String::from_utf8_lossy(&input.stderr).contains("root_missing"));

    fs::write(fixture.path("sample.txt"), "content\n").unwrap();
    let output = run(&[
        OsString::from("scan"),
        fixture.0.clone().into_os_string(),
        OsString::from("--output"),
        fixture.path("missing-parent/report.json").into_os_string(),
    ]);
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn scan_rejects_parent_traversal() {
    let fixture = Fixture::new("parent-traversal");
    let traversal = run(&[
        OsString::from("scan"),
        fixture.path("nested/../sample.txt").into_os_string(),
    ]);
    assert_eq!(traversal.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&traversal.stderr).contains("parent traversal"));
}

#[cfg(windows)]
#[test]
fn incomplete_scan_still_emits_its_json_report() {
    let fixture = Fixture::new("incomplete");
    fs::write(fixture.path("sample.txt"), "short\n").unwrap();
    fs::write(fixture.path("another.txt"), "short\n").unwrap();
    let output = fixture.scan(&["--json", "--max-files", "1"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report = parse_stdout_json(&output);
    assert_eq!(report["summary"]["complete"], false);
    assert!(!report["errors"].as_array().unwrap().is_empty());
}

#[cfg(not(windows))]
#[test]
fn unsupported_platform_returns_an_error_without_exporting_a_report() {
    let fixture = Fixture::new("unsupported-platform");
    fs::write(fixture.path("sample.txt"), "short").unwrap();
    let report = fixture.path("report.json");
    let output = run(&[
        OsString::from("scan"),
        fixture.0.clone().into_os_string(),
        OsString::from("--json"),
        OsString::from("--output"),
        report.clone().into_os_string(),
    ]);

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported_platform"));
    assert!(!report.exists());
}
