# ProjectSight 0.1.0 开发预览验证记录

- **用途:** 记录 P1/P2 开发预览的真实构建、测试与安装验证结果
- **范围:** Windows 10 x64/NTFS、WSL2 Ubuntu 26.04.1/ext4、CLI、桌面工作流与未签名 NSIS 公开预览
- **状态:** 2026-12-22 开发验证；公开预览经所有者授权；不是 T01–T12 正式验收
- **相关文档:** [验收状态](ACCEPTANCE_STATUS.md)、[MVP 说明](../../MVP_RELEASE_NOTES.md)、[桌面说明](../../apps/desktop/README.md)
- **同步更新:** [验收状态](ACCEPTANCE_STATUS.md)、[变更记录](../CHANGELOG.md)、[发布流程](../RELEASE_PROCESS.md)

## 版本与环境

- 实现与安装包构建提交：`d9d2afc7deb57f50cd4811b2be633538500e49ed`
- 合并提交与 Release 目标：`56de6f7eaf93f5e19b4b906a700622f0e55a232e`；公开预发布：[v0.1.0-preview](https://github.com/yuanshi233/ProjectSight/releases/tag/v0.1.0-preview)
- Windows：Microsoft Windows 10 专业版 10.0.19045 x64，NTFS
- 工具链：Rust/Cargo 1.95.0、Node.js 26.13.0、npm 11.20.0
- Linux 开发环境：Ubuntu 26.04.1 LTS WSL2，内核 6.18.58.1-microsoft-standard-WSL2；不是 Ubuntu 24.04 原生环境
- SQLite：CLI 报告 linked SQLite 3.54.1；桌面预览数据库完整性检查为 `ok`

## 结果摘要

| 验证 | 命令或操作 | 结果 | 日志位置 |
|---|---|---|---|
| Windows Rust 门禁 | `cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；`cargo test --workspace --locked`；`cargo build --release --workspace --locked` | `PASS`；测试 86 通过、0 失败、1 忽略 | `target/desktop-preview-verification/final-windows-gates-summary.txt` 与对应 stdout/stderr 日志 |
| WSL Core/CLI 门禁 | `cargo fmt`；`cargo clippy -p projectsight-core -p projectsight-cli --all-targets --locked -- -D warnings`；`cargo test -p projectsight-core -p projectsight-cli --locked` | `PASS`；测试 68 通过、0 失败、3 忽略 | `target/desktop-preview-verification/final-wsl-rust-gates.log` |
| Web 门禁 | `npm run lint`；`npm run typecheck`；`npm test`；`npm run build` | `PASS`；React 测试 7 通过、0 失败 | `target/desktop-preview-verification/final-web-gates-summary.txt` |
| GitHub Actions | PR #8 的 `Product bootstrap smoke`（run `50884069278`）与 `Docs`（run `50884069272`） | `PASS`；7 项检查通过，包括 Ubuntu 24.04 deb 与 Windows 2025 NSIS 实际打包 | `https://github.com/yuanshi233/ProjectSight/actions/runs/50884069278` |
| WSL 独立 ext4 loop 挂载 | 挂载 128 MiB `mkfs.ext4` 镜像后执行 release CLI `scan`/`analyze`，并放入根外符号链接 | `PASS`；3 文件、1 重复组、15 逻辑重复字节；符号链接被 `reparse_point` 拒绝，报告无绝对路径 | `target/desktop-preview-verification/final-ext4-mount-smoke.txt` |
| NSIS 构建 | `npm run build`；`npm run tauri -- build --bundles nsis` | `PASS`；生成未签名 `ProjectSight_0.1.0_x64-setup.exe` | `target/desktop-preview-verification/final-nsis-build-summary.txt` |
| 已安装 GUI 工作流 | 静默安装后启动最终安装包中的程序，执行历史读取、扫描、重复分析、导出和报告对比 | `PASS`；v1 历史读取不写库，首次扫描迁移到 schema v2；导出含真实重复组；不可比时未报告已解决 | `target/desktop-preview-verification/final-gui-run/gui-flow-result.json` 与 UIA 文本日志 |
| 历史写入失败路径 | 将应用数据历史目标替换为同卷硬链接哨兵，启动最终安装包并执行扫描与 JSON 导出 | `PASS`；界面显示历史验证警告，当前报告仍完成并可导出；硬链接哨兵字节不变，无暂存文件残留 | `target/desktop-preview-verification/final-gui-run/history-failure-result.json`；清理结果见 `history-failure-cleanup-result.json` |
| 安装、卸载与数据恢复 | 最终 0.1.0 安装/卸载/重装，数据保留；卸载退出码 0；测试前 v1 数据库恢复 | `PASS`；恢复后 SHA-256 与测试前一致 | `target/desktop-preview-verification/final-gui-run/packaging-validation.json` |
| NSIS 升级机制 | 用同一提交临时构建未跟踪的 0.1.1 安装器，覆盖安装到 0.1.0 后验证版本与数据 | `PASS`；显示版本 0.1.1，历史数据保留，GUI 正常启动并以退出码 0 关闭 | `target/desktop-preview-verification/final-gui-run/packaging-validation.json`；原临时包移至 `final-gui-run/ProjectSight_0.1.1_synthetic-setup.exe` |

独立子代理对当前 diff 做了两轮只读代码复审。第二轮未发现新的 Critical 或 High；提出的 Linux 导出错误措辞已修正，独立 ext4 挂载解析已用本地 loop 挂载补充验证。该复审是代理代码审查，不能替代非作者人工签收。

## 最终安装与打包产物

以下文件位于被忽略的本地构建目录 `target/desktop-preview-verification/final-artifacts/`，不属于 Git 提交：

| 文件 | 大小 | SHA-256 |
|---|---:|---|
| `ProjectSight_0.1.0_x64-setup.exe` | 3,362,544 B | `9e6f98968a403660fb2e120bb151187ad324dd4aa146d3a190b0070c9534a3aa` |
| `ProjectSight_0.1.0_windows-x64-portable.exe` | 13,136,384 B | `a42db71f2608aac31bc951b4e45700e0cd7c075925c5345af49c223cf1b08f63` |
| `projectsight-cli.exe` | 5,001,728 B | `8fa10fc446cea489c1234c664ea39aac46e3866fcff8df61d3aad1ba23c7e4e2` |
| `ProjectSight-cli-0.1.0-windows-x64-internal-preview.zip` | 2,234,419 B | `643abc325f56bc2469670a540778a6889c3faa70403a332a9a95f84a88d14b8e` |
| `example-analyze-report.json` | 1,907 B | `fc9855a2c113b0ac343127dec1effe6865200ce636e1f8b8dea6146e11c4d4f0` |
| `THIRD_PARTY_NOTICES.txt` | 773,384 B | `0ab866c3125bc88d9343f59b3f56c12fe87df805bcb9e5dbc03d1fe894bab0e0` |

同目录的 `SHA256SUMS.txt` 覆盖上述文件及随附文档，已逐项复核 10/10；ZIP 解包后的 CLI 哈希与独立可执行文件一致。安装包、便携可执行文件、CLI 与 ZIP 均为未签名公开预览，不构成正式候选、稳定版或第一方源码复用授权。

## 未完成与阻塞

- Ubuntu 24.04 x64/ext4 原生环境未执行；WSL Ubuntu 26.04.1 只提供开发证据。
- Windows 11 26H2/NTFS 原生安全、性能与安装证据未执行；当前是 Windows 10 19045 开发验证。
- Linux 桌面受限 SQLite 历史存储与报告对比尚未实现；当前 Linux 桌面只支持会话内扫描、重复分析和当前报告导出。
- 原始 ETW/strace 根外 I/O 观测、完整跨平台安全矩阵和同机性能基准未完成。
- 0.1.1 安装器是同一提交的临时打包夹具，只证明 NSIS 升级与数据保留机制，不证明跨版本功能升级。
- T01–T12 正式状态保持 `BLOCKED`，见[验收状态](ACCEPTANCE_STATUS.md)；GitHub Private Vulnerability Reporting 已启用，但正式许可证、签名身份与发布批准仍待所有者决定，见[许可与发行决定](../LICENSING_DECISION.md)。
