# 产品需求与范围

- **用途:** 确立产品目标及阶段边界
- **范围:** P0/P1/P2
- **状态:** Confirmed；未 Implemented 或 Verified
- **相关文档:** [README.zh-CN.md](../README.zh-CN.md)、[ARCHITECTURE.md](ARCHITECTURE.md)
- **同步更新:** [ROADMAP.md](ROADMAP.md)、[TRACEABILITY_MATRIX.md](TRACEABILITY_MATRIX.md)

ProjectSight 的定位是 AI-powered Project Intelligence & Code Audit Platform，口号 See the Whole Project. Understand Every Risk. 开发者接手陌生仓库应能离线理解目录、语言、规模和覆盖；复查者能定位规则证据；CI 能区分风险门禁、覆盖不足、失败和取消；桌面用户能管理项目、历史与报告。Local First、Shared Core、Evidence First、可测试及有界资源是验收约束。Finding 不等同于确认漏洞，AI 推断与规则证据分开；不生成无依据健康分。

| 阶段 | 能力 | 出口 |
|---|---|---|
| P0 / 0.1 | Windows/Linux CLI 与桌面；只读扫描、索引/语言/物理行数、SQLite、多项目历史、基础质量和安全规则、完全重复、JSON、阶段进度、真实取消、配置与确认式维护 | T01–T07；两端离线同结果 |
| P1 | 内容键增量、Tree-sitter、近似重复、依赖/版本告警、只读 Git、历史比较、AI、PDF/SARIF、macOS | T08–T12；1.0 前三平台原生验收 |
| P2 | 架构地图、高级依赖图和相似度、多模型、插件、PR、团队或远程服务 | 另行立项，不进入 T01–T12 |

P0 不做 AST/语义分析、联网漏洞库、AI、Git 工作台、代码编辑、实时监听或占位页面。报告写入须是用户指定目标；删除项目记录不删源文件。独立设计与实现，不引入参考项目代码、素材、文案或关联。计划公开源码，但授权、许可证及版权主体尚未确认。
