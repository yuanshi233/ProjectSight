# 文档审查与未决事项

- **用途:** 记录来源、冲突、覆盖和检查边界
- **范围:** Documentation-Only 交付，不是产品验收
- **状态:** Confirmed 设计索引；实施与真实性能验证未发生
- **相关文档:** [索引](README.md)、[追溯](TRACEABILITY_MATRIX.md)
- **同步更新:** [交接](AGENT_HANDOFF.md)、[ADR](ARCHITECTURE_DECISIONS.md)

## 来源与冲突处理

编写前检查 `D:\demo\ProjectSight`：无隐藏或普通条目，不是 Git 仓库，无既存项目文档可并入。有效设计来源为：完整产品方案 → 实施前审查修订 → ignore/Windows 定稿 → ignore BOM/层级/include/规则预算局部修订 → Engineering Excellence 和 Charter。文档自包含，不要求实施代理访问这些对话；后续更改以当前权威主题和经批准的 ADR 为准。

| 发现的旧表述差异 | 已有明确裁决及落点 |
|---|---|
| 初稿把进度/取消放 P1，同时要求耗时任务可停 | 确认前移基础进度/取消至 P0，P1 仅增强；见 [API](API_CONTRACTS.md) |
| 旧草案把目录遍历与 ignore 库自动读取混用 | 后续定稿明确 Core 受限 IO、库只内存匹配；见 [ignore](GITIGNORE_SPEC.md) |
| 早期 Windows 只写开发环境或以 25H2 为主 | 定稿使用 26H2 主、25H2 兼容、Win10 冒烟；见 [发行](RELEASE_PROCESS.md) |
| 旧草案记报告元数据，容易让导出争库写锁 | 后续规范明确 P0 流式导出不争写锁登记，已发事实不变；见 [模型](DATA_MODEL.md) |
| 早期按编号易理解为 T06 必须等 T05 才开工 | 修订明确 T02 搭壳、T04 接数、T05 后跨端，T07 等二者完成；见 [路线](ROADMAP.md) |
| NOT RUN / NOT TESTED 两种写法 | Charter 明确等义，统一输出 NOT TESTED；见 [DoD](DEFINITION_OF_DONE.md) |

同一阶段出现尚未裁决的公开契约、安全、数据或架构冲突，登记双方原文与负责任务/影响/阻塞，等待明确批准，不自行选边。实现细节只能在授权范围内决定，必须维护关键语义和证据。

## Pending 与需要实际验证的事项

| ID / 状态 | 所需决定或可验证前置 | 责任与阻塞边界 |
|---|---|---|
| PD-01 Pending | ProjectSight 自身源码许可证、版权主体、公开权限 | 所有者；仅公开/正式阶段阻塞，不能继承参考项目许可 |
| PD-02 Pending | 安全受理人/私下渠道、签名身份、发布授权和真实批准人 | 所有者；公开与正式候选门禁，不用假身份 |
| PD-03 Pending | Windows11 26H2/25H2、Ubuntu 真实环境和测试对象权限；macOS 两架构 | T01/T03/T07/T12；需要的平台或真实夹具缺失阻塞相应证明 |
| PD-04 Pending | 工具链、实际库与锁、构建/审计工具和许可 | T01 实际验证；不以文档配方宣称可构建 |
| PD-05 Pending | 精确 DTO/列/错误线形、游标及未知配置字段策略 | T02，T04 固化报告，T05/T06 固化适配器行为；不猜已冻结公共接口 |
| PD-06 Pending | 二进制签名/控制字符集合、规则 ID/阈值、P1 语言/Provider 能力细节 | T03/T04/T08/T11 分别用夹具确定；不改变范围和访问策略 |
| PD-07 Pending | 真正的原生受限 API 可行性、有界工作集、规则预算/真实性能 | T01/T03 校准，T07 平台基线；无数据不写性能保证 |
| PD-08 Pending | 远端规则和独立读者/审查资源 | 获明确授权才配置，AI 自查不代签；不阻塞撰写设计 |

## 实施契约待决事项

以下事项均为 **Pending**。T01 验收契约的文档修订不授权实施 T01，也不决定下游公共行为。可以遵循已确认规则，但不得把建议当作裁决；受影响的实现或签收须等待对应解除条件。

### 配置读取与预算起点

**已确认：** `resolve_config` 查询生效配置及来源；`start_analysis` 启动任务并返回 Job/Run 标识，竞写 `busy` 不创建 Run。用于分析的配置读取计累计扫描 I/O；时间预算使用正式入场后的单调时钟，到进入最终发布前为止，不含另行报告；预算数字不变。项目配置与 Scanner 共用受限根能力，不能用普通打开；配置不合法是 `invalid_config`（CLI 2），权限、I/O 或身份变化不应在没有裁决时一概归为配置语法错误。依据：[API](API_CONTRACTS.md#任务与裁决)、[预算](PERFORMANCE_BUDGETS.md)、[安全](SECURITY_MODEL.md)、[错误](ERROR_HANDLING.md)、[数据库锁](DATABASE_MIGRATIONS.md)。

#### AC-P01

**Pending · T02，所有者批准，T03 继承。** 配置层合并优先级不定义 I/O 时序。独立 `resolve_config` 是否及如何限额、何时读取和校验未定；`start_analysis` 中取写锁、预算建账、正式入场、读取/校验、固定生效配置和创建 Run 的顺序未定。配置读取中或解析后变化时，是否重读、错误类别及 Run 是否创建或可见也未定。独立查询不因此被裁定免限额或沿用分析预算；项目配置的信任边界和分析实际读取归账不变。**解除条件：** 所有者在 T02 受影响实现前批准时序及失败表，同步 API/预算和配置夹具；T01 不依赖此决定。

### 任务竞争与命令结果

| 已确认的独立场景 | Run 与分析明细 | 导出与 CLI |
|---|---|---|
| 取消在发布裁决前获胜 | 不成功提交，不发布明细；状态为取消 | 取消退出 4，不把暂存事实当报告 |
| 总超时或全局预算错误阻断发布 | 不成功提交，不发布明细，分别保留 `timeout` / `resource_limit` | 运行失败退出 3；ignore 预算场景已有“总截止先到则 timeout”规则 |
| 进入最终发布后收到取消 | 取消请求 `too_late`，不决定 Run 结果；提交成功才发布明细。提交不明从新连接确认，不盲重写 | 不因为 `too_late` 报用户取消 4；事务失败按运行失败处理 |
| 成功提交但有局部覆盖缺口 | `succeeded`，明细和覆盖缺口可读，不是失败 Run 的部分发布 | `--require-complete` 触发退出 3，不重写 Run；没有该门禁时缺口仍要披露 |
| 已提交后导出失败 | 保留成功 Run 及已发布明细 | 导出失败退出 3，保留旧目标文件 |
| 成功分析/输出且命中风险阈值 | 已提交的事实不变 | `--fail-on` 命中且成功输出时退出 1；展示过滤不改变风险判定，不以退出 1 掩盖运行/输出失败 |

依据：[API 任务裁决](API_CONTRACTS.md#任务与裁决)、[数据库发布边界](DATABASE_MIGRATIONS.md#发布边界)、[ignore 预算](GITIGNORE_SPEC.md#预算和失败)、[错误与覆盖语义](ERROR_HANDLING.md)、[CLI 退出码](CLI_SPEC.md)。上表只说明已确认分支，不按叙述顺序推导竞争优先级，也不裁决机器输出通用规则在 AC-P03 组合场景的应用。

#### AC-P02

**Pending · T02，所有者批准，T03/T05/T06 继承。** 同一裁决点同时观察到取消、总截止、全局预算错误中的两项或三项时，没有完整优先级。上表已确认的独立结果、发布裁决与 ignore 已有截止规则保持不变。**解除条件：** 所有者在受影响实现前批准可观察的裁决点及组合表，逐项明确终态、稳定码与主诊断证据的选择；同步 Core 契约和可复验竞态用例。

#### AC-P03

**Pending · T05，所有者批准，T04/T06 核对共享导出语义。** 覆盖门禁、风险阈值和导出失败条件组合时，是否尝试导出、CLI 退出码和 stdout/stderr 各自的正文及诊断仍待裁决。已确认的独立场景照旧，不能由其条款顺序、退出码表或通用机器输出规则推导优先级。**解除条件：** 所有者在 T05 冻结受影响 CLI 契约前批准组合矩阵；逐项记录已提交 Run 与覆盖、是否尝试导出及其结果（未尝试／成功／失败）、退出码、stdout 与 stderr 各自输出什么（正文、诊断或为空）。T05 按获批矩阵做黑盒验收，验证任何门禁或导出结果均不改写已提交 Run 的状态、事实或覆盖记录。

### 后续阶段证据判据

- **AC-P04 · T09/T10，所有者批准。** 已确认跨路径配对须有能将旧路径、新路径与对应同项目 Run/Git 状态关联的可核对来源。具体哪些 Git 事实可作为确证证据、如何关联两个版本状态仍待决定。建议先审可取得的只读证据及其不确定性；不以相似或无法关联的数据补关系。**解除条件：** 由所有者批准证据来源、Run/Git 状态关联、旧→新映射和未证实夹具；T09 冻结并签收该交接须有批准和夹具证据，T10 按获批版本验收。
- **AC-P05 · T11/T12，所有者批准。** 本地和模拟必测，任何真实 Provider 请求另须明确授权。真实冒烟的必测范围，以及它是否为 T11 签收和 T12 解锁的必要门禁，尚未决定。建议分别记录每个 Provider/端点/模型/能力的实测或未测范围；未真测不声称兼容。**解除条件：** 明确批准必须与条件性用例、未获授权/服务不可用时的签收规则和兼容声明边界；未裁决不放行。

## T01 验收修订追溯

| 审查项 | 修订落点 | 契约状态（非产品验收） |
|---|---|---|
| 4.1 原生门禁、签收和解锁 | [T01 §§12、16、20](tasks/T01-engineering-bootstrap.md#16-验收标准)、[T02 §06](tasks/T02-core-and-persistence.md#06-前置依赖) | CLOSED |
| 4.2 文件系统分层与平台 | [安全矩阵](SECURITY_MODEL.md#原生文件系统验证矩阵)、[T01 §15](tasks/T01-engineering-bootstrap.md#15-测试计划)、[T03 §§13–17](tasks/T03-scanning-and-exact-duplicates.md#13-安全要求) | CLOSED |
| 4.3 IGN-03 分层 | [T01 子集](GITIGNORE_SPEC.md#t01-最小子集)、[T03 完整集](GITIGNORE_SPEC.md#t03-完整集) | CLOSED |
| 4.4 逐项状态与整体签收 | [DoD](DEFINITION_OF_DONE.md#状态与签收)、[T01 §§15–17](tasks/T01-engineering-bootstrap.md#15-测试计划) | CLOSED |
| 4.5 配置/入场/预算 | [配置边界及 AC-P01](#配置读取与预算起点)、[API](API_CONTRACTS.md)、[数据流](DATA_FLOW.md)、[T02 §11](tasks/T02-core-and-persistence.md#11-接口与数据契约) | PARTIALLY CLOSED |
| 4.6 取消/发布/退出 | [已确认分支及 AC-P02/P03](#任务竞争与命令结果)、[T05 §11](tasks/T05-cli-workflow.md#11-接口与数据契约)、[T02 §11](tasks/T02-core-and-persistence.md#11-接口与数据契约) | PARTIALLY CLOSED |
| 4.7 后续交接和签收 | [T09 §11](tasks/T09-dependencies-and-git.md#11-接口与数据契约)、[T10 §11](tasks/T10-history-diff-and-reports.md#11-接口与数据契约)、[T07 §16](tasks/T07-p0-validation-and-preview.md#16-验收标准)、[质量门禁](QUALITY_GATES.md)、[T11 §16](tasks/T11-ai-workspace.md#16-验收标准) | PARTIALLY CLOSED：T07 已澄清，AC-P04/P05 待决 |

## Git 初始化后的验收契约复核

本轮仅初始化本地 Git 与私有远端、修订文档并核对契约；以下 `CLOSED` 只关闭所列的文档问题，不是 T01 整体签收，也不裁决 [AC-P01–AC-P05](#实施契约待决事项)。

| 问题 | 文档状态与核查入口 |
|---|---|
| H1 | CLOSED — [唯一 GATE-01 矩阵](QUALITY_GATES.md#t01-gate-01-必跑矩阵)和[四层证据](QUALITY_GATES.md#本地执行与远端证据)；无远端权限仍可形成真实本地汇总。任一必需实例失败、缺失或取消均不得通过。 |
| M1 | CLOSED — [两阶段观测](SECURITY_MODEL.md#文件访问观测证据)及[用例口径](TEST_STRATEGY.md#文件访问证据用例)；Windows/Linux 各自取证。仅有空日志、mock、其他平台结果或无效观测均不能证明根外哨兵未打开且未读取。 |
| M2 | CLOSED — [AC-P01](#ac-p01)；合并优先级不等于读取顺序，分析读取仍计累计 I/O。受影响实现前须批准入场时序及失败表。 |
| M3 | CLOSED — [AC-P02](#ac-p02)、[AC-P03](#ac-p03)与 [T05 CLI-02](tasks/T05-cli-workflow.md#15-测试计划)；组合矩阵先批准再冻结，并核对已提交 Run 不变。 |
| M4 | CLOSED — [T09 取证及交接](tasks/T09-dependencies-and-git.md#17-验收证据)、[T10 版本核对](tasks/T10-history-diff-and-reports.md#11-接口与数据契约)；获批与夹具证据必须属于同版，未解除 AC-P04 不签收相关交接。 |
| M5 | CLOSED — [T07 内部预览](RELEASE_PROCESS.md#t07-内部预览流程)可未签，不免其他门禁；[T12 正式发行](RELEASE_PROCESS.md#t12-正式发行流程)单独完成签名/公证、最终字节复验、独立审查和发布授权，不能沿用 T07 通过状态。 |
| L1 | CLOSED — [REQ-FS-01 与发行证据](TRACEABILITY_MATRIX.md#发行证据分列)区分打开与读取并分列 T07/T12。 |
| L2 | CLOSED — [T01 正式签收与版本绑定](tasks/T01-engineering-bootstrap.md#17-验收证据)和 [T02 入场](tasks/T02-core-and-persistence.md#06-前置依赖)；脏工作区不能仅凭 SHA 签收，无 Git 须完整快照。记录缺失、授权不可验证或实际起点不匹配均阻断 T02。 |

本轮核对了架构和任务依赖、原生安全、测试状态、待决边界、追溯与发行。上述反向场景仅做契约走读；未执行产品测试、原生观测、T01 工作流或分支保护拒绝路径。独立只读复审待进行，不以集成自查代签。

## 完成与验证边界

文档主题与任务的完整索引见 [导航](README.md) 和 [路线](ROADMAP.md)。Implemented/Verified 属于未来工程；初版仅编写文档；本轮另行初始化本地 Git 和私有远端，仍未生成工程或运行产品、基准与平台测试。任务计划证据不是测试报告。

## 文档质量检查

下表是初版文档批次的历史记录；本轮复核范围见上节。

| 检查 | 结果 | 实际方法和证据 |
|---|---|---|
| 文件范围与 Markdown 结构 | PASS | PowerShell 管道调用本机 `node -`，临时检查逻辑不写入仓库。50 份均为 UTF-8 Markdown，检查一级标题、5 个元数据项、围栏配对、表格列数和尾随空白。无非 Markdown 文件。 |
| 链接、导航、编号 | PASS | 513 处相对链接可解析，检查锚点、导航覆盖；T01–T12 各一份卡片，合计 240 个必需章节。逐项对照路线与卡片直接依赖，含 T06 阶段性前置。 |
| 术语、架构、安全和技术契约 | PASS | 人工对照架构/接口/任务卡，核对同 Core、P0 离线、P1 AI、取消/事务、SQLite BUSY、ignore 作用域、include、BOM、预算与原生平台口径。另以 22 项关键标记做防漏检查；标记不是行为证明。 |
| 覆盖与追溯 | PASS | 21 条唯一关键需求记录均指向设计和责任任务，覆盖 T01–T12；验收证据与计划测试区分，无现成产品证据。主题导航与任务索引覆盖实际文件。不报告虚构代码覆盖率。 |
| Mermaid 本地结构与图文核对 | PASS | 4 张图检查图类型、语句子集、节点或参与者、分支闭合及相关契约。该检查不等同完整语法解析或渲染。 |
| 正式 Mermaid 解析与渲染 | NOT TESTED | 本机未发现 `mmdc` 或可直接解析的 Mermaid 包；未安装依赖，也未把内容交给在线渲染服务。 |
| 冷启动文档走读 | PASS | 自查从交接进入 T01：可定位授权、真实状态、工具链/平台、输入、输出、非目标、20 节任务要求、必需证据和进入 T02 的停止条件。 |
| 独立读者交接 | NOT TESTED | 未启动第二个代理或取得独立读者实测；自查不代签。 |
| 产品构建、测试、性能和发布 | NOT TESTED | 不属于 Documentation-Only，未创建工程、初始化 Git、装依赖或运行 T01–T12。 |

初轮检查器通过旧 PowerShell 默认管道编码传递中文常量时产生误报；改用显式 UTF-8 后复查。依赖检查同时澄清了 T03/T04 卡片中直接前置与继承证据，未改任务图。Windows 版本名称按 Microsoft 发行页核对；未验证项目平台或签名。仍以 [留存和状态](DATA_MODEL.md)、[门禁](QUALITY_GATES.md) 和 [DoD](DEFINITION_OF_DONE.md) 的证据定义为准。

## 完成状态与实际清单

以下 50 份文件均已编写并纳入文档检查。没有只有标题的空壳。因产品未实施，各任务卡的产品实现和实测证据仍未完成；待确认项见上表。官方 Mermaid 验证和独立读者测试为未执行的文档验收，不影响如实交付正文，也不能写成通过。

```text
ProjectSight/
├── AGENTS.md
├── README.md
├── README.zh-CN.md
├── SECURITY.md
└── docs/
    ├── AGENT_HANDOFF.md
    ├── AI_SECURITY.md
    ├── ANALYSIS_ENGINE.md
    ├── API_CONTRACTS.md
    ├── ARCHITECTURE.md
    ├── ARCHITECTURE_DECISIONS.md
    ├── CHANGELOG.md
    ├── CLI_SPEC.md
    ├── CODE_REVIEW.md
    ├── CONTRIBUTING.md
    ├── DATA_FLOW.md
    ├── DATA_MODEL.md
    ├── DATABASE_MIGRATIONS.md
    ├── DEFINITION_OF_DONE.md
    ├── DEPENDENCY_POLICY.md
    ├── DESKTOP_SPEC.md
    ├── DOCUMENTATION_REVIEW.md
    ├── ENGINEERING_STANDARDS.md
    ├── ERROR_HANDLING.md
    ├── GITIGNORE_SPEC.md
    ├── IMPLEMENTATION_GUIDE.md
    ├── MODULE_DESIGN.md
    ├── PERFORMANCE_BUDGETS.md
    ├── PROJECT_OVERVIEW.md
    ├── QUALITY_GATES.md
    ├── README.md
    ├── RELEASE_PROCESS.md
    ├── ROADMAP.md
    ├── SCANNING_ENGINE.md
    ├── SECURITY_MODEL.md
    ├── TEST_STRATEGY.md
    ├── THREAT_MODEL.md
    ├── TRACEABILITY_MATRIX.md
    ├── UI_UX_SPEC.md
    └── tasks/
        ├── T01-engineering-bootstrap.md
        ├── T02-core-and-persistence.md
        ├── T03-scanning-and-exact-duplicates.md
        ├── T04-rules-and-json-report.md
        ├── T05-cli-workflow.md
        ├── T06-desktop-workflow.md
        ├── T07-p0-validation-and-preview.md
        ├── T08-incremental-ast-and-similarity.md
        ├── T09-dependencies-and-git.md
        ├── T10-history-diff-and-reports.md
        ├── T11-ai-workspace.md
        └── T12-macos-and-release-candidate.md
```
