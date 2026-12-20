# T01–T12 路线图

- **用途:** 任务顺序与依赖的权威定义
- **范围:** 全部实施阶段
- **状态:** Confirmed 依赖；T01 工程实施中，T02–T12 未开始
- **相关文档:** [IMPLEMENTATION_GUIDE.md](IMPLEMENTATION_GUIDE.md)、[AGENT_HANDOFF.md](AGENT_HANDOFF.md)
- **同步更新:** [TRACEABILITY_MATRIX.md](TRACEABILITY_MATRIX.md)、[QUALITY_GATES.md](QUALITY_GATES.md)

| 任务 | 阶段和目标 | 必需前置 |
|---|---|---|
| [T01](tasks/T01-engineering-bootstrap.md) | P0 工程、治理和平台可行性 | 实施授权与现状核验 |
| [T02](tasks/T02-core-and-persistence.md) | Core、任务、配置、SQLite、维护 | T01 |
| [T03](tasks/T03-scanning-and-exact-duplicates.md) | 安全扫描、编码、忽略与完全重复 | T02 |
| [T04](tasks/T04-rules-and-json-report.md) | 规则、证据、JSON | T03 |
| [T05](tasks/T05-cli-workflow.md) | CLI 离线闭环 | T04 |
| [T06](tasks/T06-desktop-workflow.md) | Desktop 离线闭环 | T02 后搭壳；T04 后接真实数据；T05 后跨端验收 |
| [T07](tasks/T07-p0-validation-and-preview.md) | 性能、真实平台门禁、预览包 | T05 和 T06 |
| [T08](tasks/T08-incremental-ast-and-similarity.md) | P1 增量、AST、近似重复 | T07 |
| [T09](tasks/T09-dependencies-and-git.md) | 依赖、告警和只读 Git | T08 |
| [T10](tasks/T10-history-diff-and-reports.md) | 历史对比、PDF/SARIF | T09 |
| [T11](tasks/T11-ai-workspace.md) | AI Provider 和工作区 | T10 |
| [T12](tasks/T12-macos-and-release-candidate.md) | macOS、doctor、1.0 候选 | T11 |

T06 的分阶段重叠是既有约定，不代表可提前验收；不要增删任务或把 P2 工作塞入关键路径。
