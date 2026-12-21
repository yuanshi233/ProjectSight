# ProjectSight

- **用途:** 项目入口与现实状态
- **范围:** 产品与阅读路径
- **状态:** 公开 0.1.0 预览版（未签名）；T01–T12 尚未正式签收
- **相关文档:** [README.md](docs/README.md)、[AGENT_HANDOFF.md](docs/AGENT_HANDOFF.md)、[README.md](README.md)
- **同步更新:** [README.md](README.md)、[PROJECT_OVERVIEW.md](docs/PROJECT_OVERVIEW.md)、[ROADMAP.md](docs/ROADMAP.md)

ProjectSight 是规划中的 AI-powered Project Intelligence & Code Audit Platform。独立 CLI 与桌面工作台共享一个 Rust 分析核心。

## 产品与架构

已确认技术栈：Rust Shared Core、Clap CLI、Tauri 2 Desktop、React + TypeScript、本地 SQLite。P0 提供离线发现、文件与语言统计、基础质量和安全风险、完全重复、历史及 JSON 报告。P1 增加增量与 AST 分析、相似度、依赖与只读 Git、历史对比、可选 AI Provider、PDF/SARIF 和 macOS。

CLI 和 Desktop 共用配置、分析、存储和报告。项目访问受限；不执行项目代码、不安装其依赖，也不默认上传源码。

## 可用性

CLI 与离线[桌面开发构建](apps/desktop/README.md)共用一套受限扫描器。Windows 使用本地 NTFS 句柄，Linux 在本地 ext4 上使用 `openat2`，其他文件系统安全拒绝。CLI 支持有界扫描与经字节复核的精确重复分析。Windows 桌面构建支持原生选择目录、实时计数、取消、结果详情、重复文件分组、SQLite 历史、同项目报告对比和 JSON 导出。未签名的公开预览通过 GitHub Release [`v0.1.0-preview`](https://github.com/yuanshi233/ProjectSight/releases/tag/v0.1.0-preview) 提供。正式原生平台、性能与发行验收仍待完成。

## 预览快速开始

需要 Rust 1.95.0，以及 Windows x64/NTFS 或 Linux x64/ext4：

```powershell
cargo run --locked -p projectsight-cli -- scan "D:\Projects\Example"
cargo run --locked -p projectsight-cli -- scan "D:\Projects\Example" --json
cargo run --locked -p projectsight-cli -- scan "D:\Projects\Example" --output "D:\Reports\example.json"
cargo run --locked -p projectsight-cli -- analyze "D:\Projects\Example" --format json
```

扫描器使用受限目录句柄，拒绝符号链接/重解析点与多硬链接，排除敏感条目和生成目录，使用 `.gitignore` 规则，不执行被扫描项目。精确重复分析对原始文本字节计算摘要，使用固定代表和受累加预算限制的重读进行字节复核，绝不删除文件。报告绝不覆盖既有文件。可用 `--max-files`、`--max-bytes`、`--max-file-bytes`、`--max-text-bytes`、`--max-depth`、`--max-findings`、`--max-line-length` 限制工作量。

预览退出码：`0` 完整；`1` 不完整但生成报告；`2` 输入或参数错误；`3` 运行、分析、预算或输出失败。这不是尚未裁决的 AC-P03 通用 CLI 组合契约。其他平台在受限句柄后端实现前明确拒绝。`v0.1.0-preview` Release 提供未签名的 Windows NSIS 安装包、便携桌面程序、CLI 可执行文件和 CLI ZIP。它们属于预览产物，不是已签名稳定版或正式候选。限制和证据见 [MVP 说明](MVP_RELEASE_NOTES.md)。

仓库与未签名预览已按项目所有者的明确授权公开。第一方源码许可证尚未选择，公开可见性不授予复用权。版权主体、正式许可证与签名身份仍待确定。敏感安全问题可通过已启用的 GitHub Private Vulnerability Reporting 私下报告；不承诺响应时限。

第三方组件仍适用各自许可证。预览依赖清单与可复现的通知文本见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 及 Release 附件 `THIRD_PARTY_NOTICES.txt`。

## 从这里开始

阅读[文档导航](docs/README.md)、[实施代理交接](docs/AGENT_HANDOFF.md)、[路线图](docs/ROADMAP.md)与[文档检查](docs/DOCUMENTATION_REVIEW.md)。[English](README.md)记录相同产品事实。
