# Windows 原生文件访问开发冒烟

- **用途:** 运行 Windows 受限访问开发探针
- **范围:** T01 合成 NTFS 夹具
- **状态:** 开发冒烟；非正式验收
- **相关文档:** [安全模型](../../../docs/SECURITY_MODEL.md)
- **同步更新:** [T01](../../../docs/tasks/T01-engineering-bootstrap.md)

在本地 NTFS 的无重解析祖先工作树，从 Visual Studio x64 Developer PowerShell 运行：

```powershell
powershell.exe -NoProfile -File tests\fs-boot\windows\run.ps1
```

脚本用 MSVC C17（`/W4 /WX`）和 SDK `ntdll.lib` 构建独立程序；不使用 Cargo、管理员权限或扫描目标。每次在 `windows/.tmp/<GUID>/fixture` 自建夹具；`outside` 是测试根 `root` 的邻接目录，也在夹具内。退出时按已知叶子路径清理，不递归跟随链接。夹具假定运行期间没有外部进程改动；不接受外部路径。

- 盘符映射仅用 `QueryDosDeviceW` 解析为本地 NT 设备名；继续用 `OBJ_DONT_REPARSE` 打开锚点，不回退普通打开。后续从锚定句柄逐级打开单组件，检查 `FileAttributeTagInfo` 后才可能读取普通文件。
- 正常读取校验 7 字节；词法拒绝父跳转、绝对路径和 ADS。根及根内 Junction 的重解析对象被显式拒绝；固定的合成祖先和哨兵路径须由内核返回 `STATUS_REPARSE_POINT_ENCOUNTERED`。文件和目录 symlink 尝试不提权，权限不足明确打印 `NOT TESTED`。
- 替换前后用同内容、同长度的文件；保留旧句柄，在确定的时点替换名字，后续打开的 File ID 不同必须在 `ReadFile` 前拒绝。只验证该身份交接，不宣称消除扫描竞态或提供快照。

**不计作 FS-BOOT 通过。** Windows 10 只支持开发冒烟。探针日志是进程内断言，不是独立系统 I/O 观测，不能用来签署根外哨兵未打开、未读取。Windows 11 26H2 的平台、完整真实重解析夹具、独立观察有效性和其他必要证据仍须按 [安全模型](../../../docs/SECURITY_MODEL.md#原生文件系统验证矩阵)验证；25H2 兼容环境与 Ubuntu 的证据另计。
