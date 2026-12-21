//! Stable data contract for the ProjectSight 0.1.0 Preview scanner.
//!
//! This is an MVP preview schema, not a T02/T04 acceptance contract.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::duplicates::DuplicateGroup;

pub const MVP_SCHEMA_VERSION: &str = "projectsight.scan.preview.v1";
pub const MVP_TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScanOptions {
    pub max_files: usize,
    pub max_bytes: u64,
    pub max_file_bytes: u64,
    pub max_text_bytes: u64,
    /// Threshold in Unicode scalar values for the preview line-length rule.
    pub max_line_length: usize,
    pub max_findings: usize,
    pub max_depth: usize,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            max_files: 100_000,
            max_bytes: 1024 * 1024 * 1024,
            max_file_bytes: 8 * 1024 * 1024,
            max_text_bytes: 2 * 1024 * 1024,
            max_line_length: 120,
            max_findings: 10_000,
            max_depth: 64,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScanSummary {
    pub directories: u64,
    pub files: u64,
    pub bytes: u64,
    pub text_files: u64,
    pub binary_files: u64,
    pub unreadable_files: u64,
    pub skipped_entries: u64,
    pub physical_lines: u64,
    pub findings: u64,
    pub errors: u64,
    pub complete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtensionStat {
    pub extension: String,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Finding {
    pub rule_id: String,
    pub severity: String,
    pub path: String,
    pub line: u64,
    pub measured_length: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScanError {
    pub code: String,
    pub path: String,
    pub message: String,
}

impl ScanError {
    pub fn new(
        code: impl Into<String>,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            path: path.into(),
            message: message.into(),
        }
    }

    pub fn is_input_error(&self) -> bool {
        matches!(
            self.code.as_str(),
            "root_missing"
                | "root_not_directory"
                | "root_is_link"
                | "root_unavailable"
                | "root_canonicalize_failed"
        )
    }
}

impl fmt::Display for ScanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} ({}) at {}",
            self.message, self.code, self.path
        )
    }
}

impl std::error::Error for ScanError {}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScanReport {
    pub schema_version: String,
    pub tool_version: String,
    pub mode: String,
    pub summary: ScanSummary,
    pub extensions: Vec<ExtensionStat>,
    pub findings: Vec<Finding>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub duplicates: Vec<DuplicateGroup>,
    pub errors: Vec<ScanError>,
    pub limitations: Vec<String>,
}

impl ScanReport {
    pub fn has_errors(&self) -> bool {
        !self.summary.complete || !self.errors.is_empty()
    }
}
