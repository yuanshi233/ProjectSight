# Windows FS-BOOT：合成夹具与独立取证

- **用途:** 记录开发冒烟和独立 ETW 取证步骤。
- **范围:** T01 开发探针与 Windows 取证；不运行或实现生产 Scanner。
- **状态:** 开发冒烟可运行；Win11 26H2 独立取证流程尚未实跑。
- **相关文档:** [安全模型](../../../docs/SECURITY_MODEL.md#原生文件系统验证矩阵)、[T01 签收](../../../docs/tasks/T01-engineering-bootstrap.md#17-验收证据)。
- **同步更新:** [桌面入口](../../../apps/desktop/README.md)。

## 开发冒烟

在本地 NTFS、无重解析祖先的工作树，用**非提升**的 Visual Studio x64 Developer PowerShell 运行：

    powershell.exe -NoProfile -File tests/fs-boot/windows/run.ps1

MSVC C17 /W4 /WX + SDK ntdll.lib；只用 .tmp/<GUID>/fixture 内新建的合成对象，不接收扫描路径。请勿并发修改夹具。退出仅移除已知叶子，不递归跟随链接。首次 symlink 创建被权限拒绝时，开发模式仅运行 Junction 和等长替换，symlink 记 NOT TESTED；正式模式不会降级。Windows 10 结果不计入签收。

## FS-BOOT · Windows 11 26H2 x64 / 本地 NTFS

**前置：** 干净冻结提交，专用裸机或原生 VM，短路径的本地固定 NTFS，环境已按管理员批准具备创建合成 symlink 的权限。探针不提升、不改策略；观察员使用单独获授权的 ETW 终端。若无法创建真实 symlink 或没有采集权限，停止，不使用替代物。Windows 11 25H2 只另登记可用性/权限/缺项。ETL 是系统级记录，只在无私有活动的隔离环境短时采集；原始数据限制访问，不提交、不外发。

### 1. 运行与采集：一个会话覆盖两个阶段

指定一个验收树之外的新建受控证据目录，两终端的 $evidence 使用同一路径。记录 OS 版本/完整 build、架构、裸机或 VM、NTFS、探针与观察员完整性级别、xperf/WPA 版本/可执行文件路径、MSVC/SDK、UTC、冻结 SHA。预先固定 FS-BOOT/windows/positive 和 FS-BOOT/windows/negative；脚本打印的 GUID 是运行 ID，单独登记会话 ID（可用 <运行 GUID>-ETW）。

**探针终端**（子进程 stdout/stderr 和退出状态在 transcript 内）：

    Start-Transcript -Path (Join-Path $evidence 'fixture.log')
    powershell.exe -NoProfile -File tests/fs-boot/windows/run.ps1 -Observe
    Write-Host "runner-exit=$LASTEXITCODE"
    Stop-Transcript

脚本先设置 Junction/symlink，清点哨兵身份，然后等待启动确认。正/负阶段是同一 probe.exe、同一夹具、同一哨兵、不同进程实例。正向显式授权 outside/sub，从原生检查路径对**同一个 7 字节哨兵**分别执行单组件读取及固定多组件读取；不是让 PowerShell、观察员或替代程序读取。负向只授权 root：正常文件读取、词法拒绝；分别验证根、根祖先、根内组件的 Junction 和目录 symlink，以及文件 symlink；持有旧句柄，在同步屏障处替换同名等长对象，读前拒绝不同 File ID，再将指向哨兵的 symlink 按链接对象自身换入并拒绝。旧句柄直到断言完毕才关闭。固定多组件入口仅用于隔离夹具的内核重解析测试，不是生产路径接口。所有受测打开仍带 OBJ_DONT_REPARSE，不回退普通打开。

**观察员终端**（带 Windows Performance Toolkit 的授权独立 PowerShell）：

    $raw = Join-Path $evidence 'kernel.etl'
    if (Test-Path -LiteralPath $raw) { throw 'Use a fresh evidence directory' }
    Start-Transcript -Path (Join-Path $evidence 'observer.log')
    (Get-Item (Get-Command xperf.exe).Source).VersionInfo | Select-Object FileName,FileVersion
    whoami /groups | Select-String 'S-1-16-'
    xperf.exe -providers kf
    xperf.exe -loggers

确认命令成功、所需 flags 可用、没有现有 NT Kernel Logger，否则停止；不停止或重配其他会话。只在探针第一个提示处启动：

    [DateTime]::UtcNow.ToString('o')
    xperf.exe -on PROC_THREAD+LOADER+DISK_IO+FILENAME+FILE_IO+FILE_IO_INIT -filemode Sequential -buffersize 256 -minbuffers 64 -maxbuffers 256 -f $raw
    if ($LASTEXITCODE -ne 0) { throw 'ETW start failed; do not release the probe' }
    xperf.exe -loggers
    [DateTime]::UtcNow.ToString('o')

核对 live logger 是本次 kernel.etl，flags/文件模式覆盖进程、线程、镜像、名称、Create/Read/Cleanup/Close 和 OpEnd，无 PID、路径或事件采样/丢弃过滤。仅此时在第一个提示输入运行 GUID。等到**第二个**提示（两个进程均退出，探针使用同步 I/O，无子进程），记录 live logger 和时间（丢失统计随后从原始 ETL 提取），再停止自己启动的会话，不合并或 relog 原始 ETL：

    [DateTime]::UtcNow.ToString('o')
    xperf.exe -loggers
    xperf.exe -stop 'NT Kernel Logger'
    if ($LASTEXITCODE -ne 0) { throw 'ETW stop failed; invalidate the evidence' }
    [DateTime]::UtcNow.ToString('o')
    xperf.exe -loggers
    Stop-Transcript

确认会话已停止且原始 ETL 保留，再在第二个提示输入同一 GUID，让脚本复核哨兵卷序列号、128 位 File ID、唯一硬链接与 DOS/GUID/NT 规范路径均未变。中断时只停止已确认属于本次的会话，并把此次证据作废。输入回执本身不是采集证明。

### 2. 完整性与事件判定（人工复核，不自动授予 PASS）

从 x64 Developer PowerShell（$repo 指向冻结工作树）执行以下命令，逐条保存输出及退出状态，有非零即停止：

    Set-Location -LiteralPath $evidence
    cl.exe /nologo /TC /std:c17 /W4 /WX (Join-Path $repo 'tests/fs-boot/windows/trace-health.c') /Fe:trace-health.exe /link advapi32.lib
    ./trace-health.exe ./kernel.etl > health.txt
    Get-FileHash -LiteralPath ./kernel.etl -Algorithm SHA256
    xperf.exe -merge ./kernel.etl ./analysis.etl
    xperf.exe -i ./analysis.etl -o stats.txt -a tracestats -timespan actual -detail -timezone utc
    xperf.exe -i ./analysis.etl -o events.csv -a dumper -add_rawdata
    Get-FileHash -LiteralPath ./kernel.etl,./analysis.etl -Algorithm SHA256

- **完整性：** trace-health 用 ETW API 遍历原 ETL，要求 x64 kernel trace、有事件和缓冲区、起止有效、顺序文件（无环绕/追加/轮转/纯内存、无最大文件限额）、事件和缓冲丢失均为 0。再核对 live/归档统计、实际处理与写入的缓冲计数、解码告警和启用类型；计数不能解释时停止；不忽略丢失或时间倒序，不只保存可见事件。权限不足、溢出、截断、过滤遗漏、磁盘/解码/时间异常、未确认配置或两阶段任一缺失时，**不能证明没有 I/O**。health 退出 0 不证明覆盖范围。
- **实例与时点：** WPA 或完整 dump 中以 ETW 的 Process/Thread Start/End、父子关系、镜像路径及时间绑定两个实例；核对探针日志的映像摘要、命令和 UTC。不能只按进程名/裸 PID。确认无后代；其他线程或系统上下文代发/完成的 I/O 必须可归因并覆盖至完成，否则阻断。用事件的 TTID 关联发起线程，不能用 OpEnd 所在的完成线程代替。保留进程启动前至两者退出且相关 I/O 完成后的窗口；按负向 case/同步屏障登记时点。整个窗口都须检查，不只看 case 附近。
- **对象与路径：** 从全部相关 Create/Read 开始，不只搜索入口字符串。Create 的 OpenPath 可能仍是别名；用同一打开生命周期的 FileObject、FileKey、名称事件和 Cleanup/Close 关联到最终对象，并与清点的卷和规范 DOS、卷 GUID、NT/卷相对路径核对。审查所有 Junction、symlink 入口和迁入的 mutable.txt；考虑短名、数据流、大小写及地址/名字复用。唯一硬链接、专用目录和哨兵未改名/替换是映射到 File ID 的前提，**ETW 指针不是 NTFS File ID**。无法消解的相关对象或第三方夹具改动须阻断。成功打开链接对象查 tag 不等于打开哨兵，两者必须可区分。
- **正向分别证明打开和读取：** 为两条路径各保留 Create (64) 与对应 OpEnd (76) 的 IrpPtr、状态、时间和哨兵对象映射，证明成功打开。再记录对同次对象的 Read (67) 与独立 OpEnd，按请求到完成的生命周期消除 IRP 复用，要求成功且实际返回 ExtraInfo=7。IoSize 是请求量，不是实际字节；缓存命中仍需文件级完成，不能用块设备事件代替。不能解码/配对完成或对象时停止，不用探针日志补证。
- **负向分别判定未打开、未读取：** 引用同会话两个正向证据。保存正常根内读取和旧身份读取的独立 open/read，核对负向实例仍可观测；标签/拒绝和替换为不同 File ID 的探针日志仅用于定位；另外在 identity-regular-barrier 后核对等长替换对象未被读取（重新打开用于核验身份是预期行为）。逐用例记录对哨兵的成功打开数与成功且实际返回内容的读取数，并覆盖负向进程整个窗口。有效证据中任一项非零即该项 FAIL，即使另一项或探针退出状态不同。失败的请求或中间 STATUS_REPARSE 不算成功；未配对或归属不明不能当零。两项分别为零且采集、夹具和窗口均满足，才可提交 Windows FS-BOOT 复核；未运行的写 NOT TESTED，必需证据缺口阻断签收。

只在采集机从原始 ETL 派生 analysis.etl，原件不能覆盖，比较前后摘要。归档冻结 SHA、环境/权限、运行和采集 ID、命令/退出状态、两份 transcript、原 ETL 与带元数据的分析副本、统计与完整 dump、逐例事件索引和判定（时间、PID/TID、IRP、对象键/路径、完成状态/实际读量/文件身份）及产物 SHA-256。参考 Microsoft Learn：[xperf start](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/start)、[FileIo Create](https://learn.microsoft.com/en-us/windows/win32/etw/fileio-create)、[Read/Write](https://learn.microsoft.com/windows/win32/etw/fileio-readwrite)、[OperationEnd](https://learn.microsoft.com/windows/win32/etw/fileio-opend)、[ETL header](https://learn.microsoft.com/windows/win32/etw/trace-logfile-header)。

## BOOT-01 · Windows 证据另计

在同一冻结版本的干净 Win11 26H2 x64 环境，按[桌面构建入口](../../../apps/desktop/README.md#本地命令)重做锁定 npm 安装、Web build 和 cargo +1.95.0 build --locked -p projectsight-desktop，用 cargo +1.95.0 run --locked -p projectsight-desktop 实际启动并确认嵌入 React 页。保存 SHA/lock 摘要、命令/原始输出与状态、MSVC/SDK/WebView2/Node/npm/Rust 版本、exe 摘要及实际渲染证据（如 UI Automation 读到页面独有可见文本）。只构建或只有进程存在不算启动通过；Windows 10 冒烟不代替正式原生环境。
