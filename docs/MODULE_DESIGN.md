# 模块职责和依赖

- **用途:** 规定模块输入输出与禁止职责
- **范围:** 三 crate 和 Core 内部模块
- **状态:** Confirmed 职责；具体签名以接口规范和任务为准
- **相关文档:** [架构](ARCHITECTURE.md)、[Core API](API_CONTRACTS.md)
- **同步更新:** [门禁](QUALITY_GATES.md)、[任务指南](IMPLEMENTATION_GUIDE.md)

| 模块 | 入 → 出 | 允许依赖 / 禁止承担 |
|---|---|---|
| Domain | 可信构造参数 → Project/Run/File/Finding/Severity/Dependency/Report 等值与状态 | 纯类型及不变量；无 IO、UI、SQL、运行时服务 |
| Application | 项目、模式、生效选项、Run/Job ID → 任务、快照、事件、查询 | 调用域与明确边界；不把适配器格式当业务模型 |
| Config | 受限项目配置、可信用户设置、显式参数 → 生效配置、来源与安全诊断 | 合并/验证集中 Core；不读取或回显凭据 |
| 受限文件访问 / Scanner | 根能力、范围、预算、取消 → 已验证句柄上的文件事实、覆盖缺口 | 路径和句柄归属在访问层；Scanner 不以 glob 代替安全控制 |
| Analysis / Duplicates | 已分类文件事实、版本规则、受限内容 → Finding、证据和重复组 | 无 SQL/UI、不得执行项目；专家工具需另审 |
| Storage / Repository | Run 生命周期和写批次 → 发布、查询、迁移/恢复、维护 | 唯一 SQLite/锁所有者；不计算 Finding |
| Report | 已发布事实与输出授权 → JSON/P1 SARIF/PDF 或失败 | 不重扫、不凭空补覆盖或图关系；不执行项目模板 |
| P1 Parser / Dependency / Git / AI | 受限内容或授权请求 → AST 事实、依赖、Git 状态、AI Insight | 只读与显式网络边界；不改变 P0 分类，不执行仓库命令 |
| CLI / Desktop | 用户命令、信号、IPC → Core 调用与表现 | 不直接创建 SQLite、打开任意项目路径、计算风险或发 AI 请求 |

T01 的 [crate 图检查](../scripts/check_arch.py)只覆盖现有骨架的依赖方向，未验证尚未实现的业务模块和 DTO。CI 用 `cargo metadata` 检查 crate 图和 Core/CLI 无 Tauri；Core 以内建可见性和窄导入检查控制边界。DTO 演化同步 Rust→TS 生成；单纯目录存在不能证明职责正确，跨端夹具和负向测试一起验收。不要为了拆分而新增 crate。
