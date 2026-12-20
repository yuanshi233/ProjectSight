# T06 · Desktop 离线闭环

- **用途:** 独立实施与验收任务卡
- **范围:** 本任务定义的模块和边界
- **状态:** Confirmed 计划；未 Implemented/Verified
- **相关文档:** [路线](../ROADMAP.md)、[交接](../AGENT_HANDOFF.md)
- **同步更新:** 本卡第 19 节所列文档

## 01 任务编号和名称

T06，P0 Tauri/React 工作台、权限与跨端契约。

## 02 任务目标

用真实 Core 提供可访问、可取消且可定位证据的桌面产品。

## 03 背景

前端生成类型不代表授权；取消UI/订阅不代表停止Rust工作。

## 04 任务范围

Tauri IPC/DTO生成、窗口/任务、P0页面、只读预览、分页/虚拟化、配置/维护/导出、主题/键盘/高DPI、跨端比较。

## 05 明确的非目标

不做P1占位页、编辑器、通用SQL/fs/shell或第二套分析，不能用假数据填真实页。

## 06 前置依赖

T02 后可搭壳和IPC；T04 后接真实事实；T05 通过后完成跨端验收。分阶段不算提前完成。

## 07 输入

[Desktop](../DESKTOP_SPEC.md)、[UI](../UI_UX_SPEC.md)、[API](../API_CONTRACTS.md)、[安全](../SECURITY_MODEL.md)、[门禁](../QUALITY_GATES.md)。

## 08 输出

真实桌面工作台、严格TS/生成绑定、最小Capabilities/CSP、组件/IPC/原生E2E、跨端事实与取消证明。

## 09 影响模块

React组件/IPC客户端、Tauri适配和应用状态、必要DTO生成、原生测试；业务仍在Core。

## 10 详细实施步骤

1. 按Application边界映射invoke/Channel和已验证DTO，设置精确窗口/命令权限。
2. 用统一设计token和复用组件接Projects/Dashboard/Analysis/Security/History/Reports/Settings，文件树列表分页虚拟化。
3. 实现打开范围确认、只读证据/内容变化反馈、原生授权导出和维护预览确认。
4. 取消按钮接同Core服务的真实Job，丢事件拉快照，显示stopping/publishing/busy；冻结并测关闭窗口的明确选择。
5. 检查生产CSP无开发例外和多余插件；实现错误/空/加载/覆盖状态。
6. 真实WebView跑键盘/辅助技术/DPI/窗口、负向权限、两端独立扫描比较。

## 11 接口与数据契约

Rust DTO权威，ts-rs生成差异CI失败；对象关联与取消进程归属在Rust再校验。相同输入模式/配置/规则只归一化ID/时间/耗时，Finding/编码/覆盖/重复不可删。

## 12 错误处理

无权限/too_late/来源变化/外进程busy明确动作，不能静默换路径；终态不靠前端推断，导出失败不破坏Run。

## 13 安全要求

未授权窗口/命令/跨项目ID真实被拒绝；无通用shell/fs/sql/network，无CDN关键脚本；不可信代码/模型文本当数据。

## 14 性能要求

后台工作不阻塞UI；虚拟化、短分页事务与有界代码片段；不把全源/全结果放React状态，不为UI发重复分析。

## 15 测试计划

UI-01 页面全流程/空加载失败；IPC-01 DTO/归属/未授权；JOB-UI 同步暂停工人后按钮真正停止；CT-01 与CLI独立同快照一致；A11Y-01 键盘焦点/状态/主题/DPI/窗口；UI-02 原文件变更/外进程busy。

## 16 验收标准

真实Windows/Linux WebView通过P0流程，项目切换不串状态，CLI历史可见且独立分析一致；取消/权限有真实Core证据，主题/键盘/尺寸记录，不凭截图自签。

## 17 验收证据

原生OS/WebView/窗口权限、测试命令与日志、规范化差异、工人停止屏障、无障碍走查、CSP/Capability和独立审查、[DoD](../DEFINITION_OF_DONE.md)。

## 18 失败条件

只停动画、UI重算风险、任意路径预览、假数据、仅浏览器测代原生、忽略高DPI/键盘或未授权窗可调用。

## 19 完成后同步

[Desktop](../DESKTOP_SPEC.md)、[UI](../UI_UX_SPEC.md)、[API](../API_CONTRACTS.md)、[威胁](../THREAT_MODEL.md)、[追溯](../TRACEABILITY_MATRIX.md)、[变更](../CHANGELOG.md)。

## 20 后续衔接

T05/T06均完整签收才T07；P1页面等责任任务实现后再加入。
