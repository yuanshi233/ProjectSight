# ProjectSight

- **Purpose:** Project entry point and status
- **Scope:** Product and reading paths
- **Status:** 0.1.0 Preview CLI in development; T01 bootstrap not signed off
- **Related:** [README.md](docs/README.md)、[AGENT_HANDOFF.md](docs/AGENT_HANDOFF.md)、[README.zh-CN.md](README.zh-CN.md)
- **Update with:** [README.zh-CN.md](README.zh-CN.md)、[PROJECT_OVERVIEW.md](docs/PROJECT_OVERVIEW.md)、[ROADMAP.md](docs/ROADMAP.md)

ProjectSight is a planned AI-powered Project Intelligence & Code Audit Platform. Its independent CLI and desktop workspace share one Rust analysis core.

## Product and architecture

Confirmed stack: Rust Shared Core, Clap CLI, Tauri 2 Desktop, React + TypeScript and local SQLite. P0 delivers offline discovery, file and language statistics, basic quality and security findings, exact duplicates, history and JSON reports. P1 adds incremental and AST analysis, similarity, dependency and read-only Git intelligence, history comparisons, optional AI providers, PDF/SARIF and macOS.

CLI and Desktop share configuration, analysis, persistence and reporting. Project access is restricted. ProjectSight does not execute target project code, install its dependencies or upload its sources by default.

## Availability

The preview CLI can scan a local directory and produce a real JSON report. The offline [desktop development build](apps/desktop/README.md) remains a skeleton, not a completed desktop workflow. There is no formal release or performance baseline.

## Preview quick start

Requires Windows x64, NTFS and Rust 1.95.0:

```powershell
cargo run --locked -p projectsight-cli -- scan "D:\Projects\Example"
cargo run --locked -p projectsight-cli -- scan "D:\Projects\Example" --json
cargo run --locked -p projectsight-cli -- scan "D:\Projects\Example" --output "D:\Reports\example.json"
```

The scanner reads through restricted directory handles, rejects reparse points and multiple hard links, excludes sensitive entries and generated directories, and applies `.gitignore` rules without executing the target project. Output files are never overwritten. `--max-files`, `--max-bytes`, `--max-file-bytes`, `--max-text-bytes`, `--max-depth`, `--max-findings` and `--max-line-length` bound the preview workload.

Exit codes for this preview: `0` complete; `1` incomplete with a report; `2` invalid input/options; `3` runtime or output failure. This is not the unresolved AC-P03 general CLI combination contract. Other platforms fail closed until their restricted-handle backends exist. See [MVP release notes](MVP_RELEASE_NOTES.md) for limits and evidence.

The source license, copyright owner, security reporting channel and release identities remain pending. No license or affiliation is inherited from another product.

## Start here

Read the [documentation index](docs/README.md), [implementation handoff](docs/AGENT_HANDOFF.md), [roadmap](docs/ROADMAP.md) and [documentation review](docs/DOCUMENTATION_REVIEW.md). [简体中文](README.zh-CN.md) records the same product facts.

[Intentional negative CI probe](docs/__governance_probe_missing__.md)
