# ProjectSight 桌面工程骨架（T01）

- **Purpose:** Run the offline desktop scaffold
- **Scope:** T01 development build
- **Status:** Development smoke; not acceptance evidence
- **Related:** [Contract](../../docs/tasks/T01-engineering-bootstrap.md)
- **Update with:** [Contract](../../docs/tasks/T01-engineering-bootstrap.md)

这是本地 WebView 启动骨架，不是产品版本。唯一窗口加载随二进制嵌入的 React 页面，没有目录选择、扫描、数据持久化或网络功能。Rust 依赖 `../../../crates/core`，但当前不调用 Core 业务接口。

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

## 拒绝默认值

应用仅允许嵌入页导航，拒绝弹窗；不启用 Tauri 全局 API、插件、文件协议或任何自定义 IPC handler。唯一显式本地 capability 没有权限项；生产 CSP 只允许本地脚本，不允许页面连接。没有 `devUrl`，也没有安装/更新流程。此处不是 T06 IPC/CSP 运行时验收，不证明系统 WebView 进程自身没有后台流量。

## 直接依赖来源与 SPDX

下表为直接依赖声明，不是传递依赖审计、SBOM 或发行许可结论。npm 源与完整性见 `package-lock.json`；Rust 解析结果以仓库根 `Cargo.lock` 为准。

| 依赖 | 固定版本 | SPDX | 来源与许可文件 |
| --- | --- | --- | --- |
| `projectsight-core` | 工作区 | 第一方，暂无 SPDX 声明 | 同一仓库 `crates/core`；不推定开源许可 |
| `tauri` | 2.13.1 | `Apache-2.0 OR MIT` | [crates.io](https://crates.io/crates/tauri/2.13.1)，包内 `LICENSE-APACHE-2.0`、`LICENSE-MIT` |
| `tauri-build` | 2.8.1 | `Apache-2.0 OR MIT` | [crates.io](https://crates.io/crates/tauri-build/2.8.1)，包内 `LICENSE-APACHE-2.0`、`LICENSE-MIT` |
| `react` | 19.3.1 | `MIT` | [npm](https://www.npmjs.com/package/react/v/19.3.1)，包内 `LICENSE` |
| `react-dom` | 19.3.1 | `MIT` | [npm](https://www.npmjs.com/package/react-dom/v/19.3.1)，包内 `LICENSE` |
| `@types/react` | 19.3.4 | `MIT` | [npm](https://www.npmjs.com/package/@types/react/v/19.3.4)，包内 `LICENSE` |
| `@types/react-dom` | 19.3.0 | `MIT` | [npm](https://www.npmjs.com/package/@types/react-dom/v/19.3.0)，包内 `LICENSE` |
| `eslint` | 10.17.0 | `MIT` | [npm](https://www.npmjs.com/package/eslint/v/10.17.0)，包内 `LICENSE` |
| `typescript` | 6.0.3 | `Apache-2.0` | [npm](https://www.npmjs.com/package/typescript/v/6.0.3)，包内 `LICENSE.txt` |
| `typescript-eslint` | 8.76.0 | `MIT` | [npm](https://www.npmjs.com/package/typescript-eslint/v/8.76.0)，包内 `LICENSE` |
| `vite` | 8.4.4 | `MIT` | [npm](https://www.npmjs.com/package/vite/v/8.4.4)，包内 `LICENSE.md` |
