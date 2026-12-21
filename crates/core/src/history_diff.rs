//! Pure comparison of two preview scan reports.
//!
//! This module never changes stored reports. It returns no finding differences
//! unless both reports prove comparable coverage for the same project.
//! Preview findings have no persisted fingerprint, so the preview key uses
//! only rule ID, relative path, and the scanner's rule message.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::mvp::{Finding, ScanReport};

/// Why two reports cannot be compared safely.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum IncomparableReason {
    DifferentProject,
    SchemaVersionMismatch {
        previous: String,
        current: String,
    },
    ToolVersionMismatch {
        previous: String,
        current: String,
    },
    ModeMismatch {
        previous: String,
        current: String,
    },
    PreviousIncomplete,
    CurrentIncomplete,
    CoverageChanged {
        previous_skipped: u64,
        current_skipped: u64,
        previous_unreadable: u64,
        current_unreadable: u64,
    },
    LimitationsMismatch {
        previous: Vec<String>,
        current: Vec<String>,
    },
}

/// A finding present in both reports under the same stable key and severity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistentFinding {
    pub previous: Finding,
    pub current: Finding,
}

/// A finding present under the same stable key whose severity changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeverityChangedFinding {
    pub previous: Finding,
    pub current: Finding,
}

/// Counts for a comparable report pair.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffCounts {
    pub added: usize,
    pub persistent: usize,
    pub resolved: usize,
    pub severity_changed: usize,
}

/// Deterministic difference between two scan reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportDiff {
    pub comparable: bool,
    pub incomparable_reasons: Vec<IncomparableReason>,
    pub added: Vec<Finding>,
    pub persistent: Vec<PersistentFinding>,
    pub resolved: Vec<Finding>,
    pub severity_changed: Vec<SeverityChangedFinding>,
    pub counts: DiffCounts,
}

type FindingKey = (String, String, String);

fn finding_key(finding: &Finding) -> FindingKey {
    (
        finding.rule_id.clone(),
        finding.path.clone(),
        finding.message.clone(),
    )
}

fn sorted_limitations(report: &ScanReport) -> Vec<String> {
    let mut limitations = report.limitations.clone();
    limitations.sort();
    limitations
}

fn incomparable_reasons(
    previous: &ScanReport,
    current: &ScanReport,
    same_project: bool,
) -> Vec<IncomparableReason> {
    let mut reasons = Vec::new();
    if !same_project {
        reasons.push(IncomparableReason::DifferentProject);
    }
    if previous.schema_version != current.schema_version {
        reasons.push(IncomparableReason::SchemaVersionMismatch {
            previous: previous.schema_version.clone(),
            current: current.schema_version.clone(),
        });
    }
    if previous.tool_version != current.tool_version {
        reasons.push(IncomparableReason::ToolVersionMismatch {
            previous: previous.tool_version.clone(),
            current: current.tool_version.clone(),
        });
    }
    if previous.mode != current.mode {
        reasons.push(IncomparableReason::ModeMismatch {
            previous: previous.mode.clone(),
            current: current.mode.clone(),
        });
    }
    if !previous.summary.complete || previous.summary.errors != 0 || !previous.errors.is_empty() {
        reasons.push(IncomparableReason::PreviousIncomplete);
    }
    if !current.summary.complete || current.summary.errors != 0 || !current.errors.is_empty() {
        reasons.push(IncomparableReason::CurrentIncomplete);
    }
    if previous.summary.skipped_entries != current.summary.skipped_entries
        || previous.summary.unreadable_files != current.summary.unreadable_files
    {
        reasons.push(IncomparableReason::CoverageChanged {
            previous_skipped: previous.summary.skipped_entries,
            current_skipped: current.summary.skipped_entries,
            previous_unreadable: previous.summary.unreadable_files,
            current_unreadable: current.summary.unreadable_files,
        });
    }
    let previous_limitations = sorted_limitations(previous);
    let current_limitations = sorted_limitations(current);
    if previous_limitations != current_limitations {
        reasons.push(IncomparableReason::LimitationsMismatch {
            previous: previous_limitations,
            current: current_limitations,
        });
    }
    reasons
}

fn position_key(finding: &Finding) -> (u64, usize, &str) {
    (finding.line, finding.measured_length, &finding.severity)
}

fn group_findings(findings: &[Finding]) -> BTreeMap<FindingKey, Vec<Finding>> {
    let mut groups: BTreeMap<FindingKey, Vec<Finding>> = BTreeMap::new();
    for finding in findings {
        groups
            .entry(finding_key(finding))
            .or_default()
            .push(finding.clone());
    }
    for group in groups.values_mut() {
        group.sort_by(|left, right| position_key(left).cmp(&position_key(right)));
    }
    groups
}

fn compare_group(
    mut previous: Vec<Finding>,
    mut current: Vec<Finding>,
    added: &mut Vec<Finding>,
    persistent: &mut Vec<PersistentFinding>,
    resolved: &mut Vec<Finding>,
    severity_changed: &mut Vec<SeverityChangedFinding>,
) {
    let severities: BTreeSet<String> = previous
        .iter()
        .chain(current.iter())
        .map(|finding| finding.severity.clone())
        .collect();
    let mut previous_used = vec![false; previous.len()];
    let mut current_used = vec![false; current.len()];

    for severity in severities {
        let previous_matches: Vec<_> = previous
            .iter()
            .enumerate()
            .filter(|(_, finding)| finding.severity == severity)
            .map(|(index, _)| index)
            .collect();
        let current_matches: Vec<_> = current
            .iter()
            .enumerate()
            .filter(|(_, finding)| finding.severity == severity)
            .map(|(index, _)| index)
            .collect();
        for (previous_index, current_index) in previous_matches.into_iter().zip(current_matches) {
            previous_used[previous_index] = true;
            current_used[current_index] = true;
            persistent.push(PersistentFinding {
                previous: previous[previous_index].clone(),
                current: current[current_index].clone(),
            });
        }
    }

    let previous_rest: Vec<_> = previous
        .drain(..)
        .zip(previous_used)
        .filter_map(|(finding, used)| (!used).then_some(finding))
        .collect();
    let current_rest: Vec<_> = current
        .drain(..)
        .zip(current_used)
        .filter_map(|(finding, used)| (!used).then_some(finding))
        .collect();
    let paired = previous_rest.len().min(current_rest.len());
    for index in 0..paired {
        severity_changed.push(SeverityChangedFinding {
            previous: previous_rest[index].clone(),
            current: current_rest[index].clone(),
        });
    }
    resolved.extend(previous_rest.into_iter().skip(paired));
    added.extend(current_rest.into_iter().skip(paired));
}

/// Compares two reports without altering either report.
///
/// `same_project` must be established by the caller from trusted project
/// identity. This preview module has no project identifier in `ScanReport`.
pub fn diff_scan_reports(
    previous: &ScanReport,
    current: &ScanReport,
    same_project: bool,
) -> ReportDiff {
    let incomparable_reasons = incomparable_reasons(previous, current, same_project);
    if !incomparable_reasons.is_empty() {
        return ReportDiff {
            comparable: false,
            incomparable_reasons,
            added: Vec::new(),
            persistent: Vec::new(),
            resolved: Vec::new(),
            severity_changed: Vec::new(),
            counts: DiffCounts::default(),
        };
    }

    let mut previous_groups = group_findings(&previous.findings);
    let mut current_groups = group_findings(&current.findings);
    let mut added = Vec::new();
    let mut persistent = Vec::new();
    let mut resolved = Vec::new();
    let mut severity_changed = Vec::new();

    let keys: BTreeSet<FindingKey> = previous_groups
        .keys()
        .chain(current_groups.keys())
        .cloned()
        .collect();
    for key in keys {
        let previous = previous_groups.remove(&key).unwrap_or_default();
        let current = current_groups.remove(&key).unwrap_or_default();
        if previous.is_empty() {
            added.extend(current);
            continue;
        }
        if current.is_empty() {
            resolved.extend(previous);
            continue;
        }
        compare_group(
            previous,
            current,
            &mut added,
            &mut persistent,
            &mut resolved,
            &mut severity_changed,
        );
    }

    let mut diff = ReportDiff {
        comparable: true,
        incomparable_reasons: Vec::new(),
        added,
        persistent,
        resolved,
        severity_changed,
        counts: DiffCounts::default(),
    };
    diff.counts = DiffCounts {
        added: diff.added.len(),
        persistent: diff.persistent.len(),
        resolved: diff.resolved.len(),
        severity_changed: diff.severity_changed.len(),
    };
    diff
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mvp::{MVP_SCHEMA_VERSION, MVP_TOOL_VERSION, ScanSummary};

    fn finding(rule_id: &str, severity: &str, path: &str, line: u64) -> Finding {
        Finding {
            rule_id: rule_id.to_owned(),
            severity: severity.to_owned(),
            path: path.to_owned(),
            line,
            measured_length: 140,
            message: "line exceeds 120 Unicode scalar values".to_owned(),
        }
    }

    fn report(findings: Vec<Finding>) -> ScanReport {
        ScanReport {
            schema_version: MVP_SCHEMA_VERSION.to_owned(),
            tool_version: MVP_TOOL_VERSION.to_owned(),
            mode: "preview".to_owned(),
            summary: ScanSummary {
                directories: 1,
                files: 2,
                bytes: 120,
                text_files: 2,
                binary_files: 0,
                unreadable_files: 0,
                skipped_entries: 0,
                physical_lines: 4,
                findings: findings.len() as u64,
                errors: 0,
                complete: true,
            },
            extensions: Vec::new(),
            findings,
            duplicates: Vec::new(),
            errors: Vec::new(),
            limitations: vec!["preview coverage".to_owned()],
        }
    }

    #[test]
    fn identical_reports_have_no_differences() {
        let findings = vec![
            finding("quality.line-length", "warning", "a.rs", 2),
            finding("quality.line-length", "warning", "b.rs", 6),
        ];
        let diff = diff_scan_reports(&report(findings.clone()), &report(findings), true);
        assert!(diff.comparable);
        assert!(diff.incomparable_reasons.is_empty());
        assert_eq!(
            diff.counts,
            DiffCounts {
                added: 0,
                persistent: 2,
                resolved: 0,
                severity_changed: 0,
            }
        );
    }

    #[test]
    fn added_and_resolved_findings_are_classified() {
        let previous = report(vec![finding("quality.line-length", "warning", "old.rs", 2)]);
        let current = report(vec![finding("quality.line-length", "warning", "new.rs", 3)]);
        let diff = diff_scan_reports(&previous, &current, true);
        assert!(diff.comparable);
        assert_eq!(diff.added[0].path, "new.rs");
        assert_eq!(diff.resolved[0].path, "old.rs");
        assert_eq!(diff.counts.added, 1);
        assert_eq!(diff.counts.resolved, 1);
    }

    #[test]
    fn line_shifts_remain_persistent() {
        let previous = report(vec![finding(
            "quality.line-length",
            "warning",
            "src/lib.rs",
            10,
        )]);
        let mut current_finding = finding("quality.line-length", "warning", "src/lib.rs", 14);
        current_finding.measured_length = 151;
        let current = report(vec![current_finding]);
        let diff = diff_scan_reports(&previous, &current, true);
        assert_eq!(diff.counts.persistent, 1);
        assert_eq!(diff.counts.added, 0);
        assert_eq!(diff.counts.resolved, 0);
        assert_eq!(diff.persistent[0].previous.line, 10);
        assert_eq!(diff.persistent[0].current.line, 14);
    }

    #[test]
    fn severity_changes_are_not_reported_as_new_or_resolved() {
        let previous = report(vec![finding(
            "quality.line-length",
            "warning",
            "src/lib.rs",
            10,
        )]);
        let current = report(vec![finding(
            "quality.line-length",
            "error",
            "src/lib.rs",
            10,
        )]);
        let diff = diff_scan_reports(&previous, &current, true);
        assert_eq!(diff.counts.severity_changed, 1);
        assert_eq!(diff.counts.persistent, 0);
        assert_eq!(diff.counts.added, 0);
        assert_eq!(diff.counts.resolved, 0);
        assert_eq!(diff.severity_changed[0].current.severity, "error");
    }

    #[test]
    fn incomparable_inputs_never_resolve_findings() {
        let previous = report(vec![finding(
            "quality.line-length",
            "warning",
            "src/lib.rs",
            10,
        )]);
        let mut cases = Vec::new();
        cases.push((previous.clone(), report(Vec::new()), false));

        let mut changed = previous.clone();
        changed.schema_version = "future".to_owned();
        cases.push((previous.clone(), changed, true));

        let mut changed = previous.clone();
        changed.mode = "audit".to_owned();
        cases.push((previous.clone(), changed, true));

        let mut changed = previous.clone();
        changed.tool_version = "9.9.9".to_owned();
        cases.push((previous.clone(), changed, true));

        let mut changed = previous.clone();
        changed.summary.complete = false;
        cases.push((previous.clone(), changed, true));

        let mut changed = previous.clone();
        changed.summary.skipped_entries = 1;
        cases.push((previous.clone(), changed, true));

        let mut changed = previous.clone();
        changed.limitations = vec!["different platform".to_owned()];
        cases.push((previous.clone(), changed, true));

        let mut changed = previous.clone();
        changed.summary.complete = false;
        cases.push((changed, previous.clone(), true));

        for (old, new, same_project) in cases {
            let diff = diff_scan_reports(&old, &new, same_project);
            assert!(!diff.comparable);
            assert!(!diff.incomparable_reasons.is_empty());
            assert!(diff.added.is_empty());
            assert!(diff.persistent.is_empty());
            assert!(diff.resolved.is_empty());
            assert!(diff.severity_changed.is_empty());
            assert_eq!(diff.counts, DiffCounts::default());
        }
    }

    #[test]
    fn duplicate_findings_are_multiset_matched_in_stable_order() {
        let previous = report(vec![
            finding("quality.line-length", "warning", "a.rs", 9),
            finding("quality.line-length", "warning", "a.rs", 2),
        ]);
        let current = report(vec![
            finding("quality.line-length", "warning", "a.rs", 12),
            finding("quality.line-length", "warning", "a.rs", 5),
            finding("quality.line-length", "warning", "a.rs", 20),
        ]);
        let diff = diff_scan_reports(&previous, &current, true);
        assert_eq!(diff.counts.persistent, 2);
        assert_eq!(diff.counts.added, 1);
        assert_eq!(diff.persistent[0].previous.line, 2);
        assert_eq!(diff.persistent[0].current.line, 5);
        assert_eq!(diff.persistent[1].previous.line, 9);
        assert_eq!(diff.persistent[1].current.line, 12);
        assert_eq!(diff.added[0].line, 20);
    }

    #[test]
    fn output_order_is_deterministic() {
        let previous = report(vec![
            finding("rule.z", "warning", "b.rs", 4),
            finding("rule.a", "warning", "a.rs", 3),
        ]);
        let current = report(vec![
            finding("rule.a", "error", "a.rs", 3),
            finding("rule.z", "warning", "b.rs", 8),
        ]);
        let first = diff_scan_reports(&previous, &current, true);
        let second = diff_scan_reports(&previous, &current, true);
        assert_eq!(first, second);
        assert_eq!(first.persistent.len(), 1);
        assert_eq!(first.severity_changed.len(), 1);
    }
}
