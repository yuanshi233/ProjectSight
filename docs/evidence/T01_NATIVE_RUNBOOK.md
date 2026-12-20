# T01 原生验收取证

- **用途:** 在规定环境采集最终版本的原始证据
- **范围:** T01 BOOT-01/02、FS-BOOT、IGN-03、GATE-01；不替代签收
- **状态:** 可执行取证步骤；未声称正式测试通过
- **相关文档:** [T01 §15–17](../tasks/T01-engineering-bootstrap.md#15-测试计划)、[门禁矩阵](../QUALITY_GATES.md#t01-gate-01-必跑矩阵)、[文件观测契约](../SECURITY_MODEL.md#文件访问观测证据)
- **同步更新:** [T01](../tasks/T01-engineering-bootstrap.md)、[桌面构建](../../apps/desktop/README.md)

## 固定版本

使用 Python 3.11+ 和 Git，用一份新的干净检出，切到待验收的完整 SHA（PR 更新后重新取证）。在仓库外创建受控证据目录，保留当前 SHA、`git status --porcelain=v1`、依赖锁摘要、OS 与构建号、架构、文件系统、机器是裸机还是 VM、权限和工具版本。用隔离测试机执行，不把私有系统 I/O 跟踪公开，也不采集真实项目或凭据。Win11 25H2 另登记可用性、权限和补齐责任，不用来代验 26H2。

## BOOT-01：两个平台各运行一次

在 Windows 11 26H2 x64 的 Visual Studio x64 Developer PowerShell 中（本地 NTFS；已安装固定工具链和 WebView2）：

```powershell
$sha = (git rev-parse HEAD).Trim()
$out = Join-Path $HOME "ProjectSight-evidence\$sha-win26-boot"
py -B scripts/capture_t01_boot.py desktop-build $sha $out
if ($LASTEXITCODE -ne 0) { throw 'BOOT-01 build evidence unavailable' }
& "$out\target\debug\projectsight-desktop.exe"
```

在 Ubuntu 24.04 x64 裸机或 VM 的本地图形会话（[桌面依赖](../../apps/desktop/README.md)已安装，FS 夹具使用本地 ext4）：

```bash
sha=$(git rev-parse HEAD)
out="$HOME/ProjectSight-evidence/$sha-ubuntu-desktop"
python3 -B scripts/capture_t01_boot.py desktop-build "$sha" "$out" &&
  "$out/target/debug/projectsight-desktop" >"$out/gui.log" 2>&1
```

`boot.json` 保存构建命令、平台、锁、日志和可执行字节摘要。必须另外记录实际启动时间、进程、同摘要可执行路径、WebView 版本、截图或可访问性树及关闭退出情况。应确实看到「T01 桌面工程骨架（非产品版本）」。编译成功、空窗口或进程存在不证明加载成功；已启动却未渲染或异常退出为 `FAIL`。脚本拒绝不匹配的平台，`--development` 永远只产生开发预检。

## BOOT-02：无 GUI Ubuntu 24.04

在独立的无 GUI Ubuntu 24.04 x64 主机中重新干净检出；只配 Rust、C 编译器、Python、Git 和系统基础工具，不安装 Node、WebView 或桌面。保留真实软件包清单及可达图：

```bash
sha=$(git rev-parse HEAD)
python3 -B scripts/capture_t01_boot.py headless "$sha" "$HOME/ProjectSight-evidence/$sha-ubuntu-cli"
```

应获得独立 `--locked -p projectsight-cli` 构建、无 Tauri/WebView 可达依赖、无动态 GUI 库和 CLI 打印 SQLite 版本的记录。桌面机器临时取消 `DISPLAY` 不是无 GUI 环境。

## FS-BOOT 与 IGN-03

按 [Windows 夹具](../../tests/fs-boot/windows/README.md)和 [Linux 夹具](../../tests/fs-boot/linux/README.md)运行。原始跟踪必须覆盖从进程起始到相关 I/O 结束，保留观测器版本、会话/用例/PID、子进程、起止、事件类型、对象身份、丢失或过滤记录。先用**同一被测读取路径**实证成功打开和实际读取，再用相同配置对每个负例分别判断哨兵未打开、未读取；夹具自检、失败的打开请求、空日志都不够。对任何没有匹配正向记录或对象身份的负例，不给 `PASS`。

当前 [IGN-03 入口](../../tests/ign-03/README.md)在原生 Ubuntu 24.04 x64 / ext4 完成此项。只对自建夹具运行，记录限定读取、BOM/非 ASCII、末条规则、部分失败和边界结果；归档编译用例生成的原始耗时、独立峰值 RSS、受限路径、工具和锁版本。不得把直接 `File::open` 或仅读测试数据的回归当成授权根的读取证据。

## GATE-01 和移交

按 [GATE-01 矩阵](../QUALITY_GATES.md#t01-gate-01-必跑矩阵)而非 CI 行数运行必需实例。使用[分平台采集命令](../../scripts/run_t01_gate.md)保留逐项命令与原始输出；合并证据索引前核对版本、环境与日志摘要。分别归档本地执行、CI 配置与汇总拒绝用例、远端工作流和远端保护；产品冒烟成功不等于 GATE-01。没有实际运行、没有独立观察或没有人工审查时明确记录缺项，不能代签。让真实非作者对同一 SHA 审查，提交给所有者独立签收；不要解锁 T02。
