#![cfg(windows)]

use projectsight_core::scan::{
    ScanProgress, scan_directory, scan_directory_observed, scan_preview_directory_observed,
    scan_selected_preview_project_observed, select_preview_project, validate_preview_root,
    validate_selected_preview_project,
};
use projectsight_core::{ScanOptions, ScanReport};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    root: PathBuf,
}
impl Fixture {
    fn new(name: &str) -> Self {
        let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "projectsight-mvp-{name}-{}-{id}-{sequence}",
            std::process::id(),
        ));
        fs::create_dir(&root).expect("create isolated fixture");
        Self { root }
    }
    fn write(&self, relative: &str, bytes: impl AsRef<[u8]>) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("fixture directory");
        }
        fs::write(path, bytes).expect("fixture file");
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn visit(root: &Path, directory: &Path, result: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(directory).expect("snapshot directory") {
            let entry = entry.expect("snapshot entry");
            let path = entry.path();
            if entry.file_type().expect("snapshot type").is_dir() {
                visit(root, &path, result);
            } else {
                result.push((
                    path.strip_prefix(root)
                        .expect("relative")
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(path).expect("snapshot content"),
                ));
            }
        }
    }
    let mut result = Vec::new();
    visit(root, root, &mut result);
    result.sort_by(|a, b| a.0.cmp(&b.0));
    result
}
fn scan(root: &Path, options: ScanOptions) -> ScanReport {
    scan_directory(root, &options).expect("scan report")
}

#[test]
fn observed_progress_matches_the_completed_report() {
    let fixture = Fixture::new("observed");
    fixture.write("app/main.rs", "abc");
    fixture.write("README.md", "hello");
    fixture.write("app/.env", "excluded fixture");
    let cancelled = AtomicBool::new(false);
    let mut events = Vec::new();
    let report = scan_directory_observed(
        &fixture.root,
        &ScanOptions::default(),
        &cancelled,
        |event| {
            events.push(event);
        },
    )
    .unwrap();

    assert!(report.summary.complete, "{:?}", report.errors);
    assert_eq!(
        events.first(),
        Some(&ScanProgress {
            files: 0,
            directories: 1,
            bytes: 0,
            skipped_entries: 0
        })
    );
    assert!(events.windows(2).all(|pair| {
        pair[0].files <= pair[1].files
            && pair[0].directories <= pair[1].directories
            && pair[0].bytes <= pair[1].bytes
            && pair[0].skipped_entries <= pair[1].skipped_entries
    }));
    let summary = report.summary;
    assert_eq!(
        events.last(),
        Some(&ScanProgress {
            files: summary.files,
            directories: summary.directories,
            bytes: summary.bytes,
            skipped_entries: summary.skipped_entries,
        })
    );
    assert_eq!(
        (
            summary.files,
            summary.directories,
            summary.bytes,
            summary.skipped_entries
        ),
        (2, 2, 8, 1)
    );
}

#[test]
fn observed_scan_stops_on_cancellation_and_returns_no_partial_report() {
    let fixture = Fixture::new("cancelled");
    fixture.write("first.txt", "first");
    fixture.write("second.txt", "second");
    let cancelled = AtomicBool::new(false);
    let mut events = Vec::new();
    let error = scan_directory_observed(
        &fixture.root,
        &ScanOptions::default(),
        &cancelled,
        |event| {
            events.push(event);
            if event.files == 1 {
                cancelled.store(true, Ordering::Relaxed);
            }
        },
    )
    .unwrap_err();

    assert_eq!(error.code, "scan_cancelled");
    assert_eq!(error.path, ".");
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].files, 1);
    let error = scan_directory_observed(&fixture.root, &ScanOptions::default(), &cancelled, |_| {
        panic!("a pre-cancelled scan must not send progress");
    })
    .unwrap_err();
    assert_eq!(error.code, "scan_cancelled");
}

#[test]
fn preview_rejects_overlapping_application_data_before_scanning() {
    let fixture = Fixture::new("preview-roots");
    fixture.write("project/README.md", "hello");
    fixture.write("app-data/history.sqlite", "fixture");
    let project = fixture.root.join("project");
    let app_data = fixture.root.join("app-data");
    let options = ScanOptions::default();
    let cancelled = AtomicBool::new(false);

    for (root, data) in [
        (&app_data, &app_data),
        (&fixture.root, &app_data),
        (&app_data, &fixture.root),
    ] {
        let error = validate_preview_root(root, data).unwrap_err();
        assert_eq!(error.code, "project_overlaps_app_data");
        assert_eq!(error.path, ".");
        let error = scan_preview_directory_observed(root, data, &options, &cancelled, |_| {
            panic!("an overlapping root must not send progress");
        })
        .unwrap_err();
        assert_eq!(error.code, "project_overlaps_app_data");
        assert_eq!(error.path, ".");
    }
    let error = validate_preview_root(&project, &fixture.root.join("missing-data")).unwrap_err();
    assert_eq!(error.code, "app_data_unavailable");
    assert_eq!(error.path, ".");

    validate_preview_root(&project, &app_data).unwrap();
    let report =
        scan_preview_directory_observed(&project, &app_data, &options, &cancelled, |_| {}).unwrap();
    assert!(report.summary.complete, "{:?}", report.errors);
    assert_eq!((report.summary.files, report.summary.bytes), (1, 5));
}

#[test]
fn selected_preview_project_requires_reselection_after_directory_replacement() {
    let fixture = Fixture::new("selected-project");
    fixture.write("project/README.md", "original");
    let root = fixture.root.join("project");
    let app_data = fixture.root.join("app-data");
    fs::create_dir(&app_data).unwrap();
    let options = ScanOptions::default();
    let cancelled = AtomicBool::new(false);

    let selected = select_preview_project(&root, &app_data).unwrap().clone();
    assert_eq!(selected.root(), root.as_path());
    validate_selected_preview_project(&selected, &app_data).unwrap();
    let report =
        scan_selected_preview_project_observed(&selected, &app_data, &options, &cancelled, |_| {})
            .unwrap();
    assert_eq!((report.summary.files, report.summary.bytes), (1, 8));

    fs::rename(&root, fixture.root.join("archived-project")).unwrap();
    fixture.write("project/README.md", "new");
    let error = validate_selected_preview_project(&selected, &app_data).unwrap_err();
    assert_eq!(
        (error.code.as_str(), error.path.as_str()),
        ("project_root_changed", ".")
    );
    let error =
        scan_selected_preview_project_observed(&selected, &app_data, &options, &cancelled, |_| {
            panic!("a changed selection must not emit scan progress");
        })
        .unwrap_err();
    assert_eq!(
        (error.code.as_str(), error.path.as_str()),
        ("project_root_changed", ".")
    );

    let reselected = select_preview_project(&root, &app_data).unwrap();
    let report = scan_selected_preview_project_observed(
        &reselected,
        &app_data,
        &options,
        &cancelled,
        |_| {},
    )
    .unwrap();
    assert_eq!((report.summary.files, report.summary.bytes), (1, 3));
}

#[test]
fn real_scan_counts_text_extensions_and_long_lines_without_writes() {
    let fixture = Fixture::new("success");
    fixture.write("src/main.rs", "fn main() {}\n01234567890123");
    fixture.write("README.md", b"# Example\r\n\r\n");
    fixture.write("data.bin", [0, 1, 2]);
    let before = snapshot(&fixture.root);
    let options = ScanOptions {
        max_line_length: 12,
        ..ScanOptions::default()
    };
    let report = scan(&fixture.root, options);
    assert!(report.summary.complete, "{:?}", report.errors);
    assert_eq!(
        (
            report.summary.directories,
            report.summary.files,
            report.summary.bytes
        ),
        (2, 3, 43)
    );
    assert_eq!(
        (
            report.summary.text_files,
            report.summary.binary_files,
            report.summary.physical_lines
        ),
        (2, 1, 4)
    );
    assert_eq!(report.findings.len(), 1);
    assert_eq!(
        (report.findings[0].rule_id.as_str(), report.findings[0].line),
        ("quality.line-length", 2)
    );
    assert!(
        report
            .extensions
            .iter()
            .any(|stat| stat.extension == "rs" && stat.files == 1)
    );
    assert_eq!(
        snapshot(&fixture.root),
        before,
        "scan must not modify the target"
    );
}

#[test]
fn hard_exclusions_prunes_and_complete_gitignore_are_enforced() {
    let fixture = Fixture::new("ignore");
    fixture.write(".gitignore", "ignored.txt\nnested/\n");
    fixture.write("keep.txt", "keep");
    fixture.write("ignored.txt", "must not be counted");
    fixture.write("nested/hidden.txt", "must not be counted");
    fixture.write("target/generated.rs", "must not be counted");
    fixture.write(".git/config", "must not be opened");
    fixture.write(".env", "must not be opened");
    fixture.write(".env.example", "template");
    fixture.write(".ignore", "keep.txt\n");
    let report = scan(&fixture.root, ScanOptions::default());
    assert!(report.summary.complete, "{:?}", report.errors);
    assert_eq!(
        report.summary.files, 4,
        "keep, .ignore, .gitignore, template"
    );
    assert!(report.summary.skipped_entries >= 5);
    assert!(report.findings.is_empty());
}

#[test]
fn invalid_gitignore_prunes_descendants_instead_of_partially_matching() {
    let fixture = Fixture::new("invalid-ignore");
    fixture.write(".gitignore", b"keep.tmp\n\xff\n");
    fixture.write("keep.tmp", "not published after invalid later rule");
    fixture.write("other.txt", "not published after invalid later rule");
    let report = scan(&fixture.root, ScanOptions::default());
    assert!(!report.summary.complete);
    assert!(
        report
            .errors
            .iter()
            .any(|error| error.code == "invalid_ignore_encoding")
    );
    assert_eq!(report.summary.files, 0);
}

#[test]
fn report_uses_relative_paths_and_omits_invalid_ignore_text() {
    let fixture = Fixture::new("portable-report");
    fixture.write("src/main.rs", "some deliberately long content");
    fixture.write("rules/.gitignore", "example-private-pattern[z-a]\n");
    fixture.write(".env", "excluded");
    let report = scan(
        &fixture.root,
        ScanOptions {
            max_line_length: 12,
            ..ScanOptions::default()
        },
    );
    assert!(!report.summary.complete);
    assert!(
        report
            .findings
            .iter()
            .any(|item| item.path == "src/main.rs")
    );
    assert!(
        report
            .errors
            .iter()
            .any(|error| { error.code == "invalid_ignore" && error.path == "rules/.gitignore" })
    );
    assert!(
        report
            .limitations
            .iter()
            .any(|entry| entry.starts_with(".env: "))
    );

    let json = projectsight_core::report::to_json_pretty(&report).unwrap();
    let root_name = fixture.root.file_name().unwrap().to_str().unwrap();
    assert!(!json.contains(root_name));
    assert!(!json.contains("example-private-pattern"));
}

#[test]
fn ignore_bytes_are_reserved_before_scanning_descendants() {
    let fixture = Fixture::new("ignore-byte-budget");
    fixture.write(".gitignore", ".gitignore\n");
    fixture.write("visible.txt", "abc");
    let limited = scan(
        &fixture.root,
        ScanOptions {
            max_bytes: 10,
            ..ScanOptions::default()
        },
    );
    assert!(!limited.summary.complete);
    assert_eq!(limited.summary.files, 0);
    assert_eq!(limited.summary.bytes, 0);
    assert_eq!(limited.summary.errors, 1);
    assert_eq!(limited.errors[0].code, "resource_limit");
    assert_eq!(limited.errors[0].path, ".gitignore");

    let exact = scan(
        &fixture.root,
        ScanOptions {
            max_bytes: 14,
            ..ScanOptions::default()
        },
    );
    assert!(exact.summary.complete, "{:?}", exact.errors);
    assert_eq!(exact.summary.files, 1);
    assert_eq!(exact.summary.bytes, 3);
}

#[test]
fn invalid_roots_and_resource_limits_fail_closed() {
    let fixture = Fixture::new("limits");
    fixture.write("a.txt", "abcd");
    fixture.write("b.txt", "efgh");
    assert_eq!(
        scan_directory(Path::new("relative"), &ScanOptions::default())
            .expect_err("relative root")
            .code,
        "invalid_path"
    );
    let file = fixture.root.join("a.txt");
    assert!(scan_directory(&file, &ScanOptions::default()).is_err());
    let limited = scan(
        &fixture.root,
        ScanOptions {
            max_files: 1,
            ..ScanOptions::default()
        },
    );
    assert!(!limited.summary.complete);
    assert!(
        limited
            .errors
            .iter()
            .any(|error| error.code == "resource_limit")
    );
    let bytes = scan(
        &fixture.root,
        ScanOptions {
            max_bytes: 4,
            ..ScanOptions::default()
        },
    );
    assert!(!bytes.summary.complete);
    assert_eq!(
        bytes.summary.bytes, 4,
        "ignore/config bytes never enter source-byte summary"
    );
    assert!(
        bytes
            .errors
            .iter()
            .any(|error| error.code == "resource_limit")
    );
}

#[test]
fn symlink_or_junction_is_rejected_without_reading_its_target() {
    let fixture = Fixture::new("reparse");
    fixture.write("root/keep.txt", "keep");
    fixture.write("outside/secret.txt", "sentinel");
    let root = fixture.root.join("root");
    let link = root.join("link");
    let target = fixture.root.join("outside");
    let created = std::process::Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(&link)
        .arg(&target)
        .status()
        .expect("create junction");
    assert!(
        created.success(),
        "junction fixture is required for this test"
    );
    let before = snapshot(&fixture.root.join("outside"));
    let report = scan(&root, ScanOptions::default());
    assert!(!report.summary.complete);
    assert!(
        report
            .errors
            .iter()
            .any(|error| error.code == "reparse_point")
    );
    assert_eq!(report.summary.files, 1);
    assert_eq!(snapshot(&target), before);
}

#[test]
fn max_depth_includes_the_boundary_directory_and_prunes_its_children() {
    let fixture = Fixture::new("depth");
    fixture.write("root.txt", "root file");
    let at_depth = |max_depth| {
        scan(
            &fixture.root,
            ScanOptions {
                max_depth,
                ..ScanOptions::default()
            },
        )
    };

    let root_only = at_depth(0);
    assert!(root_only.summary.complete, "{:?}", root_only.errors);
    assert_eq!(root_only.summary.directories, 1);
    assert_eq!(root_only.summary.files, 1);

    fixture.write("nested/file.txt", "boundary file");
    let at_limit = at_depth(1);
    assert!(at_limit.summary.complete, "{:?}", at_limit.errors);
    assert_eq!(at_limit.summary.directories, 2);
    assert_eq!(at_limit.summary.files, 2);

    fixture.write("nested/deep/file.txt", "pruned file");
    let beyond_limit = at_depth(1);
    assert!(!beyond_limit.summary.complete);
    assert_eq!(beyond_limit.summary.directories, 2);
    assert_eq!(beyond_limit.summary.files, 2);
    assert_eq!(beyond_limit.errors.len(), 1);
    assert_eq!(beyond_limit.errors[0].code, "depth_limit");
}

#[test]
fn report_bounds_diagnostic_details_without_losing_totals() {
    let fixture = Fixture::new("diagnostic-budget");
    for index in 0..1026 {
        fixture.write(&format!(".env.{index:04}"), "excluded");
        fixture.write(&format!("nested-{index:04}/file.txt"), "pruned");
    }
    let report = scan(
        &fixture.root,
        ScanOptions {
            max_depth: 0,
            ..ScanOptions::default()
        },
    );
    assert_eq!(report.summary.errors, 1026);
    assert_eq!(report.summary.skipped_entries, 1026);
    assert!(!report.summary.complete);
    assert_eq!(report.errors.len(), 1024);
    assert_eq!(report.limitations.len(), 1026);
    assert!(
        report
            .limitations
            .last()
            .unwrap()
            .contains("2 error details and 2 skip details omitted")
    );
}

#[test]
fn report_bounds_retained_path_bytes_for_long_nested_names() {
    let fixture = Fixture::new("report-path-budget");
    let long_directory = ["a".repeat(80), "b".repeat(80), "c".repeat(80)].join("/");
    fixture.write(
        &format!("{long_directory}/file.txt"),
        "long line\n".repeat(40_000),
    );
    let report = scan(
        &fixture.root,
        ScanOptions {
            max_findings: 40_000,
            max_line_length: 3,
            ..ScanOptions::default()
        },
    );
    assert_eq!(report.summary.files, 1);
    assert!(report.findings.is_empty());
    assert!(!report.summary.complete);
    assert!(report.errors.iter().any(|error| {
        error.code == "finding_limit" && error.message.contains("path byte limit")
    }));
}

#[test]
fn exact_finding_budget_still_allows_files_without_findings() {
    let fixture = Fixture::new("exact-finding-budget");
    fixture.write("line.txt", "too long");
    fixture.write("short.txt", "ok");
    let options = ScanOptions {
        max_findings: 1,
        max_line_length: 3,
        ..ScanOptions::default()
    };
    let exact = scan(&fixture.root, options.clone());
    assert!(exact.summary.complete, "{:?}", exact.errors);
    assert_eq!(exact.summary.findings, 1);
    assert_eq!(exact.summary.text_files, 2);
    assert_eq!(exact.summary.physical_lines, 2);

    fixture.write("extra.txt", "also too long");
    let exceeded = scan(&fixture.root, options);
    assert!(!exceeded.summary.complete);
    assert_eq!(exceeded.summary.findings, 1);
    assert_eq!(exceeded.summary.text_files, 3);
    assert_eq!(exceeded.summary.physical_lines, 2);
    assert_eq!(exceeded.errors.len(), 1);
    assert_eq!(exceeded.errors[0].code, "finding_limit");
}

#[test]
fn text_limit_reports_incomplete_results() {
    let fixture = Fixture::new("partial");
    fixture.write(
        "nested/deep/file.txt",
        "too long for the configured text limit",
    );
    let text = scan(
        &fixture.root,
        ScanOptions {
            max_text_bytes: 4,
            ..ScanOptions::default()
        },
    );
    assert!(!text.summary.complete);
    assert!(text.errors.iter().any(|error| error.code == "text_limit"));
}
