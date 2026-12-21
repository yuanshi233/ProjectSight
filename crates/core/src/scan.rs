//! Bounded, read-only preview scan. This is not a T01/T03 acceptance claim.

use crate::mvp_quality::{LineLengthUnit, measure_overlong_lines};
use crate::mvp_text::physical_lines;
#[cfg(windows)]
use crate::mvp_windows::Directory;
use crate::{
    ExtensionStat, Finding, MVP_SCHEMA_VERSION, MVP_TOOL_VERSION, ScanError, ScanOptions,
    ScanReport, ScanSummary,
};
use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

const MAX_DISCOVERED: usize = 250_000;
const MAX_IGNORE_BYTES: u64 = 64 * 1024;
const MAX_IGNORE_RULES: usize = 512;
const MAX_IGNORE_RULE_BYTES: usize = 1024;
const MAX_IGNORE_FILES: usize = 512;
const DEFAULT_PRUNES: &[&str] = &["node_modules", "target", "dist", "build", ".venv", "vendor"];

#[cfg(windows)]
#[derive(Clone)]
struct Matcher {
    matcher: Gitignore,
}

#[cfg(windows)]
struct Scanner<'a> {
    options: &'a ScanOptions,
    report: ScanReport,
    discovered: usize,
    ignore_files: usize,
    extensions: BTreeMap<String, (u64, u64)>,
    read_bytes: u64,
    fatal: bool,
}

/// Scans a local directory through the platform's restricted handles.
///
/// Only the Windows restricted-handle backend is wired in this preview. Other
/// platforms fail closed rather than falling back to ordinary filesystem APIs.
pub fn scan_directory(root: &Path, options: &ScanOptions) -> Result<ScanReport, ScanError> {
    if !root.is_absolute()
        || root
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
        || root.to_str().is_none_or(|value| value.is_empty())
    {
        return Err(ScanError::new(
            "invalid_path",
            display_path(root),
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
                display_path(root),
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
            display_path(root),
            "preview limits exceed the configured safety ceiling",
        ));
    }
    scan_platform(root, options)
}

#[cfg(not(windows))]
fn scan_platform(root: &Path, _options: &ScanOptions) -> Result<ScanReport, ScanError> {
    Err(ScanError::new(
        "unsupported_platform",
        display_path(root),
        "the preview has no restricted-handle backend on this platform; ordinary opens are forbidden",
    ))
}

#[cfg(windows)]
fn empty_report() -> ScanReport {
    ScanReport {
        schema_version: MVP_SCHEMA_VERSION.to_owned(), tool_version: MVP_TOOL_VERSION.to_owned(),
        mode: "preview".to_owned(), summary: ScanSummary {
            directories: 0, files: 0, bytes: 0, text_files: 0, binary_files: 0,
            unreadable_files: 0, skipped_entries: 0, physical_lines: 0, findings: 0,
            errors: 0, complete: true,
        }, extensions: Vec::new(), findings: Vec::new(), errors: Vec::new(),
        limitations: vec!["0.1.0 Preview: Windows restricted-handle development preview only; not T01/T03 acceptance; cancellation and native race/platform acceptance are not verified.".to_owned()],
    }
}

#[cfg(windows)]
fn scan_platform(root: &Path, options: &ScanOptions) -> Result<ScanReport, ScanError> {
    let directory = Directory::open_root(root)?;
    directory
        .identity()
        .map_err(|error| ScanError::new(error.code, display_path(root), error.message))?;
    let mut scanner = Scanner {
        options,
        report: empty_report(),
        discovered: 0,
        ignore_files: 0,
        extensions: BTreeMap::new(),
        read_bytes: 0,
        fatal: false,
    };
    scanner.report.summary.directories = 1;
    scanner.visit(directory, root.to_path_buf(), Vec::new(), 0);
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
    scanner.report.summary.complete = !scanner.fatal && scanner.report.errors.is_empty();
    Ok(scanner.report)
}

#[cfg(windows)]
fn ascii_lower(value: &OsStr) -> Option<String> {
    value.to_str().map(str::to_ascii_lowercase)
}
#[cfg(windows)]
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
#[cfg(windows)]
fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(windows)]
impl Scanner<'_> {
    fn error(&mut self, code: impl Into<String>, path: &Path, message: impl Into<String>) {
        self.report.summary.errors += 1;
        self.report
            .errors
            .push(ScanError::new(code, display_path(path), message));
    }
    fn skip(&mut self, path: &Path, reason: &str) {
        self.report.summary.skipped_entries += 1;
        self.report
            .limitations
            .push(format!("{}: {reason}", display_path(path)));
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
            match layer.matcher.matched(path, directory) {
                Match::Ignore(_) => return true,
                Match::Whitelist(_) => return false,
                Match::None => {}
            }
        }
        false
    }
    fn reserve_read(&mut self, path: &Path, bytes: u64) -> bool {
        match self.read_bytes.checked_add(bytes) {
            Some(total) if total <= self.options.max_bytes => {
                self.read_bytes = total;
                true
            }
            _ => {
                self.limit(path, "cumulative byte budget exceeded");
                false
            }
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
        if let Err(error) = builder.case_insensitive(false) {
            self.error("invalid_ignore", path, error.to_string());
            return None;
        }
        let mut rules = 0;
        for line in crate::mvp_text::physical_lines(text) {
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
            if let Err(error) = builder.add_line(Some(path.to_path_buf()), line) {
                self.error(
                    "invalid_ignore",
                    path,
                    format!("complete matcher rejected: {error}"),
                );
                return None;
            }
        }
        match builder.build() {
            Ok(matcher) => Some(Matcher { matcher }),
            Err(error) => {
                self.error(
                    "invalid_ignore",
                    path,
                    format!("complete matcher rejected: {error}"),
                );
                None
            }
        }
    }
    fn read_ignore(&mut self, directory: &Directory, path: &Path) -> Option<Matcher> {
        let result = directory
            .open_file(OsStr::new(".gitignore"), path)
            .and_then(|file| {
                let before = file.identity(path)?;
                if before.links != 1 {
                    return Err(ScanError::new(
                        "multiple_links",
                        display_path(path),
                        "multiple hard links rejected",
                    ));
                }
                if before.length > MAX_IGNORE_BYTES {
                    return Err(ScanError::new(
                        "ignore_limit",
                        display_path(path),
                        "ignore file exceeds its byte budget; directory pruned",
                    ));
                }
                let bytes = file.read_to_end(MAX_IGNORE_BYTES, path)?;
                let after = file.identity(path)?;
                if before != after {
                    return Err(ScanError::new(
                        "source_changed",
                        display_path(path),
                        "ignore file changed while reading",
                    ));
                }
                Ok(bytes)
            });
        match result {
            Ok(bytes) => {
                if !self.reserve_read(path, bytes.len() as u64) {
                    return None;
                }
                self.compile_ignore(path, bytes)
            }
            Err(error) => {
                self.error(error.code, path, error.message);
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
    ) {
        if self.fatal {
            return;
        }
        if depth > self.options.max_depth {
            self.error(
                "depth_limit",
                &path,
                "maximum directory depth exceeded; directory pruned",
            );
            return;
        }
        let mut entries = Vec::new();
        let result = directory.visit_entries(|entry| {
            entries.push(entry);
            Ok(())
        });
        if let Err(error) = result {
            self.error(error.code, &path, error.message);
            return;
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        if entries
            .iter()
            .any(|entry| entry.name == OsStr::new(".gitignore"))
        {
            let file_path = path.join(".gitignore");
            match self.read_ignore(&directory, &file_path) {
                Some(matcher) => matchers.push(matcher),
                None if self.fatal => return,
                None => {
                    self.skip(
                        &path,
                        "ignore file could not be compiled completely; descendants pruned",
                    );
                    return;
                }
            }
        }
        if directory.identity().is_err() {
            self.error(
                "directory_identity",
                &path,
                "directory identity unavailable; directory pruned",
            );
            return;
        }
        for entry in entries {
            if self.fatal {
                break;
            }
            let child = path.join(&entry.name);
            if !self.discover(&child) {
                break;
            }
            if entry.is_reparse_point {
                self.error(
                    "reparse_point",
                    &child,
                    "reparse point rejected; no target opened",
                );
                continue;
            }
            if sensitive(&entry.name) {
                self.skip(
                    &child,
                    "permanent or sensitive entry excluded before content access",
                );
                continue;
            }
            if entry.is_directory
                && DEFAULT_PRUNES
                    .iter()
                    .any(|name| entry.name == OsStr::new(name))
            {
                self.skip(&child, "default generated/dependency directory pruned");
                continue;
            }
            if self.ignored(&matchers, &child, entry.is_directory) {
                self.skip(&child, "ignored by a complete in-memory matcher");
                continue;
            }
            if entry.is_directory {
                match directory.open_directory(&entry.name, &child) {
                    Ok(child_directory) => {
                        self.report.summary.directories += 1;
                        self.visit(child_directory, child, matchers.clone(), depth + 1);
                    }
                    Err(error) => self.error(error.code, &child, error.message),
                }
            } else {
                self.file(&directory, &entry.name, &child);
            }
        }
    }
    fn file(&mut self, directory: &Directory, name: &OsStr, path: &Path) {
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
        if self.report.summary.files >= self.options.max_files as u64 {
            self.limit(path, "file-count budget exceeded");
            return;
        }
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
        let bytes = match file.read_to_end(self.options.max_file_bytes, path) {
            Ok(bytes) => bytes,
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
        if bytes.len() as u64 > self.options.max_text_bytes {
            self.error(
                "text_limit",
                path,
                "text exceeds max_text_bytes; lines/findings unavailable",
            );
            return;
        }
        let Some(text) = decode(&bytes) else {
            self.report.summary.binary_files += 1;
            return;
        };
        self.report.summary.text_files += 1;
        let threshold = NonZeroUsize::new(self.options.max_line_length).expect("validated options");
        let remaining = self.options.max_findings - self.report.findings.len();
        let Some(limit) = NonZeroUsize::new(remaining) else {
            self.error(
                "finding_limit",
                path,
                "finding budget exhausted; further findings are not published",
            );
            return;
        };
        match measure_overlong_lines(
            physical_lines(&text),
            LineLengthUnit::UnicodeScalars,
            threshold,
            limit,
        ) {
            Ok(measurements) => {
                self.report.summary.physical_lines += physical_lines(&text).count() as u64;
                for measurement in measurements {
                    self.report.findings.push(Finding {
                        rule_id: "quality.line-length".to_owned(),
                        severity: "warning".to_owned(),
                        path: display_path(path),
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

#[cfg(windows)]
fn decode(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(&[0xff, 0xfe, 0, 0]) || bytes.starts_with(&[0, 0, 0xfe, 0xff]) {
        return None;
    }
    if let Some(rest) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        return std::str::from_utf8(rest).ok().map(str::to_owned);
    }
    let (units, odd) = if let Some(rest) = bytes.strip_prefix(&[0xff, 0xfe]) {
        (rest, true)
    } else if let Some(rest) = bytes.strip_prefix(&[0xfe, 0xff]) {
        (rest, false)
    } else {
        (bytes, true)
    };
    if (bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]))
        && units.len() % 2 != 0
    {
        return None;
    }
    let decoded = if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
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
