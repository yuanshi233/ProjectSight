# 系统架构

- **用途:** 定义层级和依赖方向
- **范围:** P0/P1 系统结构
- **状态:** Confirmed 设计
- **相关文档:** [模块](MODULE_DESIGN.md)、[ADR](ARCHITECTURE_DECISIONS.md)
- **同步更新:** [数据流](DATA_FLOW.md)、[API](API_CONTRACTS.md)

```mermaid
flowchart TD
  Cli[Clap CLI] --> App[Rust Application API]
  Web[React and TypeScript] --> Ipc[Tauri IPC adapter]
  Ipc --> App
  App --> Domain[Domain and analysis]
  App --> Scan[Scanner]
  Scan --> Files[Restricted filesystem]
  App --> Store[Storage and Repository]
  Store --> Db[(Local SQLite)]
  App --> Report[Report engine]
  App --> Ai[P1 authorized AI adapter]
```

Workspace 仅三个 crate：`projectsight-core`、`projectsight-cli`、`projectsight-desktop`；React 在 `apps/desktop`，Tauri crate 位于其 `src-tauri`。Cargo 默认成员为 Core/CLI，CLI 不依赖 Node、WebView 或 Tauri。Core 是配置、域模型、分析、存储和导出的唯一实现；Adapter 只负责生命周期、交互、参数和表现。一个进程实例显式构造 Core 服务，不引入全局可变单例或后台服务。

T01 源码入口：[Core](../crates/core/src/lib.rs)、[CLI](../crates/cli/src/main.rs)、[Desktop](../apps/desktop/README.md)。当前仅构建和探针，不代表下图的业务职责已实现。

依赖方向：CLI/Desktop → Application → Domain/分析；Application 调用受限文件、Repository 和 Provider 边界。Domain 不依赖 UI、SQLite 或网络。Infrastructure 不跨过应用层暴露 SQL、原始文件句柄或通用 HTTP。每进程任务注册表负责取消；跨进程只共享磁盘与协调锁，不共享注册表。

Rust 路线延续 Clap、Serde、Tokio、`ignore` 内存匹配、SQLx SQLite、`tracing`、SHA-256；Web 为 Tauri 2、React、TypeScript、Vite、Tailwind、CodeMirror 6 与 Recharts。依赖版本、目标平台可行性和许可由 T01 核验。P1 异步外部能力不进入 P0 离线主路径；P2 插件或远程服务另立边界。数据流见 [流程](DATA_FLOW.md)，运行与故障细节以 [API](API_CONTRACTS.md) 和 [存储](DATABASE_MIGRATIONS.md) 为准。
