# ProjectSight 桌面开发预览

- **Purpose:** Run the offline desktop scan workflow
- **Scope:** Windows NTFS development preview
- **Status:** Development smoke; not acceptance evidence
- **Related:** [Contract](../../docs/tasks/T01-engineering-bootstrap.md)
- **Update with:** [Contract](../../docs/tasks/T01-engineering-bootstrap.md)

桌面开发预览在 Windows 本地 NTFS 上通过共享 Rust Core 执行只读扫描。Ubuntu 受限扫描后端仍不可用。正式任务的验收状态见 [质量门禁](../../docs/QUALITY_GATES.md)。

## 本地命令

固定 Node.js `26.13.0`、npm `11.20.0` 和 Rust `1.95.0`。先在 `apps/desktop` 执行（PowerShell 可用 `npm.cmd`）：

```sh
node --version
npm --version
npm ci --ignore-scripts --no-audit --no-fund
npm run lint
npm run typecheck
npm test
npm run build
```

组件单测用 Node 测试运行器和 React 的静态渲染，不需要浏览器。`.npmrc` 默认禁止依赖生命周期脚本；Windows/MSVC 与 Ubuntu x64 通过锁定的可选平台包获取 Rolldown 原生绑定，无需批准额外安装脚本。`npm audit --ignore-scripts` 是独立的在线公告检查，不是锁完整性或许可检查。

在**已集成 Core 且有根 `Cargo.lock` 的仓库根目录**执行：

```sh
cargo +1.95.0 build --locked -p projectsight-desktop
cargo +1.95.0 run --locked -p projectsight-desktop
```

Cargo 直接嵌入前一步的 `apps/desktop/dist`；修改 Web 后需重新构建，不能使用旧产物作为验证证据。不需要 Tauri CLI、开发服务器或安装包。Windows x64 需要 MSVC C++ Build Tools、Windows SDK 和 WebView2 Runtime；Ubuntu 24.04 x64 需要 C 工具链、`pkg-config`、`libwebkit2gtk-4.1-dev`（带 GTK 3、libsoup 3 开发依赖）和 `libxdo-dev`，启动需图形会话。参见 [Tauri 2 平台先决条件](https://v2.tauri.app/start/prerequisites/)。

## 使用桌面预览

1. 在原生目录对话框选择本地 NTFS 项目，开始扫描。计数来自扫描引擎，扫描期间可请求取消。
2. 扫描结束后查看报告。历史保存在应用本地数据目录中的 `scan-preview.sqlite3`，重启后可重新打开。若历史写入失败，可在当前会话查看和导出报告。
3. 通过原生保存对话框选择 JSON 目标。应用拒绝覆盖已有文件。

WebView 只允许嵌入页导航。唯一的本地 capability 仅为主窗口开放六个预览命令。CSP 仅开放应用资源和本地 IPC。目录与导出目标由 Rust 从原生对话框接收。项目扫描过程离线，不运行项目代码，也不安装项目依赖。

SQLite 预览存储使用当前账户管理的应用数据目录。扫描和保存前核对所选目录身份及目录重叠。桌面读写通过受限 NTFS 句柄逐级打开父目录，拒绝数据库及旁路文件的重解析点、多硬链接和非普通文件。数据库先复制到同目录内原子新建的唯一暂存文件，SQLite 只在暂存文件上运行，并在任何数据库读取、事务或写入前核对 SQLite 实际打开的内核文件身份。写入使用内存回滚日志、完整同步和完整性检查，关闭后经受限父目录句柄原子替换固定文件名，发布前再核对最终对象；读写由跨会话命名互斥量串行化，未清理的专用暂存文件在下次操作时清理。数据库快照上限为 1 GiB。仍不支持 WAL 模式数据库或崩溃遗留的非空事务辅助文件，遇到时保留原文件并报错，待恢复后重试；不承诺与外部程序直接打开预览数据库并发兼容。

SQLite 文件身份核对依赖锁定的 SQLx / bundled SQLite Windows VFS 固定布局；升级这些依赖时必须同步复验该假设并更新实现。

## 直接依赖来源与 SPDX

下表为直接依赖声明，不是传递依赖审计、SBOM 或发行许可结论。npm 源与完整性见 `package-lock.json`；Rust 解析结果以仓库根 `Cargo.lock` 为准。

| 依赖 | 固定版本 | SPDX | 来源与许可文件 |
| --- | --- | --- | --- |
| `projectsight-core` | 工作区 | 第一方，暂无 SPDX 声明 | 同一仓库 `crates/core`；不推定开源许可 |
| `tauri` | 2.13.1 | `Apache-2.0 OR MIT` | [crates.io](https://crates.io/crates/tauri/2.13.1)，包内 `LICENSE-APACHE-2.0`、`LICENSE-MIT` |
| `tauri-build` | 2.8.1 | `Apache-2.0 OR MIT` | [crates.io](https://crates.io/crates/tauri-build/2.8.1)，包内 `LICENSE-APACHE-2.0`、`LICENSE-MIT` |
| `rfd` | 0.18.0 | `MIT` | [crates.io](https://crates.io/crates/rfd/0.18.0)，包内 `LICENSE` |
| `serde` | 1.0.230 | `MIT OR Apache-2.0` | [crates.io](https://crates.io/crates/serde/1.0.230)，包内 `LICENSE-APACHE`、`LICENSE-MIT` |
| `@tauri-apps/api` | 2.13.0 | `Apache-2.0 OR MIT` | [npm](https://www.npmjs.com/package/@tauri-apps/api/v/2.13.0)，包内 `LICENSE-APACHE-2.0`、`LICENSE-MIT` |
| `react` | 19.3.1 | `MIT` | [npm](https://www.npmjs.com/package/react/v/19.3.1)，包内 `LICENSE` |
| `react-dom` | 19.3.1 | `MIT` | [npm](https://www.npmjs.com/package/react-dom/v/19.3.1)，包内 `LICENSE` |
| `@types/react` | 19.3.4 | `MIT` | [npm](https://www.npmjs.com/package/@types/react/v/19.3.4)，包内 `LICENSE` |
| `@types/react-dom` | 19.3.0 | `MIT` | [npm](https://www.npmjs.com/package/@types/react-dom/v/19.3.0)，包内 `LICENSE` |
| `eslint` | 10.17.0 | `MIT` | [npm](https://www.npmjs.com/package/eslint/v/10.17.0)，包内 `LICENSE` |
| `typescript` | 6.0.3 | `Apache-2.0` | [npm](https://www.npmjs.com/package/typescript/v/6.0.3)，包内 `LICENSE.txt` |
| `typescript-eslint` | 8.76.0 | `MIT` | [npm](https://www.npmjs.com/package/typescript-eslint/v/8.76.0)，包内 `LICENSE` |
| `vite` | 8.4.4 | `MIT` | [npm](https://www.npmjs.com/package/vite/v/8.4.4)，包内 `LICENSE.md` |
