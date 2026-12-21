# 变更记录

- **用途:** 只记录实际文档和发行变化
- **范围:** 仓库历史
- **状态:** Confirmed 文档写作记录；产品尚无发行
- **相关文档:** [发行](RELEASE_PROCESS.md)、[检查](DOCUMENTATION_REVIEW.md)
- **同步更新:** [README](../README.zh-CN.md)、[路线](ROADMAP.md)

## Unreleased

### 0.1.0 Preview（开发中）

- 新增 Windows NTFS 受限句柄本地扫描、基础统计、文本行分析、过长行 Finding 与 JSON 报告；其他平台明确拒绝。
- 新增显式 SQLite 报告保存实验、资源限制和 CLI 黑盒/安全边界回归；不是 T01–T05 正式验收，未公开发行。
- 修正预览扫描深度边界，为报告错误、跳过明细和 Finding 路径设预算。报告采用相对路径，并省略无效忽略规则的原文。
- 修复 SQLite 预览并发写入和未识别库保护。报告发布成功后保留成功状态，Windows CI 执行预览扫描测试。

### 文档

- 建立 ProjectSight 产品、共享架构、扫描/ignore/编码、安全、数据可靠性、接口、质量和发行规范。
- 建立 T01–T12 独立任务卡、需求追溯和实施代理交接。

### 工程治理

- 增加[可执行文档检查](CONTRIBUTING.md#前置治理文档检查)及负向回归，并记录[私有仓库保护限制](GITHUB_GOVERNANCE.md)和[许可证决策材料](LICENSING_DECISION.md)。

### 工程

- 新增 T01 共享 Core、无 GUI CLI、离线桌面骨架、锁定依赖和产品冒烟工作流；原生夹具及规则编译探针仅用于可行性验证。未签收 T01，未实现扫描、数据库持久化和报告，未公开发行。
