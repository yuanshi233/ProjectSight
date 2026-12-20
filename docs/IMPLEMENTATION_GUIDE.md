# 实施指南

- **用途:** 串联任务卡和通用执行步骤
- **范围:** T01–T12 的输入、结果和依赖交接
- **状态:** Confirmed 计划；不授权自动实施
- **相关文档:** [交接](AGENT_HANDOFF.md)、[路线](ROADMAP.md)
- **同步更新:** [门禁](QUALITY_GATES.md)、[追溯](TRACEABILITY_MATRIX.md)

## 每张任务卡的执行顺序

1. 查状态、授权、已有实现与依赖证据；阅读卡片的输入和非目标，列当前可验证目标。若前置证据缺，标 BLOCKED 与解除条件。
2. 锁定接口/数据/错误边界；未确定设计按卡片和 [待定清单](DOCUMENTATION_REVIEW.md) 分类。只在当期授权内决定局部可逆实现，公共、安全和持久化冲突先报告。
3. 优先写可失败回归，按卡片实施步骤走最小完整路径。记录实际改动和测试入口，不追加无关框架。
4. 先跑相关检查，再运行受影响门禁；真实平台缺失不代签。核对最终 diff，完成独立审查并同步卡片列的文档。
5. 证据满足 [DoD](DEFINITION_OF_DONE.md) 才交接给依赖任务；存在必需 FAIL/BLOCKED/NOT TESTED 保持未完成。

## 跨任务验收接力

| 受验收任务 | 接收物 → 交出物 |
|---|---|
| [T01](tasks/T01-engineering-bootstrap.md) | 当前文档和授权 → 可构建骨架、可信依赖门禁、真实原生前提 |
| [T02](tasks/T02-core-and-persistence.md) | 骨架/原生前提 → Core 契约、任务/锁/事务与恢复 |
| [T03](tasks/T03-scanning-and-exact-duplicates.md) | Core/存储 → 受限文件事实、覆盖、编码与完全重复 |
| [T04](tasks/T04-rules-and-json-report.md) | 文件事实 → 最小规则、证据和 JSON 版本 |
| [T05](tasks/T05-cli-workflow.md) | 发布结果/报告 → CLI 和脚本契约证明 |
| [T06](tasks/T06-desktop-workflow.md) | T02 可搭壳、T04 可接结果、T05 可跨端验收 → 真桌面及 Core 等价 |
| [T07](tasks/T07-p0-validation-and-preview.md) | 两端通过 → 真实平台 P0 预览和基线 |
| [T08](tasks/T08-incremental-ast-and-similarity.md) | P0 基线 → 增量/AST/相似度可量化事实 |
| [T09](tasks/T09-dependencies-and-git.md) | 高级分析 → 依赖、版本数据与只读 Git |
| [T10](tasks/T10-history-diff-and-reports.md) | 历史/Git → 对比与专业导出 |
| [T11](tasks/T11-ai-workspace.md) | 可用的本地产品 → 可选 Provider 和批准式外发 |
| [T12](tasks/T12-macos-and-release-candidate.md) | P1 通过 → 三平台原生候选、正式可信发行证据 |

顺序/依赖只由 [ROADMAP](ROADMAP.md) 定义。每卡 20 节给出步骤、契约、验收证据、失败条件和同步项。本表只是交接导航，不是平行任务定义。
