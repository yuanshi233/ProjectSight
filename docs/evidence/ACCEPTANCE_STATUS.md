# T01–T12 验收状态快照

- **用途:** 区分开发预览实现与正式签收
- **范围:** T01–T12、PD-01/PD-02
- **状态:** 2026-12-22 实况；不替代任务卡签收
- **相关文档:** [路线](../ROADMAP.md)、[质量门禁](../QUALITY_GATES.md)、[待决清单](../DOCUMENTATION_REVIEW.md)
- **同步更新:** [路线](../ROADMAP.md)、[质量门禁](../QUALITY_GATES.md)、[变更记录](../CHANGELOG.md)

| 项 | 状态 | 依据与解除条件 |
|---|---|---|
| T01 | `BLOCKED` | 本地 Windows 10/WSL2 开发检查不能替代规定的 Windows 11 26H2/NTFS、Ubuntu 24.04/ext4 原生证据、独立系统级 I/O 观测及非作者人工签收。 |
| T02 | `BLOCKED` | 依赖 T01 正式记录；Preview SQLite schema v2、句柄快照发布和迁移测试不计为 T02 验收。 |
| T03 | `BLOCKED` | 依赖 T02；Windows/Linux 开发预览与精确重复核心已实现，但原生安全矩阵、预算基准和完整 T03 套件未签收。 |
| T04 | `BLOCKED` | 依赖 T03；基础行长 Finding/JSON 只是开发预览。 |
| T05 | `BLOCKED` | 依赖 T04；Preview `scan`/`analyze` 不等于完整 CLI 契约或 AC-P03 裁决。 |
| T06 | `BLOCKED` | 依赖 T05；Windows Tauri 预览已有真实工作流，但完整跨端、无障碍/DPI、恢复与独立证据未签收。 |
| T07 | `BLOCKED` | 依赖 T05/T06、双平台原生安装/性能/安全证据、SBOM/许可/独立审查；Windows 10 已验证未签名 NSIS 内部构建的安装、升级机制与卸载，见[验证记录](PREVIEW_VERIFICATION.md)，不替代规定平台和正式验收。 |
| T08 | `BLOCKED` | 依赖 T07；增量、AST、近似重复未实现验收。 |
| T09 | `BLOCKED` | 依赖 T08；依赖与只读 Git 能力未验收，AC-P04 未批准。 |
| T10 | `BLOCKED` | 依赖 T09；只有 Preview 报告差异核心/桌面入口，正式指纹、SARIF/PDF 与覆盖契约未验收。 |
| T11 | `BLOCKED` | 依赖 T10；AI 能力未实现，需独立授权与安全验收。 |
| T12 | `BLOCKED` | 依赖 T11；macOS、正式签名/公证、最终字节、独立审查与发布授权未完成。 |
| PD-01 | `Pending/ BLOCKED` | 项目版权主体、许可证/条款和公开范围未决定。 |
| PD-02 | `Pending/ BLOCKED` | GitHub Private Vulnerability Reporting 已启用，未签名公开预览已获授权；正式签名身份、正式发布批准人与响应 SLA 仍未决定。 |

本地开发证据只证明当前实现和回归行为，不改变上表正式状态。非作者人工审查、真实原生环境操作记录和最终签收必须由获授权责任人另行归档。
