# Core 与 IPC 接口契约

- **用途:** 定义调用、所有权、状态与可见性
- **范围:** CLI/Desktop 共用用例；P0 及标注 P1
- **状态:** Confirmed 语义；精确 Rust 类型与 wire 字段未冻结
- **相关文档:** [模块](MODULE_DESIGN.md)、[错误](ERROR_HANDLING.md)
- **同步更新:** [CLI](CLI_SPEC.md)、[Desktop](DESKTOP_SPEC.md)、[模型](DATA_MODEL.md)

| 用例 | 输入 → 输出 / 拒绝 |
|---|---|
| `open_project` / `list_projects` / `remove_project` | 授权根或 ProjectId → 项目或列表；删除需确认，只影响应用数据 |
| `resolve_config` / `start_analysis` | ProjectId、模式、显式选项 → 生效配置与来源，或 JobId + RunId；第二个写者 `busy`、无 Run |
| `get_job` / `subscribe_job` / `cancel_job` | 当前进程 JobId → 快照、有序阶段事件或接受/已终止/`too_late`；外进程只能读 Run，不可取消 |
| `list_runs` / `get_run` / `list_files` / `list_findings` | Project/Run 标识、稳定游标、过滤 → 状态/页。未发布 Run 不可读事实 |
| `read_file_excerpt` | 已发布 Project/Run/File 及有界行范围 → 受限读取片段；核对摘要，变化不按旧行号定位，禁任意绝对路径 |
| `export_run` | 发布 Run、格式、授权目标 → 完整输出或失败，不回写 Run |
| `storage_status` / `plan_prune` / `apply_prune` / `compact_storage` | 数据目录、留存规则、确认摘要 → 用量、删除预览或受控维护；摘要变化重新确认 |
| P1 `diff_runs` / `prepare_ai` / `execute_ai` | 同项目 Run 对或授权范围、模型配置、预览摘要 → 差异 / 发送预览 / 独立 Insight |

配置低到高：内置 → 全局 TOML → 项目根 `projectsight.toml` → 应用内项目覆盖 → 显式 `--config` → 本次选项；`version = 1`，标量覆盖，列表整层替换，同一 CLI 层重复 `--exclude` 累加。项目配置不能提高用户可信预算或修改硬保护、删留、端点/密钥/授权。字段未知、非法值的精确契约由 T02 在共享验证与两端帮助中确定，安全必需行为不可自行放宽。分析使用的配置和 ignore 的实际读取计累计扫描 I/O；已确认的配置归账只覆盖用于分析的读取。项目配置与 Scanner 共用受限根能力。[AC-P01（Pending）](DOCUMENTATION_REVIEW.md#配置读取与预算起点) 保留独立 `resolve_config` 的限额与时序、`start_analysis` 中取写锁、预算建账、读/验配置及创建 Run 的精确时序，以及配置变化时的重读、错误与 Run 可见性；不得从这里推断这些行为已获批准。

## 任务与裁决

入场后 `accepted → running → publishing → succeeded`；发布前可转 `failed` / `cancelled`，发布失败为 `failed`。事件含 JobId、阶段、递增序号与可用计数；发现总数未知，不伪造百分比；丢事件以快照恢复，以 SQLite 状态为终态。取消经 Rust Core 同一 token；已运行阻塞工作协作收尾，锁到真正停止才释放。最终状态门内检查取消和截止时间，再选择发布：取消先到不发布，发布先到返回 `too_late`，事务结果才决定是否成功。提交后通知丢失可由新连接取真相。取消、总截止与全局资源限制在同一裁决点同时出现的优先级仍见 [AC-P02（Pending）](DOCUMENTATION_REVIEW.md#任务竞争与命令结果)，不从叙述顺序推断；不改变已确认的发布裁决。`export_run` 不回写已提交的 Run；CLI 组合行为见同节 AC-P03。

## 序列化与兼容

Rust DTO 单一来源，`ts-rs` 生成 TS；CI 重生成比对。字符串 ID、UTF-8 相对路径、RFC 3339 时间，超过 JS 安全整数用十进制字符串；枚举和错误码稳定。Tauri `invoke` 请求、按任务 `Channel` 推送；不允许通用文件/SQL/命令调用。外部 JSON / SARIF 使用独立版本，不与 IPC DTO 绑定。未冻结的字段、分页 token 编码和输出 schema 由所负责任务生成真实契约夹具；破坏已发布兼容前需 ADR 与迁移方案。

## 本地诊断字段

Core 的结构化 tracing span 记录 JobId、RunId、项目内部标识、阶段、起止时间、处理/跳过数量、错误类别和预算使用。T03/T04 增加读取量、规则编译、覆盖与导出事件；不直接序列化底层异常、环境变量、任意路径、源代码、凭据或 AI prompt。T07 只按允许清单组装本地诊断，先预览再确认导出；T12 `doctor` 复用，不静默联网。日志成功不代表任务成功，最终状态仍以发布事务为准。
