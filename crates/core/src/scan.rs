//! Bounded, read-only preview scan. This is not a T01/T03 acceptance claim.

use crate::duplicates::{ExactDuplicateAnalysis, Sha256Hasher, encode_sha256};
use crate::{ScanError, ScanOptions, ScanReport};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[cfg(target_os = "linux")]
use crate::mvp_unix::Directory;
#[cfg(windows)]
use crate::mvp_windows::Directory;
#[cfg(any(windows, target_os = "linux"))]
use crate::{
    ExtensionStat, Finding, MVP_SCHEMA_VERSION, MVP_TOOL_VERSION, ScanSummary,
    duplicates::{
        DEFAULT_MAX_DUPLICATE_CANDIDATES, DEFAULT_MAX_DUPLICATE_VERIFICATIONS, DuplicateCandidate,
        DuplicateError, DuplicateLimits, group_verified_exact, sha256_bytes,
    },
    mvp_quality::{LineLengthUnit, measure_overlong_lines},
    mvp_text::physical_lines,
};
#[cfg(any(windows, target_os = "linux"))]
use ignore::{
    Match,
    gitignore::{Gitignore, GitignoreBuilder},
};
#[cfg(any(windows, target_os = "linux"))]
use std::{collections::BTreeMap, ffi::OsStr, num::NonZeroUsize};

pub(crate) type DirectoryObjectId = (u64, [u8; 16]);
type PreviewBoundary<'a> = (&'a Path, Option<DirectoryObjectId>);

/// A project selected and verified by the restricted preview backend.
#[derive(Clone)]
pub struct PreviewProject {
    root: PathBuf,
    id: DirectoryObjectId,
}

impl PreviewProject {
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Stable opaque key for this selected directory object, without a path.
    pub fn storage_key(&self) -> String {
        let mut hasher = Sha256Hasher::new();
        hasher.update(b"projectsight.preview.project.v1\0");
        hasher.update(&self.id.0.to_le_bytes());
        hasher.update(&self.id.1);
        encode_sha256(&hasher.finalize())
    }
}

#[cfg(any(windows, target_os = "linux"))]
const MAX_DISCOVERED: usize = 250_000;
#[cfg(any(windows, target_os = "linux"))]
const MAX_DIAGNOSTIC_DETAILS: u64 = 1024;
#[cfg(any(windows, target_os = "linux"))]
const MAX_DIAGNOSTIC_TEXT_BYTES: usize = 512 * 1024;
#[cfg(any(windows, target_os = "linux"))]
const FIRST_ERROR_RESERVE_BYTES: usize = 8 * 1024;
#[cfg(any(windows, target_os = "linux"))]
const MAX_FINDING_PATH_BYTES: usize = 8 * 1024 * 1024;
#[cfg(all(test, any(windows, target_os = "linux")))]
const MAX_DUPLICATE_PATH_BYTES: usize = 64 * 1024;
#[cfg(all(not(test), any(windows, target_os = "linux")))]
const MAX_DUPLICATE_PATH_BYTES: usize = 16 * 1024 * 1024;
#[cfg(any(windows, target_os = "linux"))]
const MAX_IGNORE_BYTES: u64 = 64 * 1024;
#[cfg(any(windows, target_os = "linux"))]
const MAX_IGNORE_RULES: usize = 512;
#[cfg(any(windows, target_os = "linux"))]
const MAX_IGNORE_RULE_BYTES: usize = 1024;
#[cfg(any(windows, target_os = "linux"))]
const MAX_IGNORE_FILES: usize = 512;
#[cfg(any(windows, target_os = "linux"))]
const DEFAULT_PRUNES: &[&str] = &["node_modules", "target", "dist", "build", ".venv", "vendor"];

#[cfg(any(windows, target_os = "linux"))]
#[derive(Clone)]
struct Matcher {
    directory: PathBuf,
    matcher: Gitignore,
}

#[cfg(any(windows, target_os = "linux"))]
struct Scanner<'a, 'observer> {
    root: &'a Path,
    options: &'a ScanOptions,
    report: ScanReport,
    discovered: usize,
    ignore_files: usize,
    extensions: BTreeMap<String, (u64, u64)>,
    fatal: bool,
    read_bytes: u64,
    excluded_output: Option<PathBuf>,
    file_entries: usize,
    dir_entries: usize,
    diagnostic_text_bytes: usize,
    retained_skips: u64,
    finding_path_bytes: usize,
    collect_duplicates: bool,
    duplicate_path_bytes: usize,
    duplicate_path_budget_exceeded: bool,
    duplicate_candidates: Vec<DuplicateCandidate>,
    cancelled: Option<&'a AtomicBool>,
    progress: Option<&'observer mut dyn FnMut(ScanProgress)>,
}

/// Cumulative counters from the preview scan, with no paths or estimated total.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanProgress {
    pub files: u64,
    pub directories: u64,
    pub bytes: u64,
    pub skipped_entries: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateAnalysisReport {
    pub report: ScanReport,
    pub logical_duplicate_bytes: u64,
}

/// Scans a local directory through the platform's restricted handles.
///
/// Windows and Linux restricted-handle backends are wired in this preview.
/// Other platforms fail closed rather than falling back to ordinary filesystem
/// APIs.
pub fn scan_directory(root: &Path, options: &ScanOptions) -> Result<ScanReport, ScanError> {
    scan_directory_with_output(root, options, None)
}

/// Scans while permanently excluding an explicitly selected report path.
pub fn scan_directory_with_output(
    root: &Path,
    options: &ScanOptions,
    output: Option<&Path>,
) -> Result<ScanReport, ScanError> {
    scan_directory_inner(root, options, output, None, None, None)
}

/// Reports cumulative progress on the scanning thread and stops cooperatively.
/// Set the cancellation flag once and leave it set until this call returns.
/// A cancelled scan returns `scan_cancelled` without a partial report.
pub fn scan_directory_observed(
    root: &Path,
    options: &ScanOptions,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(ScanProgress),
) -> Result<ScanReport, ScanError> {
    observe_directory(root, None, options, cancelled, &mut progress)
}

/// Scans a directory and performs bounded exact-duplicate verification.
///
/// This is a development-preview analysis, not a formal T03 acceptance claim.
pub fn analyze_exact_duplicates(
    root: &Path,
    options: &ScanOptions,
) -> Result<DuplicateAnalysisReport, ScanError> {
    analyze_exact_duplicates_with_output(root, options, None)
}

/// Analyzes exact duplicates while excluding an explicitly selected report path.
pub fn analyze_exact_duplicates_with_output(
    root: &Path,
    options: &ScanOptions,
    output: Option<&Path>,
) -> Result<DuplicateAnalysisReport, ScanError> {
    analyze_directory_inner(root, options, output, None, None, None)
}

/// Checks that the preview root and application data are separate.
pub fn validate_preview_root(root: &Path, app_data: &Path) -> Result<(), ScanError> {
    select_preview_project(root, app_data).map(drop)
}

/// Verifies directory separation and records the selected project identity.
pub fn select_preview_project(root: &Path, app_data: &Path) -> Result<PreviewProject, ScanError> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        let (_, id) = Directory::open_preview_root(root, app_data, None, None)?;
        Ok(PreviewProject {
            root: root.to_path_buf(),
            id,
        })
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (root, app_data);
        Err(unsupported_platform("."))
    }
}

/// Rechecks the selected identity and application data separation before saving.
pub fn validate_selected_preview_project(
    project: &PreviewProject,
    app_data: &Path,
) -> Result<(), ScanError> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        Directory::open_preview_root(project.root(), app_data, None, Some(project.id)).map(drop)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (project, app_data);
        Err(unsupported_platform("."))
    }
}

/// Scans the same restricted root handle used to check application data separation.
pub fn scan_preview_directory_observed(
    root: &Path,
    app_data: &Path,
    options: &ScanOptions,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(ScanProgress),
) -> Result<ScanReport, ScanError> {
    observe_directory(
        root,
        Some((app_data, None)),
        options,
        cancelled,
        &mut progress,
    )
}

/// Scans only if the opened project root still has its selected object identity.
pub fn scan_selected_preview_project_observed(
    project: &PreviewProject,
    app_data: &Path,
    options: &ScanOptions,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(ScanProgress),
) -> Result<ScanReport, ScanError> {
    observe_directory(
        project.root(),
        Some((app_data, Some(project.id))),
        options,
        cancelled,
        &mut progress,
    )
}

/// Runs verified exact-duplicate analysis on the selected restricted project.
pub fn analyze_selected_preview_project_observed(
    project: &PreviewProject,
    app_data: &Path,
    options: &ScanOptions,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(ScanProgress),
) -> Result<DuplicateAnalysisReport, ScanError> {
    analyze_directory_inner(
        project.root(),
        options,
        None,
        Some(cancelled),
        Some(&mut progress),
        Some((app_data, Some(project.id))),
    )
    .map_err(|mut error| {
        error.path = ".".to_owned();
        error
    })
}

fn observe_directory(
    root: &Path,
    preview: Option<PreviewBoundary<'_>>,
    options: &ScanOptions,
    cancelled: &AtomicBool,
    progress: &mut dyn FnMut(ScanProgress),
) -> Result<ScanReport, ScanError> {
    scan_directory_inner(
        root,
        options,
        None,
        Some(cancelled),
        Some(progress),
        preview,
    )
    .map_err(|mut error| {
        error.path = ".".to_owned();
        error
    })
}

pub(crate) fn check_cancelled(cancelled: Option<&AtomicBool>) -> Result<(), ScanError> {
    if cancelled.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(ScanError::new("scan_cancelled", ".", "scan cancelled"));
    }
    Ok(())
}

fn scan_directory_inner(
    root: &Path,
    options: &ScanOptions,
    output: Option<&Path>,
    cancelled: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(ScanProgress)>,
    preview: Option<PreviewBoundary<'_>>,
) -> Result<ScanReport, ScanError> {
    validate_scan_request(root, options, cancelled)?;
    scan_platform(root, options, output, cancelled, progress, preview)
}

fn validate_scan_request(
    root: &Path,
    options: &ScanOptions,
    cancelled: Option<&AtomicBool>,
) -> Result<(), ScanError> {
    check_cancelled(cancelled)?;
    if !root.is_absolute()
        || root
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
        || root.to_str().is_none_or(|value| value.is_empty())
    {
        return Err(ScanError::new(
            "invalid_path",
            root.to_string_lossy(),
            "an absolute Unicode root without parent traversal is required",
        ));
    }
    for (name, value) in [
        ("max_files", options.max_files),
        (
            "max_text_bytes",
            usize::try_from(options.max_text_bytes).unwrap_or(usize::MAX),
        ),
        ("max_line_length", options.max_line_length),
        ("max_findings", options.max_findings),
    ] {
        if value == 0 {
            return Err(ScanError::new(
                "invalid_options",
                root.to_string_lossy(),
                format!("{name} must be positive"),
            ));
        }
    }
    if options.max_files > 100_000
        || options.max_text_bytes > 2 * 1024 * 1024
        || options.max_file_bytes > 8 * 1024 * 1024
        || options.max_bytes > 1024 * 1024 * 1024
        || options.max_findings > 50_000
        || options.max_depth > 64
    {
        return Err(ScanError::new(
            "invalid_options",
            root.to_string_lossy(),
            "preview limits exceed the configured safety ceiling",
        ));
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn scan_platform(
    root: &Path,
    _options: &ScanOptions,
    _output: Option<&Path>,
    _cancelled: Option<&AtomicBool>,
    _progress: Option<&mut dyn FnMut(ScanProgress)>,
    _preview: Option<PreviewBoundary<'_>>,
) -> Result<ScanReport, ScanError> {
    Err(unsupported_platform(root.to_string_lossy()))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn unsupported_platform(path: impl Into<String>) -> ScanError {
    ScanError::new(
        "unsupported_platform",
        path,
        "the preview has no restricted-handle backend on this platform; ordinary opens are forbidden",
    )
}

#[cfg(any(windows, target_os = "linux"))]
fn empty_report() -> ScanReport {
    ScanReport {
        schema_version: MVP_SCHEMA_VERSION.to_owned(), tool_version: MVP_TOOL_VERSION.to_owned(),
        mode: "preview".to_owned(), summary: ScanSummary {
            directories: 0, files: 0, bytes: 0, text_files: 0, binary_files: 0,
            unreadable_files: 0, skipped_entries: 0, physical_lines: 0, findings: 0,
            errors: 0, complete: true,
        }, extensions: Vec::new(), findings: Vec::new(), duplicates: Vec::new(), errors: Vec::new(),
        limitations: vec!["0.1.0 Preview: restricted-handle development preview only; not T01/T03 acceptance; native platform and race acceptance are not verified.".to_owned()],
    }
}

struct ScanExecution {
    report: ScanReport,
    candidates: Vec<DuplicateCandidate>,
    read_bytes: u64,
    root_id: DirectoryObjectId,
    duplicate_path_budget_exceeded: bool,
}

#[cfg(any(windows, target_os = "linux"))]
fn scan_platform(
    root: &Path,
    options: &ScanOptions,
    output: Option<&Path>,
    cancelled: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(ScanProgress)>,
    preview: Option<PreviewBoundary<'_>>,
) -> Result<ScanReport, ScanError> {
    scan_platform_execution(root, options, output, cancelled, progress, preview, false)
        .map(|execution| execution.report)
}

#[cfg(any(windows, target_os = "linux"))]
fn scan_platform_execution(
    root: &Path,
    options: &ScanOptions,
    output: Option<&Path>,
    cancelled: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(ScanProgress)>,
    preview: Option<PreviewBoundary<'_>>,
    collect_duplicates: bool,
) -> Result<ScanExecution, ScanError> {
    let directory = if let Some((app_data, selected_id)) = preview {
        Directory::open_preview_root(root, app_data, cancelled, selected_id)?.0
    } else {
        Directory::open_root(root, cancelled).map_err(|error| {
            if cancelled.is_some() && error.code != "scan_cancelled" {
                ScanError::new(
                    error.code,
                    ".",
                    "could not open the selected project directory",
                )
            } else {
                error
            }
        })?
    };
    check_cancelled(cancelled)?;
    directory
        .identity()
        .map_err(|error| ScanError::new(error.code, root.to_string_lossy(), error.message))?;
    let root_id = directory
        .object_id(root)
        .map_err(|error| ScanError::new(error.code, root.to_string_lossy(), error.message))?;
    let mut scanner = Scanner {
        root,
        options,
        report: empty_report(),
        discovered: 0,
        ignore_files: 0,
        extensions: BTreeMap::new(),
        fatal: false,
        read_bytes: 0,
        excluded_output: output
            .filter(|path| path.starts_with(root))
            .map(Path::to_path_buf),
        file_entries: 0,
        dir_entries: 0,
        diagnostic_text_bytes: 0,
        retained_skips: 0,
        finding_path_bytes: 0,
        collect_duplicates,
        duplicate_path_bytes: 0,
        duplicate_path_budget_exceeded: false,
        duplicate_candidates: Vec::new(),
        cancelled,
        progress,
    };
    scanner.report.summary.directories = 1;
    scanner.publish_progress();
    scanner.visit(directory, root.to_path_buf(), Vec::new(), 0)?;
    scanner.report.extensions = scanner
        .extensions
        .into_iter()
        .map(|(extension, (files, bytes))| ExtensionStat {
            extension,
            files,
            bytes,
        })
        .collect();
    scanner.report.summary.findings = scanner.report.findings.len() as u64;
    scanner.report.summary.complete = !scanner.fatal && scanner.report.summary.errors == 0;
    let omitted_errors = scanner.report.summary.errors - scanner.report.errors.len() as u64;
    let omitted_skips = scanner.report.summary.skipped_entries - scanner.retained_skips;
    if scanner.fatal && omitted_errors > 0 {
        scanner
            .report
            .limitations
            .push("Scan stopped at a resource limit".to_owned());
    }
    if omitted_errors > 0 || omitted_skips > 0 {
        scanner.report.limitations.push(format!(
            "Diagnostic budget: {omitted_errors} error details and {omitted_skips} skip details omitted"
        ));
    }
    check_cancelled(cancelled)?;
    Ok(ScanExecution {
        read_bytes: scanner.read_bytes,
        candidates: scanner.duplicate_candidates,
        root_id,
        duplicate_path_budget_exceeded: scanner.duplicate_path_budget_exceeded,
        report: scanner.report,
    })
}

#[cfg(any(windows, target_os = "linux"))]
fn analyze_directory_inner(
    root: &Path,
    options: &ScanOptions,
    output: Option<&Path>,
    cancelled: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(ScanProgress)>,
    preview: Option<PreviewBoundary<'_>>,
) -> Result<DuplicateAnalysisReport, ScanError> {
    analyze_directory_inner_with_hook(root, options, output, cancelled, progress, preview, |_| {})
}

#[cfg(any(windows, target_os = "linux"))]
fn analyze_directory_inner_with_hook(
    root: &Path,
    options: &ScanOptions,
    output: Option<&Path>,
    cancelled: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(ScanProgress)>,
    preview: Option<PreviewBoundary<'_>>,
    mut before_verify: impl FnMut(&Path),
) -> Result<DuplicateAnalysisReport, ScanError> {
    validate_scan_request(root, options, cancelled)?;
    let execution =
        scan_platform_execution(root, options, output, cancelled, progress, preview, true)?;
    if execution.duplicate_path_budget_exceeded {
        return Err(ScanError::new(
            "resource_limit",
            root.to_string_lossy(),
            "exact duplicate candidate path budget exceeded",
        ));
    }
    if execution.report.has_errors() {
        return Err(ScanError::new(
            "analysis_incomplete",
            root.to_string_lossy(),
            "exact duplicate analysis requires a complete scan",
        ));
    }
    let limits = DuplicateLimits {
        max_candidates: DEFAULT_MAX_DUPLICATE_CANDIDATES.min(options.max_files),
        max_verifications: DEFAULT_MAX_DUPLICATE_VERIFICATIONS.min(options.max_files),
    };
    let remaining = options.max_bytes.saturating_sub(execution.read_bytes);
    before_verify(root);
    let mut duplicates = verify_duplicate_candidates(
        root,
        execution.root_id,
        options,
        execution.candidates,
        limits,
        remaining,
        cancelled,
    )?;
    let mut report = execution.report;
    report.mode = "analyze-preview".to_owned();
    report.duplicates = std::mem::take(&mut duplicates.groups);
    Ok(DuplicateAnalysisReport {
        report,
        logical_duplicate_bytes: duplicates.logical_duplicate_bytes,
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn analyze_directory_inner(
    root: &Path,
    _options: &ScanOptions,
    _output: Option<&Path>,
    _cancelled: Option<&AtomicBool>,
    _progress: Option<&mut dyn FnMut(ScanProgress)>,
    _preview: Option<PreviewBoundary<'_>>,
) -> Result<DuplicateAnalysisReport, ScanError> {
    Err(unsupported_platform(root.to_string_lossy()))
}

#[cfg(any(windows, target_os = "linux"))]
fn verify_duplicate_candidates(
    root: &Path,
    expected_root_id: DirectoryObjectId,
    options: &ScanOptions,
    candidates: Vec<DuplicateCandidate>,
    limits: DuplicateLimits,
    mut remaining_bytes: u64,
    cancelled: Option<&AtomicBool>,
) -> Result<ExactDuplicateAnalysis, ScanError> {
    let root_directory = Directory::open_root(root, cancelled)?;
    let actual_root_id = root_directory
        .object_id(root)
        .map_err(|error| ScanError::new(error.code, root.to_string_lossy(), error.message))?;
    if actual_root_id != expected_root_id {
        return Err(ScanError::new(
            "project_root_changed",
            root.to_string_lossy(),
            "the project directory changed before duplicate verification",
        ));
    }
    let mut representative_cache: Option<(String, Vec<u8>)> = None;
    let result = group_verified_exact(candidates, limits, |representative, candidate| {
        check_cancelled(cancelled)?;
        let representative_is_cached = representative_cache
            .as_ref()
            .is_some_and(|(path, _)| path == &representative.path);
        let required_bytes = candidate.size.saturating_add(if representative_is_cached {
            0
        } else {
            representative.size
        });
        reserve_verification_budget(&mut remaining_bytes, required_bytes, &representative.path)?;
        let representative_bytes = if representative_is_cached {
            &representative_cache.as_ref().expect("checked above").1
        } else {
            let bytes = read_duplicate_candidate(
                &root_directory,
                root,
                representative,
                options,
                cancelled,
            )?;
            representative_cache = Some((representative.path.clone(), bytes));
            &representative_cache.as_ref().expect("just populated").1
        };
        let candidate_bytes =
            read_duplicate_candidate(&root_directory, root, candidate, options, cancelled)?;
        Ok::<_, ScanError>(representative_bytes == candidate_bytes.as_slice())
    });
    check_cancelled(cancelled)?;
    result.map_err(|error| map_duplicate_error(error, root))
}

#[cfg(any(windows, target_os = "linux"))]
fn read_duplicate_candidate(
    root_directory: &Directory,
    root: &Path,
    candidate: &DuplicateCandidate,
    options: &ScanOptions,
    cancelled: Option<&AtomicBool>,
) -> Result<Vec<u8>, ScanError> {
    let relative = Path::new(&candidate.path);
    let names: Vec<_> = relative
        .components()
        .map(|component| match component {
            std::path::Component::Normal(name) => Ok(name),
            _ => Err(ScanError::new(
                "invalid_path",
                candidate.path.clone(),
                "duplicate verification requires a normalized relative path",
            )),
        })
        .collect::<Result<_, _>>()?;
    let Some((file_name, directories)) = names.split_last() else {
        return Err(ScanError::new(
            "invalid_path",
            candidate.path.clone(),
            "duplicate candidate path is empty",
        ));
    };
    let full_path = root.join(relative);
    let file = if let Some((first, rest)) = directories.split_first() {
        let mut directory = root_directory
            .open_directory(first, &full_path)
            .map_err(|error| relative_error(error, &candidate.path))?;
        for name in rest {
            directory = directory
                .open_directory(name, &full_path)
                .map_err(|error| relative_error(error, &candidate.path))?;
        }
        directory
            .open_file(file_name, &full_path)
            .map_err(|error| relative_error(error, &candidate.path))?
    } else {
        root_directory
            .open_file(file_name, &full_path)
            .map_err(|error| relative_error(error, &candidate.path))?
    };
    let before = file
        .identity(&full_path)
        .map_err(|error| relative_error(error, &candidate.path))?;
    if before.links != 1 {
        return Err(ScanError::new(
            "multiple_links",
            candidate.path.clone(),
            "duplicate verification rejects multiply linked files",
        ));
    }
    if before.length != candidate.size || before.length > options.max_file_bytes {
        return Err(ScanError::new(
            "source_changed",
            candidate.path.clone(),
            "duplicate candidate size changed before verification",
        ));
    }
    let bytes = file
        .read_to_end(before.length, &full_path, cancelled)
        .map_err(|error| relative_error(error, &candidate.path))?;
    let after = file
        .identity(&full_path)
        .map_err(|error| relative_error(error, &candidate.path))?;
    if before != after || sha256_bytes(&bytes) != candidate.sha256 {
        return Err(ScanError::new(
            "source_changed",
            candidate.path.clone(),
            "duplicate candidate changed while it was verified",
        ));
    }
    Ok(bytes)
}

#[cfg(any(windows, target_os = "linux"))]
fn relative_error(error: ScanError, relative_path: &str) -> ScanError {
    ScanError::new(error.code, relative_path, error.message)
}

#[cfg(any(windows, target_os = "linux"))]
fn reserve_verification_budget(
    remaining: &mut u64,
    bytes: u64,
    path: &str,
) -> Result<(), ScanError> {
    *remaining = remaining.checked_sub(bytes).ok_or_else(|| {
        ScanError::new(
            "resource_limit",
            path,
            "exact duplicate verification exceeds the remaining read budget",
        )
    })?;
    Ok(())
}

#[cfg(any(windows, target_os = "linux"))]
fn map_duplicate_error(error: DuplicateError<ScanError>, root: &Path) -> ScanError {
    match error {
        DuplicateError::CandidateLimitExceeded { .. }
        | DuplicateError::VerificationLimitExceeded { .. } => {
            ScanError::new("resource_limit", root.to_string_lossy(), error.to_string())
        }
        DuplicateError::Verification { source, .. } => source,
        other => ScanError::new(
            "duplicate_verification_failed",
            root.to_string_lossy(),
            other.to_string(),
        ),
    }
}

#[cfg(any(windows, target_os = "linux"))]
fn ascii_lower(value: &OsStr) -> Option<String> {
    value.to_str().map(str::to_ascii_lowercase)
}
#[cfg(any(windows, target_os = "linux"))]
fn sensitive(name: &OsStr) -> bool {
    let Some(name) = ascii_lower(name) else {
        return true;
    };
    matches!(
        name.as_str(),
        ".git" | ".env" | ".envrc" | ".npmrc" | ".pypirc" | ".netrc" | ".ssh" | ".aws" | ".gnupg"
    ) || (name.starts_with(".env.")
        && !matches!(
            name.as_str(),
            ".env.example" | ".env.sample" | ".env.template"
        ))
}
#[cfg(any(windows, target_os = "linux"))]
fn report_path(root: &Path, path: &Path) -> String {
    let Some(relative) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
        return "<unavailable>".to_owned();
    };
    if relative.is_empty() {
        ".".to_owned()
    } else {
        #[cfg(windows)]
        {
            relative.replace('\\', "/")
        }
        #[cfg(not(windows))]
        {
            relative.to_owned()
        }
    }
}

#[cfg(any(windows, target_os = "linux"))]
impl Scanner<'_, '_> {
    fn remember_duplicate_candidate(&mut self, path: &Path, bytes: &[u8]) {
        if !self.collect_duplicates || self.duplicate_candidates.len() >= self.options.max_files {
            return;
        }
        let relative = report_path(self.root, path);
        if relative != "<unavailable>" {
            let Some(total) = self
                .duplicate_path_bytes
                .checked_add(relative.len())
                .filter(|total| *total <= MAX_DUPLICATE_PATH_BYTES)
            else {
                self.duplicate_path_budget_exceeded = true;
                return;
            };
            self.duplicate_path_bytes = total;
            self.duplicate_candidates.push(DuplicateCandidate::new(
                relative,
                bytes.len() as u64,
                sha256_bytes(bytes),
            ));
        }
    }

    fn publish_progress(&mut self) {
        if let Some(progress) = self.progress.as_mut() {
            let summary = &self.report.summary;
            progress(ScanProgress {
                files: summary.files,
                directories: summary.directories,
                bytes: summary.bytes,
                skipped_entries: summary.skipped_entries,
            });
        }
    }

    fn error(&mut self, code: impl Into<String>, path: &Path, message: impl Into<String>) {
        self.report.summary.errors += 1;
        if self.report.errors.len() as u64 >= MAX_DIAGNOSTIC_DETAILS {
            return;
        }
        let error = ScanError::new(code, report_path(self.root, path), message);
        if self.reserve_diagnostic(
            error.code.len() + error.path.len() + error.message.len(),
            MAX_DIAGNOSTIC_TEXT_BYTES,
        ) {
            self.report.errors.push(error);
        }
    }
    fn skip(&mut self, path: &Path, reason: &str) {
        self.report.summary.skipped_entries += 1;
        self.publish_progress();
        if self.retained_skips >= MAX_DIAGNOSTIC_DETAILS {
            return;
        }
        let detail = format!("{}: {reason}", report_path(self.root, path));
        let limit = if self.report.errors.is_empty() {
            MAX_DIAGNOSTIC_TEXT_BYTES - FIRST_ERROR_RESERVE_BYTES
        } else {
            MAX_DIAGNOSTIC_TEXT_BYTES
        };
        if self.reserve_diagnostic(detail.len(), limit) {
            self.report.limitations.push(detail);
            self.retained_skips += 1;
        }
    }
    fn reserve_diagnostic(&mut self, bytes: usize, limit: usize) -> bool {
        if bytes > limit.saturating_sub(self.diagnostic_text_bytes) {
            return false;
        }
        self.diagnostic_text_bytes += bytes;
        true
    }
    fn limit(&mut self, path: &Path, message: impl Into<String>) {
        if !self.fatal {
            self.error("resource_limit", path, message);
        }
        self.fatal = true;
    }
    fn discover(&mut self, path: &Path) -> bool {
        self.discovered += 1;
        if self.discovered > MAX_DISCOVERED {
            self.limit(path, "discovered-entry limit exceeded");
            false
        } else {
            true
        }
    }
    fn ignored(&self, matchers: &[Matcher], path: &Path, directory: bool) -> bool {
        for layer in matchers.iter().rev() {
            match layer.matcher.matched(
                layer
                    .directory
                    .join(path.strip_prefix(&layer.directory).unwrap_or(path)),
                directory,
            ) {
                Match::Ignore(_) => return true,
                Match::Whitelist(_) => return false,
                Match::None => {}
            }
        }
        false
    }
    fn reserve_read(&mut self, path: &Path, bytes: u64) -> bool {
        let Some(total) = self.read_bytes.checked_add(bytes) else {
            self.limit(path, "cumulative byte budget overflow");
            return false;
        };
        if total <= self.options.max_bytes {
            self.read_bytes = total;
            true
        } else {
            self.limit(path, "cumulative byte budget exceeded");
            false
        }
    }
    fn compile_ignore(&mut self, path: &Path, bytes: Vec<u8>) -> Option<Matcher> {
        self.ignore_files += 1;
        if self.ignore_files > MAX_IGNORE_FILES {
            self.limit(path, "ignore-file budget exceeded");
            return None;
        }
        let text =
            match std::str::from_utf8(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes)) {
                Ok(text) => text,
                Err(_) => {
                    self.error(
                        "invalid_ignore_encoding",
                        path,
                        "ignore file is not strict UTF-8; directory pruned",
                    );
                    return None;
                }
            };
        let mut builder = GitignoreBuilder::new(path.parent().unwrap_or(path));
        if builder.case_insensitive(false).is_err() {
            self.error("invalid_ignore", path, "could not configure ignore matcher");
            return None;
        }
        let mut rules = 0;
        for (index, line) in physical_lines(text).enumerate() {
            if check_cancelled(self.cancelled).is_err() {
                return None;
            }
            if !line.is_empty() && !line.starts_with('#') {
                rules += 1;
                if line.len() > MAX_IGNORE_RULE_BYTES || rules > MAX_IGNORE_RULES {
                    self.error(
                        "ignore_limit",
                        path,
                        "ignore rule size/count limit exceeded; directory pruned",
                    );
                    return None;
                }
            }
            if builder.add_line(None, line).is_err() {
                self.error(
                    "invalid_ignore",
                    path,
                    format!("invalid rule on line {}; directory pruned", index + 1),
                );
                return None;
            }
        }
        if check_cancelled(self.cancelled).is_err() {
            return None;
        }
        match builder.build() {
            Ok(matcher) => Some(Matcher {
                directory: path.parent().unwrap_or(path).to_path_buf(),
                matcher,
            }),
            Err(_) => {
                self.error(
                    "invalid_ignore",
                    path,
                    "could not compile ignore matcher; directory pruned",
                );
                None
            }
        }
    }
    fn visit(
        &mut self,
        directory: Directory,
        path: PathBuf,
        mut matchers: Vec<Matcher>,
        depth: usize,
    ) -> Result<(), ScanError> {
        let cancelled = self.cancelled;
        check_cancelled(cancelled)?;
        if self.fatal {
            return Ok(());
        }
        if let Err(error) = directory.identity() {
            self.error(error.code, &path, error.message);
            return Ok(());
        }
        let mut local_matcher = None;
        // Two bounded passes: the first finds and compiles a local .gitignore,
        // then the second visits entries immediately without retaining an
        // attacker-sized directory listing in memory.
        let result = directory.visit_entries(cancelled, |entry| {
            if self.fatal {
                return Err(ScanError::new(
                    "scan_stopped",
                    path.to_string_lossy(),
                    "scan stopped after a resource limit",
                ));
            }
            if entry.name == OsStr::new(".gitignore")
                && !entry.is_directory
                && !entry.is_reparse_point
                && !sensitive(&entry.name)
            {
                let file_path = path.join(&entry.name);
                let ignore_result = directory
                    .open_file(&entry.name, &file_path)
                    .and_then(|file| {
                        let before = file.identity(&file_path)?;
                        if before.links != 1 {
                            return Err(ScanError::new(
                                "multiple_links",
                                file_path.to_string_lossy(),
                                "ignore file has multiple hard links",
                            ));
                        }
                        if before.length > MAX_IGNORE_BYTES {
                            return Err(ScanError::new(
                                "file_too_large",
                                file_path.to_string_lossy(),
                                "ignore file exceeds its byte limit",
                            ));
                        }
                        if !self.reserve_read(&file_path, before.length) {
                            return Err(ScanError::new(
                                "scan_stopped",
                                file_path.to_string_lossy(),
                                "scan stopped after a resource limit",
                            ));
                        }
                        let bytes = file.read_to_end(before.length, &file_path, cancelled)?;
                        if file.identity(&file_path)? != before {
                            return Err(ScanError::new(
                                "source_changed",
                                file_path.to_string_lossy(),
                                "ignore file changed while reading",
                            ));
                        }
                        Ok(bytes)
                    });
                check_cancelled(cancelled)?;
                match ignore_result {
                    Ok(bytes) => {
                        local_matcher = self.compile_ignore(&file_path, bytes);
                        check_cancelled(cancelled)?;
                        if local_matcher.is_none() {
                            self.skip(
                                &path,
                                "ignore file could not be compiled completely; descendants pruned",
                            );
                            return Err(ScanError::new(
                                "ignore_pruned",
                                path.to_string_lossy(),
                                "directory pruned after incomplete ignore rules",
                            ));
                        }
                    }
                    Err(error) if error.code == "scan_stopped" => return Err(error),
                    Err(error) => {
                        self.error(error.code, &file_path, error.message);
                        self.skip(
                            &path,
                            "ignore file could not be read completely; descendants pruned",
                        );
                        return Err(ScanError::new(
                            "ignore_pruned",
                            path.to_string_lossy(),
                            "directory pruned after unreadable ignore rules",
                        ));
                    }
                }
            }
            Ok(())
        });
        check_cancelled(cancelled)?;
        if let Err(error) = result {
            if error.code != "ignore_pruned" && error.code != "scan_stopped" {
                self.error(error.code, &path, error.message);
            }
            return Ok(());
        }
        if let Some(matcher) = local_matcher {
            matchers.push(matcher);
        }
        let result = directory.visit_entries(cancelled, |entry| {
            if self.fatal {
                return Err(ScanError::new(
                    "scan_stopped",
                    path.to_string_lossy(),
                    "scan stopped after a resource limit",
                ));
            }
            let child = path.join(&entry.name);
            if !self.discover(&child) {
                return Err(ScanError::new(
                    "scan_stopped",
                    path.to_string_lossy(),
                    "scan stopped after a resource limit",
                ));
            }
            if entry.is_reparse_point {
                self.error(
                    "reparse_point",
                    &child,
                    "reparse point rejected; no target opened",
                );
                return Ok(());
            }
            if self.excluded_output.as_deref() == Some(child.as_path()) {
                self.skip(&child, "explicit report output excluded");
                return Ok(());
            }
            if sensitive(&entry.name) {
                self.skip(
                    &child,
                    "permanent or sensitive entry excluded before content access",
                );
                return Ok(());
            }
            if entry.is_directory
                && DEFAULT_PRUNES
                    .iter()
                    .any(|name| entry.name == OsStr::new(name))
            {
                self.skip(&child, "default generated/dependency directory pruned");
                return Ok(());
            }
            if self.ignored(&matchers, &child, entry.is_directory) {
                self.skip(&child, "ignored by a complete in-memory matcher");
                return Ok(());
            }
            if entry.is_directory {
                if depth == self.options.max_depth {
                    self.error(
                        "depth_limit",
                        &child,
                        "directory exceeds maximum scan depth and was pruned",
                    );
                    return Ok(());
                }
                if self.dir_entries >= self.options.max_files * 4 {
                    self.limit(&child, "directory entry budget exceeded");
                    return Ok(());
                }
                self.dir_entries += 1;
                match directory.open_directory(&entry.name, &child) {
                    Ok(child_directory) => {
                        self.report.summary.directories += 1;
                        check_cancelled(cancelled)?;
                        self.publish_progress();
                        self.visit(child_directory, child, matchers.clone(), depth + 1)?;
                    }
                    Err(error) => self.error(error.code, &child, error.message),
                }
            } else {
                let files_before = self.report.summary.files;
                self.file(&directory, &entry.name, &child);
                check_cancelled(cancelled)?;
                if self.report.summary.files != files_before {
                    self.publish_progress();
                }
            }
            Ok(())
        });
        check_cancelled(cancelled)?;
        if let Err(error) = result
            && error.code != "scan_stopped"
        {
            self.error(error.code, &path, error.message);
        }
        Ok(())
    }
    fn file(&mut self, directory: &Directory, name: &OsStr, path: &Path) {
        if self.file_entries >= self.options.max_files {
            self.limit(path, "file-count budget exceeded");
            return;
        }
        self.file_entries += 1;
        let file = match directory.open_file(name, path) {
            Ok(file) => file,
            Err(error) => {
                self.report.summary.unreadable_files += 1;
                self.error(error.code, path, error.message);
                return;
            }
        };
        let before = match file.identity(path) {
            Ok(identity) if identity.links == 1 => identity,
            Ok(_) => {
                self.error("multiple_links", path, "multiple hard links rejected");
                return;
            }
            Err(error) => {
                self.error(error.code, path, error.message);
                return;
            }
        };
        if before.length > self.options.max_file_bytes {
            self.error(
                "file_limit",
                path,
                "file exceeds max_file_bytes; content not read",
            );
            return;
        }
        if !self.reserve_read(path, before.length) {
            return;
        }
        let bytes = match file.read_to_end(before.length, path, self.cancelled) {
            Ok(bytes) => bytes,
            Err(error) if error.code == "scan_cancelled" => return,
            Err(error) => {
                self.report.summary.unreadable_files += 1;
                self.error(error.code, path, error.message);
                return;
            }
        };
        let after = match file.identity(path) {
            Ok(identity) => identity,
            Err(error) => {
                self.error(error.code, path, error.message);
                return;
            }
        };
        if before != after {
            self.error(
                "source_changed",
                path,
                "file identity or change metadata changed; facts discarded",
            );
            return;
        }
        self.report.summary.files += 1;
        self.report.summary.bytes += bytes.len() as u64;
        let extension = Path::new(name)
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let stat = self.extensions.entry(extension).or_default();
        stat.0 += 1;
        stat.1 += bytes.len() as u64;
        let text_exceeds_limit = bytes.len() as u64 > self.options.max_text_bytes;
        if text_exceeds_limit
            && !bytes
                .iter()
                .take(8 * 1024)
                .any(|byte| *byte == 0 || (*byte < 32 && !matches!(*byte, b'\t' | b'\r' | b'\n')))
        {
            self.report.summary.text_files += 1;
            self.remember_duplicate_candidate(path, &bytes);
            self.error(
                "text_limit",
                path,
                "text exceeds max_text_bytes; lines/findings unavailable",
            );
            return;
        }
        if text_exceeds_limit {
            if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
                self.report.summary.text_files += 1;
                self.remember_duplicate_candidate(path, &bytes);
                self.error(
                    "text_limit",
                    path,
                    "UTF-16 text exceeds max_text_bytes; lines/findings unavailable",
                );
            } else {
                self.report.summary.binary_files += 1;
            }
            return;
        }
        let Some(text) = decode(&bytes) else {
            self.report.summary.binary_files += 1;
            return;
        };
        if text.chars().any(|character| {
            (character < '\u{20}' && !matches!(character, '\t' | '\r' | '\n'))
                || character == '\u{7f}'
        }) {
            self.report.summary.binary_files += 1;
            return;
        }
        self.report.summary.text_files += 1;
        self.remember_duplicate_candidate(path, &bytes);
        let threshold = NonZeroUsize::new(self.options.max_line_length).expect("validated options");
        let remaining = self
            .options
            .max_findings
            .checked_sub(self.report.findings.len())
            .expect("bounded finding vector");
        match measure_overlong_lines(
            physical_lines(&text),
            LineLengthUnit::UnicodeScalars,
            threshold,
            remaining,
        ) {
            Ok(measurements) => {
                let relative_path = report_path(self.root, path);
                let path_bytes = relative_path.len().saturating_mul(measurements.len());
                if path_bytes > MAX_FINDING_PATH_BYTES - self.finding_path_bytes {
                    self.error("finding_limit", path, "finding path byte limit exceeded; this file's lines/findings were not published");
                    return;
                }
                self.finding_path_bytes += path_bytes;
                self.report.summary.physical_lines += physical_lines(&text).count() as u64;
                for measurement in measurements {
                    self.report.findings.push(Finding {
                        rule_id: "quality.line-length".to_owned(),
                        severity: "warning".to_owned(),
                        path: relative_path.clone(),
                        line: measurement.line_number as u64,
                        measured_length: measurement.measured_length,
                        message: format!(
                            "line exceeds {} Unicode scalar values",
                            self.options.max_line_length
                        ),
                    });
                }
            }
            Err(_) => self.error(
                "finding_limit",
                path,
                "finding limit exceeded; this file's lines/findings were not published",
            ),
        }
    }
}

#[cfg(any(windows, target_os = "linux"))]
fn decode(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(&[0xff, 0xfe, 0, 0]) || bytes.starts_with(&[0, 0, 0xfe, 0xff]) {
        return None;
    }
    if let Some(rest) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        return std::str::from_utf8(rest).ok().map(str::to_owned);
    }
    let little_endian = bytes.starts_with(&[0xff, 0xfe]);
    let big_endian = bytes.starts_with(&[0xfe, 0xff]);
    if (little_endian || big_endian) && !(bytes.len() - 2).is_multiple_of(2) {
        return None;
    }
    let (units, odd) = if let Some(rest) = bytes.strip_prefix(&[0xff, 0xfe]) {
        (rest, true)
    } else if let Some(rest) = bytes.strip_prefix(&[0xfe, 0xff]) {
        (rest, false)
    } else {
        (bytes, true)
    };
    let decoded = if little_endian || big_endian {
        let words = units.chunks_exact(2).map(|pair| {
            if odd {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        });
        char::decode_utf16(words)
            .collect::<Result<String, _>>()
            .ok()?
    } else {
        if bytes.contains(&0)
            || bytes
                .iter()
                .any(|byte| (*byte < 32 && !matches!(*byte, b'\t' | b'\r' | b'\n')) || *byte == 127)
        {
            return None;
        }
        std::str::from_utf8(bytes).ok()?.to_owned()
    };
    if decoded
        .chars()
        .any(|c| (c < '\u{20}' && !matches!(c, '\t' | '\r' | '\n')) || c == '\u{7f}')
    {
        None
    } else {
        Some(decoded)
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::*;
    use std::fs;

    fn test_root(label: &str) -> PathBuf {
        #[cfg(target_os = "linux")]
        {
            return crate::mvp_unix::test_temp_root(label);
        }
        #[cfg(windows)]
        {
            static NEXT_TEST_ROOT: std::sync::atomic::AtomicU64 =
                std::sync::atomic::AtomicU64::new(0);
            let sequence = NEXT_TEST_ROOT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root = std::env::temp_dir().join(format!(
                "projectsight-scan-{label}-{}-{nonce}-{sequence}",
                std::process::id(),
            ));
            fs::create_dir(&root).unwrap();
            root
        }
    }

    #[test]
    fn utf8_even_length_and_utf16_odd_length_are_distinguished() {
        assert_eq!(decode(b"ab").as_deref(), Some("ab"));
        assert!(decode(&[0xff, 0xfe, b'a']).is_none());
    }

    #[test]
    fn scan_respects_sensitive_and_output_boundaries() {
        let root = test_root("sensitive");
        fs::write(root.join("visible.txt"), "ok\n").unwrap();
        fs::write(root.join("ignored.txt"), "ignored\n").unwrap();
        fs::write(root.join(".gitignore"), "ignored.txt\n").unwrap();
        fs::write(root.join(".env"), "must-not-read\n").unwrap();
        let report = scan_directory_with_output(
            &root,
            &ScanOptions::default(),
            Some(&root.join("report.json")),
        )
        .unwrap();
        assert!(report.summary.complete, "{:?}", report.errors);
        assert_eq!(report.summary.files, 2);
        assert!(report.findings.is_empty());
        assert!(
            !report
                .errors
                .iter()
                .any(|error| error.path.contains(".env"))
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn oversized_binary_is_not_misclassified_as_text() {
        let root = test_root("binary");
        fs::write(root.join("blob.bin"), [0u8, 1, 2, 3, 4, 5]).unwrap();
        let options = ScanOptions {
            max_text_bytes: 2,
            ..ScanOptions::default()
        };
        let report = scan_directory(&root, &options).unwrap();
        assert!(report.summary.complete, "{:?}", report.errors);
        assert_eq!(report.summary.binary_files, 1);
        assert_eq!(report.summary.text_files, 0);
        assert_eq!(report.summary.physical_lines, 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exact_duplicate_analysis_groups_verified_text_files() {
        let root = test_root("duplicates");
        fs::write(root.join("b.txt"), "same\n").unwrap();
        fs::write(root.join("a.txt"), "same\n").unwrap();
        fs::write(root.join("c.txt"), "different\n").unwrap();
        let analysis = analyze_exact_duplicates(&root, &ScanOptions::default()).unwrap();
        assert!(analysis.report.summary.complete);
        assert_eq!(analysis.report.duplicates.len(), 1);
        let group = &analysis.report.duplicates[0];
        assert_eq!(group.size, 5);
        assert_eq!(group.members, ["a.txt", "b.txt"]);
        assert_eq!(group.duplicate_logical_bytes, 5);
        assert_eq!(analysis.logical_duplicate_bytes, 5);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exact_duplicate_analysis_requires_complete_scan_and_verification_budget() {
        let root = test_root("duplicate-limits");
        fs::write(root.join("a.txt"), "same\n").unwrap();
        fs::write(root.join("b.txt"), "same\n").unwrap();

        let incomplete = analyze_exact_duplicates(
            &root,
            &ScanOptions {
                max_files: 1,
                ..ScanOptions::default()
            },
        )
        .unwrap_err();
        assert_eq!(incomplete.code, "analysis_incomplete");

        let no_verification_budget = analyze_exact_duplicates(
            &root,
            &ScanOptions {
                max_bytes: 10,
                ..ScanOptions::default()
            },
        )
        .unwrap_err();
        assert_eq!(no_verification_budget.code, "resource_limit");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exact_duplicate_verification_rejects_root_replacement() {
        let root = test_root("duplicate-root");
        fs::write(root.join("a.txt"), "same\n").unwrap();
        fs::write(root.join("b.txt"), "same\n").unwrap();
        let moved = PathBuf::from(format!("{}-moved", root.display()));
        let error = analyze_directory_inner_with_hook(
            &root,
            &ScanOptions::default(),
            None,
            None,
            None,
            None,
            |path| {
                fs::rename(path, &moved).unwrap();
                fs::create_dir(path).unwrap();
                fs::write(path.join("a.txt"), "same\n").unwrap();
                fs::write(path.join("b.txt"), "same\n").unwrap();
            },
        )
        .unwrap_err();
        assert_eq!(error.code, "project_root_changed");
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(moved).unwrap();
    }

    #[test]
    fn exact_duplicate_candidate_paths_are_bounded() {
        let root = test_root("duplicate-paths");
        for index in 0..1_200 {
            let name = format!("{}-{index:04}.txt", "a".repeat(56));
            fs::write(root.join(name), []).unwrap();
        }
        let error = analyze_exact_duplicates(&root, &ScanOptions::default()).unwrap_err();
        assert_eq!(error.code, "resource_limit");
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_duplicate_verification_preserves_backslash_filenames() {
        let root = crate::mvp_unix::test_temp_root("duplicate-backslash");
        fs::write(root.join("a\\.env"), "same\n").unwrap();
        fs::write(root.join("b.txt"), "same\n").unwrap();
        fs::create_dir(root.join("a")).unwrap();
        fs::write(root.join("a").join(".env"), "protected\n").unwrap();
        let analysis = analyze_exact_duplicates(&root, &ScanOptions::default()).unwrap();
        assert_eq!(analysis.report.duplicates.len(), 1);
        assert_eq!(analysis.report.duplicates[0].members, ["a\\.env", "b.txt"]);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_scan_keeps_empty_text_and_rejects_links_before_reading() {
        use std::os::unix::fs::symlink;

        let root = crate::mvp_unix::test_temp_root("links");
        fs::write(root.join("empty.txt"), []).unwrap();
        fs::write(root.join("real.txt"), "content\n").unwrap();
        fs::hard_link(root.join("real.txt"), root.join("alias.txt")).unwrap();
        symlink("real.txt", root.join("link.txt")).unwrap();

        let report = scan_directory(&root, &ScanOptions::default()).unwrap();
        assert_eq!(report.summary.files, 1);
        assert_eq!(report.summary.text_files, 1);
        assert_eq!(report.summary.bytes, 0);
        assert_eq!(report.summary.physical_lines, 0);
        assert!(!report.summary.complete);
        assert_eq!(
            report
                .errors
                .iter()
                .filter(|error| error.code == "multiple_links")
                .count(),
            2
        );
        assert!(
            report
                .errors
                .iter()
                .any(|error| error.code == "reparse_point")
        );
        assert!(
            report
                .errors
                .iter()
                .all(|error| !Path::new(&error.path).is_absolute())
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_scan_cancels_and_detects_selected_root_replacement() {
        let fixture = crate::mvp_unix::test_temp_root("root");
        let project = fixture.join("project");
        let app_data = fixture.join("app-data");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir(&app_data).unwrap();
        fs::write(project.join("file.txt"), "one\n").unwrap();

        let cancelled = AtomicBool::new(true);
        let error = scan_directory_observed(&project, &ScanOptions::default(), &cancelled, |_| {})
            .unwrap_err();
        assert_eq!(error.code, "scan_cancelled");

        let selected = select_preview_project(&project, &app_data).unwrap();
        let moved = fixture.join("moved");
        fs::rename(&project, &moved).unwrap();
        fs::create_dir(&project).unwrap();
        fs::write(project.join("replacement.txt"), "two\n").unwrap();
        assert_eq!(
            validate_selected_preview_project(&selected, &app_data)
                .unwrap_err()
                .code,
            "project_root_changed"
        );

        fs::remove_dir_all(fixture).unwrap();
    }
}
