# ProjectSight

- **用途:** 项目入口与现实状态
- **范围:** 产品与阅读路径
- **状态:** Confirmed 设计；本次仅文档；T01–T12 未实现
- **相关文档:** [README.md](docs/README.md)、[AGENT_HANDOFF.md](docs/AGENT_HANDOFF.md)、[README.md](README.md)
- **同步更新:** [README.md](README.md)、[PROJECT_OVERVIEW.md](docs/PROJECT_OVERVIEW.md)、[ROADMAP.md](docs/ROADMAP.md)

ProjectSight 是规划中的 AI-powered Project Intelligence & Code Audit Platform。独立 CLI 与桌面工作台共享一个 Rust 分析核心。

## 产品与架构

已确认技术栈：Rust Shared Core、Clap CLI、Tauri 2 Desktop、React + TypeScript、本地 SQLite。P0 提供离线发现、文件与语言统计、基础质量和安全风险、完全重复、历史及 JSON 报告。P1 增加增量与 AST 分析、相似度、依赖与只读 Git、历史对比、可选 AI Provider、PDF/SARIF 和 macOS。

CLI 和 Desktop 共用配置、分析、存储和报告。项目访问受限；不执行项目代码、不安装其依赖，也不默认上传源码。

## 可用性

目前只有工程文档，没有应用、工程骨架、可执行文件、数据库、构建配置或性能基线。实现和验证后才补充安装与可运行示例；规格命令描述未来接口。

源码许可证、版权主体、安全报告渠道和发布身份待定，不继承其他产品的许可或关联。

## 从这里开始

阅读[文档导航](docs/README.md)、[实施代理交接](docs/AGENT_HANDOFF.md)、[路线图](docs/ROADMAP.md)与[文档检查](docs/DOCUMENTATION_REVIEW.md)。[English](README.md)记录相同产品事实。
