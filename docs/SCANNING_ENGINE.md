# 扫描引擎规范

- **用途:** 定义范围、编码、文件事实和覆盖
- **范围:** P0 扫描；P1 增量
- **状态:** Confirmed 设计；0.1.0 Preview 已提供 Windows NTFS 与 Linux ext4 受限句柄开发预览，未正式验收 T03
- **相关文档:** [文件安全](SECURITY_MODEL.md)、[ignore](GITIGNORE_SPEC.md)
- **同步更新:** [预算](PERFORMANCE_BUDGETS.md)、[T03](tasks/T03-scanning-and-exact-duplicates.md)

## 范围与顺序

Core 自己受限枚举和读取，ignore crate 只接收内存规则。普通点名与 Windows Hidden 条目不排除。顺序固定：安全/永久与敏感保护 → 显式排除 → 可覆盖的默认目录排除 → 层级 `.gitignore` → include。`.git`（含文件）、应用自用数据和显式输出目标永久排除。默认排除 `node_modules`、`target`、`dist`、`build`、`.venv`、`vendor`，可信生效配置可覆盖该列表。`.git` 在所有分析模式中不作为源码候选；P1 Git 用例另行读取根内必要元数据，不跟随外置 gitdir。

ASCII 大小写不敏感保护 `.env`、`.env.*`、`.envrc`、`.npmrc`、`.pypirc`、`.netrc`、`.ssh/`、`.aws/`、`.gnupg/`；内容不打开、不哈希、不预览，只汇总原因。`.env.example/.env.sample/.env.template` 是明确模板例外，仍检查内容、脱敏。P0 不提供绕过保护开关。项目 TOML 和 ignore 不能扩大可信边界。

文件必须符合至少一个 include 才能成为候选；目录不因自身未匹配 include 而剪枝。P0 不实现 glob 前缀剪枝，允许遍历通过安全和排除检查的祖先，直到深层目标；include 不能恢复任何已剪枝目录。未匹配文件不因遍历成为分析候选，发现条目与规则读取仍计预算。

## 编码与行数

读前缀先补足至 4 字节或 EOF，再按 UTF-32LE `FF FE 00 00` / UTF-32BE `00 00 FE FF` → UTF-8 `EF BB BF` → UTF-16LE `FF FE` / UTF-16BE `FE FF` 判断。UTF-32 明确 `unsupported_encoding`，不误判 UTF-16 或二进制；支持的 BOM 剥离后严格解码，非法序列为 `invalid_encoding`。无 BOM 时先根据已知二进制签名、NUL/非文本控制字节判 binary，否则严格 UTF-8；不猜代码页，不有损替换。UTF-16 原始 NUL 不是 binary 证据，解码后非文本控制字符才按 binary。精确签名/控制字符集合尚待 T03 固化并用夹具审查，不可借此扩大文本读取。

分类、编码、语言候选与分析状态分别记录。binary 不文本分析，默认不去重，可显式开限额内仅哈希；文本过 2 MiB 不做文本规则/行数，过 8 MiB 不哈希。摘要/完全重复使用原始字节，BOM/换行差异不是完全重复。无能力得出的行数为 null。

物理行：CRLF 为 1，独立 CR/LF 各 1，最后无终止符的非空余段计 1；末尾终止符不额外添行。空或仅支持 BOM 为 0；`\n` 为 1；`a\r\nb` 与 `a\n\n` 均为 2。空白和注释计入，不称有效代码行数。统计、定位、预览共用映射，行号从 1 起。

## 读取、取消与覆盖

受限句柄同时用于读取和前后身份/变更元数据校验；最多一次稳定性重读，仍不稳定记 `source_changed`，不发布该文件不可靠摘要/行数/重复成员/Finding。单文件缺口与范围外分列；项目累计预算耗尽/取消/超时不发布 Run。P0 每次全量读取，Tokio 协调、有界阻塞池；读取块、遍历和规则批次协作检查取消。

### 0.1.0 开发预览的精确重复实现

`analyze` 与桌面“分析重复文件”只收集已通过受限读取和文本分类的候选。候选按文件大小与原始字节 SHA-256 分桶，每个重复桶以固定代表执行预算内字节复核；复核重新绑定原项目根对象身份，并在读取前预留累计读取预算。候选路径使用独立硬预算，超限或任一复核失败时整个分析失败且不发布部分分组。报告 schema `projectsight.scan.preview.v1` 中的可选 `duplicates` 字段是该预览 schema 的兼容扩展，`duplicate_logical_bytes` 表示同组除固定代表外的逻辑字节和，不表示物理磁盘回收量。

P1 每次重走范围、重验原始内容哈希；mtime/大小只调度，不作缓存真相。缓存键含内容、路径相关上下文、语言/规则/解析器版本和相关配置。删除、重命名、范围变化与 `--full` 不走另一算法；缓存有界且可重建。不把可写目录扫描宣称为原子快照。
