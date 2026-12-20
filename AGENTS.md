# ProjectSight 代理操作规范

- **用途:** 定义代理工作约束
- **范围:** 文档及 T01–T12
- **状态:** Confirmed；T01 工程实施中，未签收
- **相关文档:** [AGENT_HANDOFF.md](docs/AGENT_HANDOFF.md)、[QUALITY_GATES.md](docs/QUALITY_GATES.md)
- **同步更新:** [AGENT_HANDOFF.md](docs/AGENT_HANDOFF.md)、[CONTRIBUTING.md](docs/CONTRIBUTING.md)

先读 [AGENT_HANDOFF](docs/AGENT_HANDOFF.md)，再读当前任务的权威规范和任务卡。始终使用中文与项目所有者交流，先检查实际目录、Git、他人改动和前置，不把文档当作实现证据。文档建设授权不等于 T01 授权。

既定架构为 Rust Shared Core + CLI + Tauri 2 + React/TypeScript + SQLite。两端不得重复业务逻辑。P0 离线；AI 外发需明示范围和批准。禁止执行被扫描项目、安装其依赖、绕过文件边界、未经授权提交/推送/公开或使用发布凭据。重要设计改动先确认并更新 ADR；公共契约、安全或数据若有关键缺失或冲突，停受影响部分并报告，不以默认假设获得权限。

按相关测试、回归、静态检查、安全及架构审查、最终 diff、文档同步验证。不得删除失败测试或代签独立人工审查。必需门禁未通过不得进入依赖任务。按 [DoD](docs/DEFINITION_OF_DONE.md) 区分 PASS、FAIL、BLOCKED、NOT TESTED。
