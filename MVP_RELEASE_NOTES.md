# ProjectSight 0.1.0 Preview

- **用途:** 记录公开 0.1.0 预览的能力、限制与验证状态
- **范围:** Windows 桌面与 Windows/Linux CLI/Core 开发预览、JSON 报告、重复分析、预览历史与报告对比
- **状态:** 所有者授权的未签名公开预览；T01–T12 待正式验收，PD-01/PD-02 正式许可与签名决定仍 BLOCKED
- **相关文档:** [快速开始](README.md)、[安全边界](docs/SECURITY_MODEL.md)
- **同步更新:** [README.zh-CN.md](README.zh-CN.md)、[变更记录](docs/CHANGELOG.md)

## 已实现

- Windows NTFS 使用逐级目录句柄、`OBJ_DONT_REPARSE`、重解析点拒绝、文件类型和前后身份检查；Linux ext4 使用 `openat2`、逐组件目录 FD、符号链接/特殊对象拒绝和前后身份检查。两者共用同一个 Scanner。
- 文件/目录/字节/扩展名统计，UTF-8/UTF-16 文本物理行统计，过长行 Finding。
- 永久保护敏感条目、默认生成目录剪枝、内存 `.gitignore` 匹配；失败目录不降低规则继续扫描。
- 文件数、累计读取、单文件、文本、深度和 Finding 预算；不完整结果保留错误并返回非零。
- 精确重复分析对原始文本字节计算 SHA-256，按大小和摘要分桶，并以固定代表在读取预算内复核；重复候选路径有独立硬预算。失败时不发布部分分组，只报告逻辑重复字节，不宣称可回收物理磁盘空间，也不删除文件。
- 文本摘要、稳定版本化 JSON、显式输出路径且拒绝覆盖；输出目标排除出扫描。`analyze` 将经复核的重复分组写入报告的可选 `duplicates` 字段。
- Windows 桌面预览支持目录选择、真实进度、取消、结果详情、重复文件分组、SQLite 历史和同项目报告对比，以及当前报告或历史报告的 JSON 导出。Linux 桌面预览支持选择目录、扫描、重复分析和当前报告导出；Linux 受限 SQLite 历史存储与对比尚未实现。
- 预览 SQLite 使用 schema v2。v1 历史在首次写入前即可读取，写入时原位迁移并补入可为空的不透明项目对象键，不保存项目路径。桌面历史读写经受限 NTFS 父目录句柄、唯一暂存库、实际句柄身份核验、完整性检查和原子发布完成。较新版本的数据库会被拒绝并保留原数据。CLI 默认不写数据库。
- 报告对比仅在两侧属于同一项目、schema/工具/模式一致、完整且覆盖一致时判定新增、持续、解决与严重度变化；不可比时明确返回原因，不把缺失问题误报为已解决。
- Tauri 打包配置已启用：Windows 目标为当前用户 NSIS 安装器且禁止降级，Linux 目标为 deb，`.github/workflows/product-bootstrap.yml` 加入对应构建步骤。当前交付验证限于未签名 Windows 10 预览构建。

## 限制与未验收范围

- Windows 11 26H2/NTFS 和 Ubuntu 24.04/ext4 的正式原生证据仍为 NOT TESTED。本轮 Windows 10 x64 与 Ubuntu 26.04 WSL2 仅作开发验证，不能计为规定平台签收。
- Linux 桌面预览尚未在 Ubuntu 24.04 图形会话验收，受限 SQLite 历史和报告对比仍仅支持 Windows；Ubuntu deb 仅在 CI 配置中定义，本 Windows 工作区没有原生构建或安装证据。macOS 仍未支持。
- T01 仍 BLOCKED，T02–T12 均未正式验收。
- 可写目录不是原子快照；身份和变更时间检查不能证明所有并发修改场景。原始 ETW/strace 根外观察未在本轮实施。
- 仅显式选择的项目根被扫描；网络路径、设备路径、ADS、非 Unicode 路径和重解析对象拒绝。
- AI、PDF、SARIF 与正式增量分析未接入。
- 预览退出码和报告 schema `projectsight.scan.preview.v1` 不冻结 AC-P01–AC-P05 或正式 CLI/数据契约；新增的 `duplicates` 是该预览 schema 的可选兼容扩展。SQLite schema v2 是桌面预览内部存储版本，不等同 T02 正式数据库契约。
- 经项目所有者明确授权，[`v0.1.0-preview`](https://github.com/yuanshi233/ProjectSight/releases/tag/v0.1.0-preview) 以未签名 GitHub Pre-release 和公开仓库形式提供。产物没有正式签名身份、第一方许可证或版权主体结论，不是稳定发行版或正式候选。公开可见性不授予 ProjectSight 源码复用权，PD-01/PD-02 正式决定仍为 BLOCKED。GitHub Private Vulnerability Reporting 已启用，但不承诺响应时限。

## 构建与运行

```powershell
cargo +1.95.0 build --locked --release -p projectsight-cli
target\release\projectsight.exe scan "D:\Projects\Example" --output "D:\Reports\example.json"
target\release\projectsight.exe analyze "D:\Projects\Example" --format json --output "D:\Reports\duplicates.json"
```

报告父目录必须存在，目标不能已存在。`--json` 将报告写 stdout；`--output` 写指定文件。完整扫描返回 0，不完整报告返回 1，输入错误返回 2，运行或输出失败返回 3。

Windows 预览安装包在 `apps/desktop` 执行 `npm run build` 后运行 `npm run tauri -- build --bundles nsis` 生成。安装包只可安装在当前用户目录，不能作为已签名的稳定版；验证时需另行记录安装、GUI 启动、重复分析、历史对比、卸载及数据保留结果。

`--max-depth` 以根目录为 0，扫描指定深度内的目录及其直属文件。发现超限且未被排除的子目录时，报告标记为不完整。

`--max-bytes` 在读取前预留源码和忽略规则的字节数。报告的源码字节统计只包含已通过读取与身份核验的文件。达到 Finding 数量上限后，无新增 Finding 的文件仍计入行统计。

Finding、错误位置和跳过说明使用项目相对路径。Windows 分隔符写为 `/`，Linux 保留合法的反斜杠文件名，避免把单个文件误解为目录。无效的 `.gitignore` 规则只报告位置，不附规则原文。最多保留各 1,024 条错误和跳过明细，两类明细的文本合计最多 512 KiB。报告保留总计数，并说明省略数量。Finding 路径合计超过 8 MiB 时，当前文件的行统计和 Finding 不发布，扫描标记为不完整。

## 证据

开发验证记录见 [PREVIEW_VERIFICATION.md](docs/evidence/PREVIEW_VERIFICATION.md)。本轮实际命令日志、UIA 文本记录、导出报告与最终产物位于被忽略的 `target/desktop-preview-verification/`；最终安装包与 CLI 压缩包位于 `target/desktop-preview-verification/final-artifacts/`，同目录提供 `SHA256SUMS.txt` 和 `THIRD_PARTY_NOTICES.txt`，后者也随 GitHub Release 附件提供。这些证据只证明 Windows 10 开发验证与 WSL Ubuntu 26.04.1 开发检查，不代表非作者人工审批、Windows 11/Ubuntu 24.04 原生签收或正式发行签收。仓库未包含第一方 `LICENSE`，因为 PD-01 尚未裁决。
