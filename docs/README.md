# ProjectSight 文档导航

- **用途:** 列出权威来源及按角色阅读路径
- **范围:** 全套项目文档
- **状态:** Confirmed 索引；不表示代码存在
- **相关文档:** [交接](AGENT_HANDOFF.md)、[检查报告](DOCUMENTATION_REVIEW.md)
- **同步更新:** [路线](ROADMAP.md)、[追溯](TRACEABILITY_MATRIX.md)

**新实施代理先读 [AGENT_HANDOFF](AGENT_HANDOFF.md)**。用户/产品读总览与路线；架构/实现读系统、行为契约与当前任务；测试/安全读威胁、测试、追溯；发布者读门禁、恢复与发行。仓库外历史无需访问；有关键缺口时按交接停机。

| 权威文档 | 用途 |
|---|---|
| [README](../README.md) / [中文](../README.zh-CN.md) | 入口及现实可用性 |
| [AGENTS](../AGENTS.md) / [SECURITY](../SECURITY.md) | 代理约束 / 安全报告政策 |
| [PROJECT_OVERVIEW](PROJECT_OVERVIEW.md) / [ROADMAP](ROADMAP.md) | PRD、范围 / 任务依赖和责任 |
| [ARCHITECTURE](ARCHITECTURE.md) / [ARCHITECTURE_DECISIONS](ARCHITECTURE_DECISIONS.md) | 系统分层 / 决策及替代 |
| [MODULE_DESIGN](MODULE_DESIGN.md) / [DATA_FLOW](DATA_FLOW.md) | 模块所有权 / 交互时序 |
| [API_CONTRACTS](API_CONTRACTS.md) / [ERROR_HANDLING](ERROR_HANDLING.md) | 接口、配置、状态 / 错误与完整性 |
| [DATA_MODEL](DATA_MODEL.md) / [DATABASE_MIGRATIONS](DATABASE_MIGRATIONS.md) | SQLite 实体、留存/空间 / 并发、迁移与恢复 |
| [SECURITY_MODEL](SECURITY_MODEL.md) / [THREAT_MODEL](THREAT_MODEL.md) / [AI_SECURITY](AI_SECURITY.md) | 受限访问/防护 / 风险证据 / Provider 外发 |
| [SCANNING_ENGINE](SCANNING_ENGINE.md) / [GITIGNORE_SPEC](GITIGNORE_SPEC.md) | 范围、编码、行数、覆盖 / ignore 来源、编译、匹配和失败 |
| [ANALYSIS_ENGINE](ANALYSIS_ENGINE.md) / [PERFORMANCE_BUDGETS](PERFORMANCE_BUDGETS.md) | 规则、证据和重复 / 初始数值及测量 |
| [CLI_SPEC](CLI_SPEC.md) / [DESKTOP_SPEC](DESKTOP_SPEC.md) / [UI_UX_SPEC](UI_UX_SPEC.md) | CLI / Tauri 调用 / 用户交互与无障碍 |
| [TEST_STRATEGY](TEST_STRATEGY.md) / [QUALITY_GATES](QUALITY_GATES.md) | 测试与平台 / 自动化和发行阻断 |
| [ENGINEERING_STANDARDS](ENGINEERING_STANDARDS.md) / [CODE_REVIEW](CODE_REVIEW.md) | 工程约束与状态 / 审查 |
| [DEPENDENCY_POLICY](DEPENDENCY_POLICY.md) / [DEFINITION_OF_DONE](DEFINITION_OF_DONE.md) | 供应链 / 任务签收与报告 |
| [RELEASE_PROCESS](RELEASE_PROCESS.md) / [CONTRIBUTING](CONTRIBUTING.md) / [CHANGELOG](CHANGELOG.md) | 发布恢复 / 开发流程 / 实际记录 |
| [AGENT_HANDOFF](AGENT_HANDOFF.md) / [IMPLEMENTATION_GUIDE](IMPLEMENTATION_GUIDE.md) | 开始前必读 / 逐任务实施及前置 |
| [TRACEABILITY_MATRIX](TRACEABILITY_MATRIX.md) / [DOCUMENTATION_REVIEW](DOCUMENTATION_REVIEW.md) | 需求、责任与证据 / 冲突、待定及质量记录 |
| [GITHUB_GOVERNANCE](GITHUB_GOVERNANCE.md) / [LICENSING_DECISION](LICENSING_DECISION.md) | 私有仓库治理与保护复验 / 许可证决策材料，不是授权 |
| [T01–T12 任务卡索引](ROADMAP.md) | 每任务具体步骤、测试、通过与失败条件 |
| [验收状态快照](evidence/ACCEPTANCE_STATUS.md) / [开发预览验证](evidence/PREVIEW_VERIFICATION.md) | 正式 BLOCKED/PENDING 状态与本地开发验证边界 |

术语：**Job** 是可取消的进程内执行，**Run** 是数据库中的分析记录；**Finding** 是版本化规则证据，不是已证实漏洞；**覆盖缺口** 是计划范围内未可靠检查的部分；**未发布** 表示外部无法读分析明细；**候选文件** 指通过范围/过滤、准备受限读的常规文件；**摘要确认** 绑定当次清理集合或 AI 发送范围，不是永久授权。
