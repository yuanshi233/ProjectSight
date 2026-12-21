# ProjectSight

- **Purpose:** Project entry point and status
- **Scope:** Product and reading paths
- **Status:** Public 0.1.0 preview (unsigned); T01–T12 formal acceptance not signed off
- **Related:** [README.md](docs/README.md)、[AGENT_HANDOFF.md](docs/AGENT_HANDOFF.md)、[README.zh-CN.md](README.zh-CN.md)
- **Update with:** [README.zh-CN.md](README.zh-CN.md)、[PROJECT_OVERVIEW.md](docs/PROJECT_OVERVIEW.md)、[ROADMAP.md](docs/ROADMAP.md)

ProjectSight is a planned AI-powered Project Intelligence & Code Audit Platform. Its independent CLI and desktop workspace share one Rust analysis core.

## Product and architecture

Confirmed stack: Rust Shared Core, Clap CLI, Tauri 2 Desktop, React + TypeScript and local SQLite. P0 delivers offline discovery, file and language statistics, basic quality and security findings, exact duplicates, history and JSON reports. P1 adds incremental and AST analysis, similarity, dependency and read-only Git intelligence, history comparisons, optional AI providers, PDF/SARIF and macOS.

CLI and Desktop share configuration, analysis, persistence and reporting. Project access is restricted. ProjectSight does not execute target project code, install its dependencies or upload its sources by default.

## Availability

The preview CLI and [offline desktop build](apps/desktop/README.md) share one restricted scanner. Windows uses local NTFS handles; Linux uses `openat2` on local ext4 and fails closed elsewhere. The CLI supports bounded scans and verified exact-duplicate analysis. The Windows desktop build supports native folder selection, live counters, cancellation, report details, duplicate groups, SQLite history, same-project report comparison and JSON export. An unsigned public preview is distributed through the [`v0.1.0-preview` GitHub Release](https://github.com/yuanshi233/ProjectSight/releases/tag/v0.1.0-preview). Formal native-platform, performance and release acceptance remain pending.

## Preview quick start

Requires Rust 1.95.0, plus Windows x64/NTFS or Linux x64/ext4:

```powershell
cargo run --locked -p projectsight-cli -- scan "D:\Projects\Example"
cargo run --locked -p projectsight-cli -- scan "D:\Projects\Example" --json
cargo run --locked -p projectsight-cli -- scan "D:\Projects\Example" --output "D:\Reports\example.json"
cargo run --locked -p projectsight-cli -- analyze "D:\Projects\Example" --format json
```

The scanner reads through restricted directory handles, rejects symlinks/reparse points and multiple hard links, excludes sensitive entries and generated directories, and applies `.gitignore` rules without executing the target project. Exact-duplicate analysis hashes raw text bytes, verifies candidates against a fixed representative with bounded rereads, and never deletes files. Output files are never overwritten. `--max-files`, `--max-bytes`, `--max-file-bytes`, `--max-text-bytes`, `--max-depth`, `--max-findings` and `--max-line-length` bound the preview workload.

Exit codes for this preview: `0` complete; `1` incomplete with a report; `2` invalid input/options; `3` runtime, analysis, budget or output failure. This is not the unresolved AC-P03 general CLI combination contract. Other platforms fail closed until their restricted-handle backends exist. The `v0.1.0-preview` release publishes an unsigned Windows NSIS installer, portable desktop executable, CLI executable and CLI ZIP. They are preview artifacts, not signed stable releases or formal candidates. See [MVP release notes](MVP_RELEASE_NOTES.md) for limits and evidence.

The repository and unsigned preview are public under the project owner's explicit preview authorization. No first-party source license has been selected and public visibility does not grant reuse rights. The copyright owner, formal license and signing identities remain pending. GitHub Private Vulnerability Reporting is enabled for sensitive security reports; no response-time SLA is promised.

Third-party components remain under their respective licenses. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and the `THIRD_PARTY_NOTICES.txt` release attachment for the preview dependency inventory and reproduced notices.

## Start here

Read the [documentation index](docs/README.md), [implementation handoff](docs/AGENT_HANDOFF.md), [roadmap](docs/ROADMAP.md) and [documentation review](docs/DOCUMENTATION_REVIEW.md). [简体中文](README.zh-CN.md) records the same product facts.
