# Implementation Agent 冷启动交接

- **用途:** 使新代理无需历史对话启动 T01
- **范围:** 全部实施任务，尤其 T01 入场
- **状态:** Confirmed 交接；T01 工程实施中，T02–T12 未开始
- **相关文档:** [路线](ROADMAP.md)、[实现指南](IMPLEMENTATION_GUIDE.md)
- **同步更新:** [AGENTS](../AGENTS.md)、[待定清单](DOCUMENTATION_REVIEW.md)

## 先检查，不假定代码存在

ProjectSight 是独立的本地优先项目智能与代码审计平台。已授权的技术方向：Rust Shared Core、Clap CLI、Tauri 2 Desktop、React/TypeScript、本地 SQLite。两端不得重复业务，P0 无网仍可审计，P1 才有可选可插拔 AI。文档基线已纳入 Git；文档交付不是工程实现。重新用目录列表和 Git 核对当前状态；任何文档都不授权自动开始实施、提交、推送或发布。

## 首读顺序

1. [AGENTS](../AGENTS.md)、[产品](PROJECT_OVERVIEW.md)、[路线](ROADMAP.md)；确认起点、任务顺序和非目标。
2. [架构](ARCHITECTURE.md)、[模块](MODULE_DESIGN.md)、[ADR](ARCHITECTURE_DECISIONS.md)；确认只有一个应用 API 和三 crate 起步。
3. [安全](SECURITY_MODEL.md)、[扫描](SCANNING_ENGINE.md)、[ignore](GITIGNORE_SPEC.md)、[预算](PERFORMANCE_BUDGETS.md)；T01 须证明受限原生前提，不能用通用 walker 回退。
4. [工程标准](ENGINEERING_STANDARDS.md)、[门禁](QUALITY_GATES.md)、[测试](TEST_STRATEGY.md)、[DoD](DEFINITION_OF_DONE.md)、[审查](CODE_REVIEW.md)、[待定清单](DOCUMENTATION_REVIEW.md)；明确证据与缺失的处理。
5. [实现指南](IMPLEMENTATION_GUIDE.md) 和 [T01 任务卡](tasks/T01-engineering-bootstrap.md)。后续任务只需读各卡引用的权威契约；[路线](ROADMAP.md) 列完整 T01–T12，每卡自带输入、输出、前置、验收及同步项。

## 启动 T01

获得 T01 实施授权后，检查仓库、历史、实际文件和他人变更，核对工具链、许可/权限、Windows 11 原生验收与 Ubuntu；允许的本地步骤按 T01 逐项建立。先做可行性验证和工程骨架，**不写完整扫描器，不安装被扫描项目依赖，不推送**。真实安全前提缺失不得使用更宽权限跳过；签名/源码许可待定只阻塞需要它的发布动作。

## 变更、测试与停机

已确认的专题规范是唯一权威，任务摘要通过链接继承。若矛盾影响安全、数据、公共接口、架构或必要验收，停止受影响实现，引用双方条款和任务编号，说明风险、可继续范围及需要的决定；把问题登记到 [文档检查](DOCUMENTATION_REVIEW.md)。不得以“没有禁止”为授权。通过决定修改权威处、ADR 和关联文档/追溯，再继续。生产不得读根外、不执行目标项目、不静默降安全级别、不把暂存/全局超限输出包装成成功，不将 AI 推断提升为确定性漏洞。

每任务从卡片测试清单出发先运行最相关检查，再跑回归、静态/构建和需要的实机验收；按 [DoD](DEFINITION_OF_DONE.md) 提供命令/输出、平台、提交/工作区、状态、最终 diff 与独立审查。发现缺失的测试标 NOT TESTED，阻塞写解除条件；未通过必需验收不得进入依赖任务。T01 按 [GATE-01 矩阵](QUALITY_GATES.md#t01-gate-01-必跑矩阵)完成实际本地检查，按[四层证据](QUALITY_GATES.md#本地执行与远端证据)分别记录 CI 配置与汇总、远端运行和保护。在冻结验收版本前完成 T01 §19 同步；将证据、独立人工审查和[正式签收记录](tasks/T01-engineering-bootstrap.md#17-验收证据)归档在验收输入树之外，三者绑定同一版本。T02 [入场时核验](tasks/T02-core-and-persistence.md#06-前置依赖)正式记录及实际起点，不凭代理自报启动。证据注明代码与执行结果，不能只把文档设计改名 Verified。

## 可直接转发的启动提示

> 先读 docs/AGENT_HANDOFF.md，按它的顺序读权威文档和 T01 任务卡。只在被授权后实施 T01；先核对实际项目、Git 和平台，不假定已有代码。遵守 T01–T12 的顺序和前置；逐任务测试、独立审查、归档证据，未通过验收不得进入依赖任务。遇重大矛盾或缺失停受影响部分并报告；变更须经授权、记录 ADR 并同步文档。不得绕过安全、测试、数据和发布门禁。
