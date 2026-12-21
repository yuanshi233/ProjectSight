# ProjectSight Third-Party Notices

- **Purpose:** Identify third-party components in the preview and direct readers to reproduced notices
- **Scope:** ProjectSight 0.1.0 preview binaries, Rust dependency graph, bundled JavaScript runtime
- **Status:** Preview transparency record; not a formal SBOM or legal clearance
- **Related:** [Dependency policy](docs/DEPENDENCY_POLICY.md)、[Licensing decisions](docs/LICENSING_DECISION.md)、[MVP release notes](MVP_RELEASE_NOTES.md)
- **Update with:** [Dependency policy](docs/DEPENDENCY_POLICY.md)、[Licensing decisions](docs/LICENSING_DECISION.md)、[MVP release notes](MVP_RELEASE_NOTES.md)

ProjectSight first-party source code and binaries do not currently carry a selected source license. Public visibility of the repository does not grant reuse rights.

Third-party components remain under their respective licenses. The `v0.1.0-preview` release attaches `THIRD_PARTY_NOTICES.txt`, generated from the locked Cargo dependency graph and the bundled React runtime packages. It includes the resolved package inventory and reproduces license and notice files available in the packaged registry sources. Packages without a local license file remain listed in the inventory. This preview notice is not a formal SBOM, a completed transitive-license audit, or legal approval for a stable release.

## Direct runtime dependencies

| Component | Pinned version | Declared license |
|---|---:|---|
| `clap` | 4.6.10 | `MIT OR Apache-2.0` |
| `ignore` | 0.4.33 | `Unlicense OR MIT` |
| `libc` (Linux) | 0.2.192 | `MIT OR Apache-2.0` |
| `rfd` | 0.18.0 | `MIT` |
| `serde` | 1.0.230 | `MIT OR Apache-2.0` |
| `serde_json` | 1.0.157 | `MIT OR Apache-2.0` |
| `sha2` | 0.10.9 | `MIT OR Apache-2.0` |
| `sqlx` (bundled SQLite) | 0.9.1 | `MIT OR Apache-2.0` |
| `tauri` | 2.13.1 | `Apache-2.0 OR MIT` |
| `tauri-build` | 2.8.1 | `Apache-2.0 OR MIT` |
| `tokio` | 1.54.2 | `MIT` |
| `@tauri-apps/api` | 2.13.0 | `Apache-2.0 OR MIT` |
| `react` | 19.3.1 | `MIT` |
| `react-dom` | 19.3.1 | `MIT` |
| `scheduler` | 0.28.0 (bundled with React) | `MIT` |

Exact transitive versions and integrity values are defined by `Cargo.lock` and `apps/desktop/package-lock.json`. Development-only npm packages are not bundled into the desktop runtime.
