use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "../src/mvp.rs"]
mod mvp;
#[path = "../src/report.rs"]
mod report;

use mvp::{MVP_SCHEMA_VERSION, MVP_TOOL_VERSION, ScanReport, ScanSummary};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "projectsight-mvp-report-{}-{nonce}",
            std::process::id()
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
