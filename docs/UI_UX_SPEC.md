# 桌面信息架构与交互

- **用途:** 定义页面、状态和可访问性
- **范围:** P0 工作台与 P1 扩展
- **状态:** Confirmed 产品交互；精确尺寸待 T06 实机校准
- **相关文档:** [Desktop](DESKTOP_SPEC.md)、[产品](PROJECT_OVERVIEW.md)
- **同步更新:** [测试](TEST_STRATEGY.md)、[T06](tasks/T06-desktop-workflow.md)

专业开发者工作台，默认深色且可切浅色，使用统一 Design Tokens。深色背景 #111827、面板 #1F2937、正文 #E5E7EB、强调 #22D3EE；风险红/橙/黄/蓝灰并配文字/图标。避免装饰性图表、光效和无依据健康分。字体不先引 CDN 或额外分发字体，系统 UI/代码字体优先，新增字体需许可审查。

| 页面 | 信息和交互 |
|---|---|
| Dashboard | 当前项目、模式/时间、范围、覆盖/预算、文件/语言/物理行/未知行数、风险摘要和最近结果；图表有文字/表格替代 |
| Projects / Explorer | 用户选根、最近项目、范围预览、配置、语言和虚拟文件树；移除仅应用记录 |
| Code Analysis | 左虚拟树/搜索，中只读代码/行号/标记，右风险/规则/证据/修复；点击真实定位，内容变更不静默对旧行 |
| Security Audit | 严重度与证据充分度分别显示，按类别/文件/语言/状态过滤；不把疑似写成漏洞确认 |
| P0 重复详情 / P1 Duplicate Finder | 完全重复组、路径和逻辑字节；P1 相似片段/比较/相似度，说明非复制判决 |
| History | 状态、范围、版本、时间和耗时；P1 同项目双 Run 比较显示不可比较与新增/持续/解决/等级变化 |
| Report Center | 已发布事实预览、授权导出、错误/路径；不把失败产物标完成，不自动分享 |
| Settings | General、Appearance、Scanner、Rules、Privacy、Database、Reports；P1 Providers/Models；空间/清理预览/确认 |
| P1 AI Intelligence | 选择文件/模块/风险、脱敏范围预览/确认、模型/状态、引用与推断；有界请求历史，不无限上下文 |
| P1 Dependencies / Map | 直接/间接和来源、版本/告警/时间/许可证可用项；没有来源不画边 |
| P1 Git Intelligence | 分支、近期提交、文件变化与 Run 关联，全部只读 |

主导航按工作区/项目分析/历史管理分组，P1 页在实现前不占位。复用 AppShell、ProjectSwitcher、分页筛选表格、风险标签、证据、任务条、空状态、错误、确认对话框。

每页明确 idle/loading/empty/running/stopping/publishing/succeeded/failed/busy 和覆盖不足状态；任务太晚取消显示保存中，不假装停止。导出/清理等需要具体确认；不显示模拟业务数据。

快捷键 Ctrl/Cmd+O 打开、Ctrl/Cmd+Shift+S 扫描、Ctrl/Cmd+F 搜索、Ctrl/Cmd+, 设置、F5 刷新；不抢输入框和 OS 保留键。可键盘完成开项目→扫描→取消→浏览→导出，焦点可见并有合理返回，任务状态可被辅助技术感知；语义化标签、颜色非唯一、检查文字对比。高 DPI/缩放和合理最小窗口不隐藏关键按钮；T06 记录实际尺寸与平台，不能假设 CSS 已证明可访问。长列表/文件树虚拟化，代码只读、有界片段防止一次载入巨大文件。
