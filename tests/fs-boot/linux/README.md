# T01 Linux 受限文件访问探针

- **Purpose:** Run the Linux restricted-access fixture probe
- **Scope:** Synthetic T01 Linux development fixtures
- **Status:** Development smoke; not acceptance evidence
- **Related:** [Contract](../../../docs/SECURITY_MODEL.md)
- **Update with:** [Contract](../../../docs/SECURITY_MODEL.md)

仅用于开发可行性验证；不是生产实现，不涉及 Scanner/T03，**不是可签收的 FS-BOOT 证据**。约束见 [SECURITY_MODEL](../../../docs/SECURITY_MODEL.md#原生文件系统验证矩阵)。

```sh
sh tests/fs-boot/linux/run.sh
```

要求 Linux、C 编译器、`openat2` 内核和头文件、GNU 基础工具、`findmnt` 及 ext4 上的 `HOME`。不安装依赖、不提权、不联网、不接受项目路径。即使源码位于 WSL 的 `/mnt/d`，可执行文件和私有夹具也只放在 ext4 临时目录，退出时清理。`openat2` 不可用时不回退。

## 用例

- 从自建夹具锚点分别打开选定根的父目录和根；逐级按目录句柄使用 `RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_XDEV`。路径组件仅接受夹具所需的 ASCII 子集，不定义产品路径编码策略。
- 经同一 `O_RDONLY`/`read` 路径读取并核对 `parent/root/sub/data`、`control/root/sub/data` 的内容。后者是选定测试根之外的自建哨兵，只在正向对照中单独授权读取；链接目标均在私有夹具内。
- 拒绝绝对路径、`..`、非法字节，以及选定根、根祖先（锚点以下）、根内目录和目标文件上的真实 symlink；上述链接指向对照树。用 `O_PATH` 获取元数据句柄，并拒绝对多硬链接文件、FIFO 和目录做内容打开。
- 持有已核验句柄，在复验前同步完成替换。覆盖同名普通文件换 inode、同名文件换成指向哨兵的 symlink，以及保留目标 inode 但更换父目录。比较设备号与 inode，在内容打开后、读取前再核验类型和身份。

## 未证明的边界

最后一次内容打开仍按名称解析。在任意并发替换下，可能在打开后检查之前打开替换对象或激活特殊对象。用例在私有、同步变更后静止的夹具中运行，不证明任意竞态安全或原子快照。不验证可信夹具锚点之上的祖先，不构造跨挂载夹具。

探针输出是自检结果，不是负例中哨兵「未打开」与「未读取」的独立证据。签收仍需在 Ubuntu 24.04 x64/本地 ext4 和 Windows 11 26H2 x64/本地 NTFS 分别实测，按安全规范独立归因正向 open/read、覆盖并保存负向观测，再完成审查。WSL2/ext4 开发运行不替代任何平台验收。
