# ProjectSight 0.1.0 Preview

- **用途:** 记录内部预览的实际能力和限制
- **范围:** Windows CLI 和桌面扫描、JSON 报告与预览历史
- **状态:** 开发预览；T01–T12 待正式验收，公开发行待授权
- **相关文档:** [快速开始](README.md)、[安全边界](docs/SECURITY_MODEL.md)
- **同步更新:** [README.zh-CN.md](README.zh-CN.md)、[变更记录](docs/CHANGELOG.md)

## 已实现

- Windows NTFS 逐级目录句柄扫描；`OBJ_DONT_REPARSE`、重解析点拒绝、文件类型和前后身份检查。
- 文件/目录/字节/扩展名统计，UTF-8/UTF-16 文本物理行统计，过长行 Finding。
- 永久保护敏感条目、默认生成目录剪枝、内存 `.gitignore` 匹配；失败目录不降低规则继续扫描。
- 文件数、累计读取、单文件、文本、深度和 Finding 预算；不完整结果保留错误并返回非零。
- 文本摘要、稳定版本化 JSON、显式输出路径且拒绝覆盖；输出目标排除出扫描。
- `store::save_scan_report` 是显式调用的隔离 SQLite 实验，事务追加且保留历史。相对数据库路径按本地文件名打开，带目录后缀的路径会被拒绝。SQLite 确认提交后，关闭连接的错误不会把已保存的报告标为失败。较新版本的数据库会被拒绝并保留原数据。CLI 默认不写数据库。

## 限制与未验收范围

- 仅 Windows x64/NTFS 开发预览。Linux/macOS 当前明确拒绝；Windows 11 26H2 和 Ubuntu 24.04 正式原生证据仍为 NOT TESTED。
- 桌面开发预览支持选择目录、实时计数、取消、查看结果、读取 SQLite 历史和导出 JSON。完全重复、历史对比、AI 与 PDF/SARIF 尚未接入。
- T01 仍 BLOCKED，T02–T12 均未正式验收。
- 可写目录不是原子快照；身份和变更时间检查不能证明所有并发修改场景。原始 ETW/strace 根外观察未在本轮实施。
- 仅显式选择的项目根被扫描；网络路径、设备路径、ADS、非 Unicode 路径和重解析对象拒绝。
- 预览退出码和 schema `projectsight.scan.preview.v1` 不冻结 AC-P01–AC-P05 或正式 CLI/数据契约。
- 项目许可证、版权主体和公开发布授权仍为 Pending；预览包不得视为授权公开发行。

## 构建与运行

```powershell
cargo +1.95.0 build --locked --release -p projectsight-cli
target\release\projectsight.exe scan "D:\Projects\Example" --output "D:\Reports\example.json"
```

报告父目录必须存在，目标不能已存在。`--json` 将报告写 stdout；`--output` 写指定文件。完整扫描返回 0，不完整报告返回 1，输入错误返回 2，运行或输出失败返回 3。

`--max-depth` 以根目录为 0，扫描指定深度内的目录及其直属文件。发现超限且未被排除的子目录时，报告标记为不完整。

`--max-bytes` 在读取前预留源码和忽略规则的字节数。报告的源码字节统计只包含已通过读取与身份核验的文件。达到 Finding 数量上限后，无新增 Finding 的文件仍计入行统计。

Finding、错误位置和跳过说明使用项目相对路径，路径分隔符为 `/`。无效的 `.gitignore` 规则只报告位置，不附规则原文。最多保留各 1,024 条错误和跳过明细，两类明细的文本合计最多 512 KiB。报告保留总计数，并说明省略数量。Finding 路径合计超过 8 MiB 时，当前文件的行统计和 Finding 不发布，扫描标记为不完整。

## 证据

交付包的 `evidence/` 包含实际命令日志、自扫描 JSON、校验摘要和版本输出。它们不代表人工审批或原生平台签收。工作区外部证据位于 `D:\demo\ProjectSight-mvp-worktrees\evidence\`。包内未包含 LICENSE，因为 PD-01 尚未裁决。
