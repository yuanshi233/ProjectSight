# Desktop 与 IPC 规格

- **用途:** 规定前后端调用与任务生命周期
- **范围:** Tauri 2 P0/P1
- **状态:** Confirmed 设计；无桌面工程
- **相关文档:** [API](API_CONTRACTS.md)、[UI](UI_UX_SPEC.md)
- **同步更新:** [门禁](QUALITY_GATES.md)、[T06](tasks/T06-desktop-workflow.md)

React 只持当前选择、筛选、分页、加载和展示状态，服务端事实从 Core 查询。P0 用内置 React 状态/上下文和单一类型化 IPC 客户端，不先引入另一业务状态库；新增依赖走准入。Rust 应用状态显式拥有一个 Core 服务和 Job 注册表，后台工作不阻塞 WebView。Project/Run/File ID 不接受为任意路径替代。

命令使用 `invoke`、DTO 来自 ts-rs、进度走任务 Channel。Rust 验证所有输入和对象关系，连已生成 TS 参数也不例外。命令 Capability 精确到窗口/WebView/命令；真实拒绝未授权窗口，不能只看配置存在。CSP 生产仅打包资源和必要 IPC，开发例外不流入安装包；不开放通用 shell/fs/sql/network 插件，无 CDN 核心脚本。新插件需独立评审。

取消按钮调用真实 `cancel_job`，显示已接受/正在停止/发布中太晚，终态来自 Core/SQLite；关闭面板不等于取消，丢订阅可拉快照。关闭窗口有任务时给继续等待或取消后退出的明确选择，不静默强杀已发布事务；精确 OS 关闭交互在 T06 测试并冻结。外进程运行只显示 Run 与 busy，不支持跨进程取消。

历史分页读不持长快照；只读预览校验历史摘要，内容变化说明不可定位。系统对话框提供根与导出授权，不能给前端任意读写。错误包含稳定分类和可理解动作，不只 toast 模糊失败；剪枝/编码/预算缺口在摘要和详情可见。数据库删留、迁移、busy 与 AI 外发全部调用共用 Core。

验收包括真实 WebView 取消、IPC 负向、CLI 独立 Run 规范化一致、权限最小化、窗口关闭、长列表和无障碍。纯浏览器组件测试不代替原生 IPC 或 Capability 证明。
