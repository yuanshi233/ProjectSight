# CLI 产品与自动化契约

- **用途:** 统一命令、输出、退出码和兼容
- **范围:** P0 及明确 P1 命令
- **状态:** Confirmed 未来接口；0.1.0 Preview 提供 `scan` 与 `analyze` 开发预览，其余命令未实现，正式契约未冻结
- **相关文档:** [API](API_CONTRACTS.md)、[错误](ERROR_HANDLING.md)
- **同步更新:** [T05](tasks/T05-cli-workflow.md)、[门禁](QUALITY_GATES.md)

```text
P0 projectsight scan|analyze|audit <path> [options]
   projectsight history [--project <path>] [--format text|json]
   projectsight history prune [--project <path>] [--apply <plan-digest>]
   projectsight storage status|compact
   projectsight report <run-id> --format text|json [--output <file>]
   projectsight config show [--project <path>] [--config <file>]
P1 projectsight show <run-id>
   projectsight diff <old-run-id> <new-run-id>
   projectsight doctor
   projectsight ai <run-id> [--file <path> | --finding <id>]
                  (--preview | --approve <request-digest>)
   projectsight config ai
```

P1 增 SARIF/PDF、`--full` 和显式 `--no-ai`；主分析始终默认不调用 AI。`scan`、`analyze`、`audit` 的区别以 [引擎](ANALYSIS_ENGINE.md) 为准，不能各自实现一套扫描。帮助、版本与命令示例须可测试。

0.1.0 开发预览当前只在 Windows/Linux 受限文件系统上提供 `scan` 与 `analyze`；`analyze` 对有界文本候选执行 SHA-256 分桶和固定代表字节复核。它不是 T03/T05 正式签收，也不冻结下方全部选项组合。

| 选项 | 行为 |
|---|---|
| `--format` / `--json` / `--output` | P0 text/json，json 是 format 别名，冲突为参数错误；指定文件后 stdout 不重复正文。P1 PDF 必须文件输出。 |
| `--severity` / `--fail-on` | 前者只过滤显示；后者看整 Run 严重度，不被显示过滤隐藏，默认不因风险失败。 |
| `--include` / `--exclude` / `--config` | Core 解释范围和优先级，include 不恢复剪枝目录；显式 TOML 不解除硬保护。 |
| `--jobs` / `--timeout` / `--require-complete` | 受可信预算、并发上限限制；超时不是取消；完整性门禁检查所选模式的实际缺口。 |
| `--quiet` / `--verbose` / `--no-color` | 不删除结果或致命错误；详细不放宽脱敏；非 TTY 自动关动画/颜色。 |
| `--data-dir` | 同用户共享默认或 CI 独立本地目录，不改源码根。 |

stdout 仅所选结果，stderr 进度/诊断；机器格式失败 stdout 空、stderr 单行机器诊断，不夹动画。输出目标先临时写再不覆盖发布，失败保留原文件与已存 Run。用户显式项目内输出从候选排除；不保证自动建立缺失父目录，精确目标行为在 T05 冻结并测试。

通用机器输出规则和下表保留已确认的独立场景，不规定覆盖门禁、风险阈值和导出错误并存时的导出尝试、退出码或 stdout/stderr 内容，也不建立错误优先级。T05 冻结受影响的契约前，须取得所有者批准的 [AC-P03（Pending）组合矩阵](DOCUMENTATION_REVIEW.md#ac-p03)，并按 [T05 CLI-02](tasks/T05-cli-workflow.md#15-测试计划) 做黑盒验收。任何门禁或输出错误均不得改写已提交 Run 的状态、事实或覆盖记录。

| 退出码 | 意义 |
|---|---|
| 0 | 本次命令成功且未触发门禁 |
| 1 | 分析/输出成功，触发 fail-on 阈值 |
| 2 | 参数/配置错误并给帮助定位 |
| 3 | 运行、busy、预算、超时、存储、导出或 require-complete 缺口 |
| 4 | 用户取消；不是模型失败 |

## 未来使用例

- `projectsight scan .` 生成基础索引；`projectsight analyze . --format json` 本地全分析；`projectsight audit . --severity high` 仅过滤审计显示。
- `projectsight audit . --format json --fail-on high --require-complete --output audit.json` 是供 CI 使用的参数组合示例；两类门禁独立判断，组合时是否尝试导出、两通道内容和退出码仍按 [AC-P03](DOCUMENTATION_REVIEW.md#ac-p03) 待裁决。
- `projectsight history --format json` 查询；`projectsight report <run-id> --format json --output report.json` 导出已发布历史。
- `projectsight history prune` 先预览，再按输出摘要 `--apply`；`projectsight storage status` 看空间，`projectsight storage compact` 明确维护。
- `projectsight config show --project .` 查看来源，`projectsight config show --config custom.toml` 验证显式配置。

Bash/PowerShell 逐项目调用，保存退出码，使用独立 data-dir 避免批任务竞写。P1 的 show/diff/doctor/ai 示例随任务增加真实测试；不把未来示例标为可运行。已发布机器 schema/退出码变更需兼容决策，帮助文字不是机器 API。
