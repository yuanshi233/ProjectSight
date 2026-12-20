# ProjectSight

- **Purpose:** Project entry point and status
- **Scope:** Product and reading paths
- **Status:** Confirmed design; T01 bootstrap in development, not signed off
- **Related:** [README.md](docs/README.md)、[AGENT_HANDOFF.md](docs/AGENT_HANDOFF.md)、[README.zh-CN.md](README.zh-CN.md)
- **Update with:** [README.zh-CN.md](README.zh-CN.md)、[PROJECT_OVERVIEW.md](docs/PROJECT_OVERVIEW.md)、[ROADMAP.md](docs/ROADMAP.md)

ProjectSight is a planned AI-powered Project Intelligence & Code Audit Platform. Its independent CLI and desktop workspace share one Rust analysis core.

## Product and architecture

Confirmed stack: Rust Shared Core, Clap CLI, Tauri 2 Desktop, React + TypeScript and local SQLite. P0 delivers offline discovery, file and language statistics, basic quality and security findings, exact duplicates, history and JSON reports. P1 adds incremental and AST analysis, similarity, dependency and read-only Git intelligence, history comparisons, optional AI providers, PDF/SARIF and macOS.

CLI and Desktop share configuration, analysis, persistence and reporting. Project access is restricted. ProjectSight does not execute target project code, install its dependencies or upload its sources by default.

## Availability

The T01 scaffold provides a headless CLI (`cargo run --locked -p projectsight-cli -- --version`, Rust 1.95.0) and an offline [desktop development build](apps/desktop/README.md). The version command queries the bundled SQLite runtime through SQLx using an in-memory connection; it creates no database file. Neither entry point scans projects or produces reports. There is no installable release or performance baseline.

The source license, copyright owner, security reporting channel and release identities remain pending. No license or affiliation is inherited from another product.

## Start here

Read the [documentation index](docs/README.md), [implementation handoff](docs/AGENT_HANDOFF.md), [roadmap](docs/ROADMAP.md) and [documentation review](docs/DOCUMENTATION_REVIEW.md). [简体中文](README.zh-CN.md) records the same product facts.
