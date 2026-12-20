# T01 本地运行与采证

- **用途:** 运行并归档版本绑定的 T01 本地门禁证据
- **范围:** T01 GATE-01 本地执行，不涵盖独立签收与远端证据
- **状态:** 已提供开发预检与原生采集入口；原生证据待实机运行
- **相关文档:** [质量门禁](../docs/QUALITY_GATES.md)、[T01](../docs/tasks/T01-engineering-bootstrap.md)
- **同步更新:** [质量门禁](../docs/QUALITY_GATES.md)

从被验收提交的项目根运行。工具：Python 3.11+、Git、锁定 Rust/Node/npm、cargo-deny 0.22.3、Gitleaks 8.30.1；桌面构建另需原生工具链及 WebView 依赖。Windows 请使用 MSVC x64 开发者终端。`BASE` 是审定的完整祖先 SHA，`SHA` 是冻结候选的完整 SHA。证据目录必须不存在，且位于全部仓库工作树之外；使用短路径并预留构建空间。

```text
python -B scripts/run_t01_gate.py --version git:<SHA> --base <BASE> --output <证据目录> --preflight
python -B scripts/run_t01_gate_test.py -v
python -B scripts/test_t01_gate_result.py -v
```

运行器在证据目录旁临时检出指定提交，不读起点的未提交/忽略文件，不复用 `target`、Web 产物或 `node_modules`。正式模式要求运行器、汇总器和清单与验收提交一致；批准的外部依赖缓存与固定工具由操作者提供。没有自动安装系统工具、远端操作、发布或签收。

## 正式分平台运行

1. 原生 Ubuntu 24.04 x64：用 `--native --environment-note "<文件系统/权限/工具与原生库来源>"`，重复指定 `--only <实例ID>`，选清单中全部 `local-supported` 和 `TAURI-BUILD.ubuntu`。
2. 原生 Windows 11 26H2 x64：相同 `--version`/`--base`，另建证据目录，`--native --only TAURI-BUILD.windows --environment-note "<NTFS/权限/MSVC/SDK/WebView2 版本及来源>"`。自动在同一检出安装和构建 Web 前置项。
3. 原生无 GUI Ubuntu 24.04 x64：同版本/base，另建目录，`--native --no-gui --only RUST-BUILD.ubuntu-no-gui --environment-note "<文件系统/权限/无GUI环境及原生工具来源>"`。使用独立 Cargo 输出，不安装或调用 Node。
4. 在同一冻结版本执行 `python -B scripts/t01_gate_result.py git:<SHA> <Ubuntu>/index.json <Windows>/index.json <无GUI>/index.json`，留存命令、输出和退出码。独立复核平台、来源、产物、CI 映射及实际结果；本记录不代替 BOOT/FS/IGN、人工签收或远端保护。

`--native` 是操作者对裸机或原生 VM 的声明，不是硬件鉴证。工具核对 OS、架构、版本及已知 CI/hosted、WSL、容器指示；不适用的环境降级为预检。`--no-gui` 同时核对 GUI 会话指示、Node/WebView/显示服务器的软件包和 CLI 动态链接，保留软件包库存。`--preflight --offline` 可诊断；未查公告记 `NOT TESTED`。每次使用新证据目录，不修改原始记录。当前自动汇总只接受 Git 绑定；非 Git 快照仍须按 T01 §17 独立核验，不作为此工具的成功结果。

`run.json` 记录环境、工具、范围及锁摘要；`index.json` 记录选中实例，自动运行的非选中依赖另存 `prerequisites.json`。日志首行是绑定元数据，之后是合并 stdout/stderr 的原始字节；对允许静默成功的命令，保留字节数 `0`，不填伪输出。`exit_code` 是实际退出，未启动为 `null`；预检底层结果记 `observed_status`，预检成功的正式状态仍为 `NOT TESTED`。失败保留 `FAIL`；取消保留实际退出和 `cancelled`。采集器退出 `1` 表示未覆盖并通过全矩阵（含选跑、预检、缺项或失败），`2` 表示调用/采集出错，`130` 表示中断。按验收归档权限留存原始记录，不在备注填入凭据。
