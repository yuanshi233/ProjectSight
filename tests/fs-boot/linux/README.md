# T01 Linux 受限文件访问探针

- **用途:** 为 Linux FS-BOOT 合成夹具采集独立系统调用原始记录。
- **范围:** T01 最小原生访问实验，不是产品实现或 T03 证据。
- **状态:** 采集入口已实现；独立原生验收未执行。
- **相关文档:** [安全模型](../../../docs/SECURITY_MODEL.md)、[T01](../../../docs/tasks/T01-engineering-bootstrap.md)
- **同步更新:** [安全模型](../../../docs/SECURITY_MODEL.md)

## 执行

从仓库根目录以普通用户、无凭据的干净 shell 执行。要求 C 编译器、`openat2` 内核及头文件、GNU 基础工具、`findmnt` 和本地 ext4 上的 `HOME`；采集另需 Git 和 `strace`。不安装包、不提权、不联网、不接收被扫描项目路径。若 `openat2` 或 ptrace 不可用，不改权限、不回退到普通打开。

```sh
sh tests/fs-boot/linux/run.sh                     # 仅功能冒烟；临时夹具自动清理
sh tests/fs-boot/linux/run.sh --trace-dev         # 例如 WSL2 26.04，保留记录，不得用于签收
sha=$(git rev-parse HEAD)                        # 必须是事先冻结的完整验收 SHA
sh tests/fs-boot/linux/run.sh --trace-native "$sha"
```

`--trace-native` 要求干净的指定提交及字节一致的探针输入、Ubuntu 24.04 x86_64、普通用户、本地块设备 ext4；拒绝 WSL、容器、chroot。核实并另记裸机/VM 与存储来源，自动检测不证明宿主来源。两个 trace 模式均打印并保留私有的 `scratch=…`（位于 ext4 的 `HOME`；源码可来自其他盘）。将整个目录归档到验收树之外，不只抄摘要；失败或中断也保留已取得的原始记录。

## 独立观测与复核

- `environment.log` 记录版本/输入与二进制摘要、OS/内核/FS/权限、构建入口和工具版本。预先创建固定夹具，准备阶段不纳入取证窗口。`objects.log` 保存对照哨兵、正常文件以及四个链接别名的 `st_dev`/`st_ino`；核对每个别名解析到同一哨兵，无第二硬链接。每个窗口后重新核对哨兵身份。
- 每用例新起探针进程、独立目录及 PID trace，`windows.tsv` 保存测试 ID、epoch 起止、退出码、原始文件、同轮 `positive-sentinel` 引用；采集会话取 `run_id` + 用例 ID。`strace -ff -yy -ttt -s 256 -e trace=all -e abbrev='!fstat,newfstatat'` 从执行前开始跟踪探针和后代，记录全部系统调用、FD 路径、实际返回，单独展开 `fstat`/`newfstatat` 便于核对 inode；避免 `-v` 展开 exec 环境。仍应检查原始文件不含非夹具敏感信息，再移交。
- **正向：** `positive-sentinel` 将同一根外哨兵作为对照根内文件临时授权，经与负例相同的受限路径执行 `openat2(...O_RDONLY...) = FD<…>` 及该 FD 的 `read(...)=20`。以原始 trace 的 FD 和 `fstat`/`newfstatat` 的设备号、inode 关联到 `objects.log`（设备号可能以主/次设备号显示）。`positive-in-root` 同样验证平常根内的常规文件。`O_PATH` 和请求权限都不能替代实际读取。
- **负向：** 绝对/父跳转实际指向哨兵；独立覆盖未授权的根、根祖先（锚点以下）、根内目录和目标文件 symlink。同步身份变化在旧句柄仍持有时完成，分别替换普通目标（同内容和长度、异 inode）、把目标换成指向哨兵的 symlink，以及更换父目录但保留目标 inode。无效字节、硬链接、FIFO、目录另列独立窗口。复核时沿 `renameat`/`symlinkat` 与已开句柄确认身份变化，再分别记录哨兵**没有成功打开（包括 `O_PATH`）**和**没有内容读**；不得以字符串搜索无命中代替检查。留意别名、FD 复用/派生、异常访问、子进程及非 `read` 数据路径。仅失败请求不算打开。
- **完整性：** 原始调用要覆盖首条 `execve` 到正常退出，PID/argv 与窗口一致，stderr 无警告，工具退出 0，且无超时、截断、分离、缺失 PID/不明后代、写入错误或不明 FD。ptrace 逐系统调用同步观测，不依赖异步事件缓冲；仍必须人工查看观测是否完整。`object-events` 是基于已知对象路径的定位摘录，空文件不是证据；采集脚本状态 0 不是 FS-BOOT PASS。正控制不足或采集不完整时不签收，有有效反例则记 FAIL。

最后一次内容打开按名称解析；任意并发替换仍可能打开替换对象或激活特殊对象。只在私有、同步变更后静止的夹具中使用；不证明原子快照、可信夹具锚点之上的祖先、跨挂载或产品完整读取路径。FS-BOOT 仍需两平台实跑；本入口不验证 Windows，也不证明 IGN-03。

## Ubuntu BOOT 命令交接

在包含共用 `scripts/capture_t01_boot.py` 的冻结集成提交执行（本目录不实现该脚本）。使用仓库外的新证据目录：

```sh
sha=$(git rev-parse HEAD)  # 事先核对为指定的冻结提交
# BOOT-01：干净 Ubuntu 24.04 x64 图形环境，已准备固定工具链和原生依赖
python3 -B scripts/capture_t01_boot.py desktop-build "$sha" "$HOME/t01-boot01-linux"
"$HOME/t01-boot01-linux/target/debug/projectsight-desktop"
# 按主线方案取真实 WebView 页面、进程与启动时间的独立证据；构建日志不能代替启动。

# BOOT-02：另一台真正无 GUI 的 Ubuntu 24.04 x64 主机或 VM；不只是 unset DISPLAY
python3 -B scripts/capture_t01_boot.py headless "$sha" "$HOME/t01-boot02-linux"
```
