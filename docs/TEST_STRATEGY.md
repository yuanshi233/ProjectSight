# 测试工程策略

- **用途:** 统一测试层次、数据与证据
- **范围:** T01–T12 所有模块
- **状态:** Confirmed 策略；计划测试均未运行
- **相关文档:** [质量门禁](QUALITY_GATES.md)、[性能](PERFORMANCE_BUDGETS.md)
- **同步更新:** [任务卡](IMPLEMENTATION_GUIDE.md)、[追溯](TRACEABILITY_MATRIX.md)

| 层 | 责任与执行 |
|---|---|
| Unit | Domain/Config/Scan/Rules/Duplicate/Storage/Report，P1 Parser/依赖/Provider；无真实网络/当前时间，固定 seed 和临时目录 |
| Integration | 真实 Scanner→Analyzer→SQLite→Report、锁、迁移/恢复、导出；OS 对象需实机，mock 只补可控分支 |
| Contract | 命令/退出/JSON、IPC DTO/授权、CLI/Desktop 独立同快照规范化结果，排除仅 ID/时间/耗时 |
| Property | 受限路径、配置、编码、ignore、重复分组和序列化；固定 seed、失败缩减保存回归 |
| Fuzz | T03 纯输入解析边界，T04 报告，P1 清单/Provider；单独固定 nightly，PR 语料回归，夜间 Linux 每目标 5 分钟初始时限，发布候选受影响目标验证 |
| Fault | IO 中断、磁盘满、真实取消/超时/锁、迁移失败、事务内/前/通知前崩溃、导出失败，P1 Provider；用屏障/时钟/子进程，不固定 sleep 证明排序 |
| System | 离线 CLI 和真实 Desktop、安装/升级/恢复、真实 NTFS/链接；UI 单测不代原生窗口 |
| Performance | 固定数据、平台与上一基线，时间/CPU/RSS/IO/预算/并发/P1缓存；原始数据归档 |

## 夹具与回归

数据用固定种子合成，不导入客户仓库或真实秘密；合成敏感标记应动态生成并明确用途，避免真实泄露。语料可控体积、记录来源/许可；外部夹具先审查。权限/重解析测试的准备权限要记录，缺失写 NOT TESTED，不静默 skip 后标通过。损坏库夹具应能证明分类与保留原数据，备份要真恢复。发现 bug 先有能失败的回归证据，再修复验证；黄金文件变化解释业务差异。

## 平台与测试标识

P0 Windows 11 26H2 主验收、25H2 兼容、Ubuntu 24.04 x64；Windows 10 仅开发冒烟。P1 macOS 15+ Intel/Apple Silicon，发行前复核支持。命名层级可采用 UT/IT/CT/FS/DB/UI/PERF/FUZZ；稳定测试需求 ID 与 traceability 映射，实际路径和运行在实现后补，不能把计划测试 ID 称已存在测试。

重要负向集：编码四 BOM、ignore IGN-01–07、[根外未打开且未读取](SECURITY_MODEL.md#文件访问观测证据)（各原生平台先独立验证观测有效性，再分别保存打开与读取观测）、真实 junction/reparse/symlink、对象替换/源变化、累计预算、双进程 BUSY、UI 取消传 Core、发布原子、损坏/迁移恢复、非 TTY/退出码、凭据不进输出。Coverage 只看趋势和高风险缺口，不设单一数字取代验收。
