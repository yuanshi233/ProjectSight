# 需求追溯矩阵

- **用途:** 连接需求、设计、接口、责任、测试与验收
- **范围:** 项目关键需求；实现后追加证据位置
- **状态:** Confirmed 追溯设计；全部计划测试 NOT TESTED
- **相关文档:** [测试](TEST_STRATEGY.md)、[路线](ROADMAP.md)
- **同步更新:** [DoD](DEFINITION_OF_DONE.md)、[变更](CHANGELOG.md)

测试 ID 是计划标识；尚无正式验收通过记录。已有 [T01 开发冒烟](../.github/workflows/product-bootstrap.yml)、[Linux 夹具](../tests/fs-boot/linux/README.md)和 [Windows 夹具](../tests/fs-boot/windows/README.md)，不代替必需平台的 FS-BOOT、IGN-03 或 GATE-01 正式证据。任务完成时追加实际文件、命令、运行结果与提交；不能只改状态。任务链接中的 §15–17 给出测试、验收标准和证据槽。

| 需求 ID | 设计、模块 / 接口 | 责任与计划测试 | 验收证据 |
|---|---|---|---|
| REQ-ARCH-01 | [架构](ARCHITECTURE.md) / Core Application、三 crate | [T01](tasks/T01-engineering-bootstrap.md) BOOT-02/GATE-01；[T06](tasks/T06-desktop-workflow.md) CT-01 | 无 GUI CLI 及图检查；两端独立规范化结果 |
| REQ-P0-01 | [范围](PROJECT_OVERVIEW.md) / 三模式、离线 | [T05](tasks/T05-cli-workflow.md) CLI-06；[T07](tasks/T07-p0-validation-and-preview.md) SEC-REG | 断网完成读、审计、历史和报告 |
| REQ-CFG-01 | [API](API_CONTRACTS.md) / resolve_config | [T02](tasks/T02-core-and-persistence.md) CFG-01 | 层级、预算信任、来源和安全诊断 |
| REQ-JOB-01 | [API](API_CONTRACTS.md) / token、事件与提交裁决 | [T02](tasks/T02-core-and-persistence.md) JOB-01；[T05](tasks/T05-cli-workflow.md) CLI-03；[T06](tasks/T06-desktop-workflow.md) JOB-UI | 真工人停止、释放锁、竞态裁决与终态 |
| REQ-DB-01 | [迁移](DATABASE_MIGRATIONS.md) / SQLite 与锁 | [T02](tasks/T02-core-and-persistence.md) DB-01/02/03 | 双进程立即 BUSY；前/中/后崩溃无部分公开；旧库恢复 |
| REQ-DB-02 | [模型](DATA_MODEL.md) / plan_prune、compact、留存 | [T02](tasks/T02-core-and-persistence.md) DB-04；[T05](tasks/T05-cli-workflow.md) CLI-05；[T07](tasks/T07-p0-validation-and-preview.md) DB-REC | 预览确认/过期不删、审计、坏库和空间恢复 |
| REQ-FS-01 | [安全](SECURITY_MODEL.md) / 同一根能力 | [T01](tasks/T01-engineering-bootstrap.md) FS-BOOT；[T03](tasks/T03-scanning-and-exact-duplicates.md) FS-01/02 | 真 junction/reparse/symlink 与换路径；各必需原生平台的[两阶段证据](SECURITY_MODEL.md#文件访问观测证据)：同访问路径的正向有效性记录；与之绑定的负向记录分别给出打开与读取的观测，证明根外哨兵未被打开且未被读取。缺有效观测不通过 |
| REQ-SCAN-01 | [扫描](SCANNING_ENGINE.md) / 分类与物理行 | [T03](tasks/T03-scanning-and-exact-duplicates.md) ENC-01/SCAN-01 | 四 BOM、短读、换行、null、变化与候选预算 |
| REQ-IGN-01 | [ignore](GITIGNORE_SPEC.md) / 目录匹配 | [T03](tasks/T03-scanning-and-exact-duplicates.md) IGN-01–07；[T01](tasks/T01-engineering-bootstrap.md) 最小内存编译 | 禁源未读、BOM/否定/剪枝/深层 include、超限原子 |
| REQ-BUD-01 | [预算](PERFORMANCE_BUDGETS.md) / 共用计量 | [T03](tasks/T03-scanning-and-exact-duplicates.md) SCAN-01；[T04](tasks/T04-rules-and-json-report.md) Finding 上限；[T07](tasks/T07-p0-validation-and-preview.md) PERF-01 | 并发预留、恰达/越界、失败不发布及实测原始数据 |
| REQ-DUP-01 | [引擎](ANALYSIS_ENGINE.md) / 原字节分组 | [T03](tasks/T03-scanning-and-exact-duplicates.md) DUP-01 | 有界分桶+复核；失败不合并、逻辑字节真实 |
| REQ-RULE-01 | [引擎](ANALYSIS_ENGINE.md) / Finding 规则证据 | [T04](tasks/T04-rules-and-json-report.md) RULE-01/EVID-01/SECRET-01 | 每规则阴阳性、定位、证据充分度、脱敏 |
| REQ-OUT-01 | [错误](ERROR_HANDLING.md) / export_run、版本化 JSON | [T04](tasks/T04-rules-and-json-report.md) JSON-01/REPORT-01；[T05](tasks/T05-cli-workflow.md) CLI-01/02 | 固定 schema、无覆盖、机器输出、稳定退出码 |
| REQ-UI-01 | [Desktop](DESKTOP_SPEC.md)、[交互](UI_UX_SPEC.md) / 受限 IPC 与预览 | [T06](tasks/T06-desktop-workflow.md) IPC-01/UI-01/02/A11Y-01 | 真实权限拒绝、可用键盘、高 DPI、非假数据 |
| REQ-QUALITY-01 | [门禁](QUALITY_GATES.md)、[依赖](DEPENDENCY_POLICY.md) / 审查与工具 | [T01](tasks/T01-engineering-bootstrap.md) GATE-01；[T07](tasks/T07-p0-validation-and-preview.md) SEC-REG | 负向门禁会失败，独立批准和安全证据 |
| REQ-DIAG-01 | [DoD](DEFINITION_OF_DONE.md)、[安全](SECURITY_MODEL.md) / tracing/诊断 | [T02](tasks/T02-core-and-persistence.md) 结构化事件；[T07](tasks/T07-p0-validation-and-preview.md) DIAG-01；[T12](tasks/T12-macos-and-release-candidate.md) doctor | Job/Run/预算可追，脱敏确认且不自动外发 |
| REQ-INC-01 | [分析](ANALYSIS_ENGINE.md) / parser/cache/token | [T08](tasks/T08-incremental-ast-and-similarity.md) CACHE-01/PARSE-01/SIM-01 | 全量等价、同 mtime 变化、支持级别与真值基准 |
| REQ-DEP-01 | [分析](ANALYSIS_ENGINE.md) / 依赖与 Git | [T09](tasks/T09-dependencies-and-git.md) DEP-01/02/GIT-01/NET-01 | 可溯版本和边、只读、授权数据及时效 |
| REQ-DIFF-01 | [模型](DATA_MODEL.md)、[API](API_CONTRACTS.md) / diff、PDF/SARIF | [T10](tasks/T10-history-diff-and-reports.md) DIFF-01/SARIF-01/PDF-01 | 不把缺覆盖当修复；实际导入与 CJK PDF |
| REQ-AI-01 | [AI 安全](AI_SECURITY.md) / Provider | [T11](tasks/T11-ai-workspace.md) AI-01–04/CT-01 | 无批零请求、脱敏、范围重批、断网不改本地事实 |
| REQ-REL-01 | [发行](RELEASE_PROCESS.md) / 原生平台与完整性 | [T07 测试](tasks/T07-p0-validation-and-preview.md#15-测试计划)：REL-01、ART-01、SEC-REG、DB-REC、PERF-01；[T12 测试](tasks/T12-macos-and-release-candidate.md#15-测试计划)：REL-01、ART-01、DB-REC、P0 安全回归 | 见下方[发行证据分列](#发行证据分列)，两类证据不得互相代签。 |

## 发行证据分列

下表是 REQ-REL-01 的计划证据，不是执行结果。

| 阶段 | 验收入口 | 必需证据 |
|---|---|---|
| T07 内部预览 | [任务卡](tasks/T07-p0-validation-and-preview.md#16-验收标准)、[内部预览流程](RELEASE_PROCESS.md#t07-内部预览流程) | Windows/Linux 原生安装/升级/卸载、离线、安全、恢复与回滚、同环境性能、预览最终被验收字节摘要和产物清单、SPDX JSON SBOM、第三方许可、预览/变更说明和独立审查。允许未签，须如实标识，不作正式发行。 |
| T12 正式发行候选 | [任务卡](tasks/T12-macos-and-release-candidate.md#16-验收标准)、[正式发行流程](RELEASE_PROCESS.md#t12-正式发行流程) | 三平台原生安装/升级/卸载（含 macOS 双架构）、安全、性能与恢复；按平台签名/公证后复验最终字节摘要和安装，归档产物清单、SPDX JSON SBOM、第三方许可及人工批准。未经批准不公开。 |

覆盖检查以关键语义是否有测试和责任归属为准，不把需求数、文件数或未来测试数当成软件质量。测试/证据缺失不能填 Verified。
