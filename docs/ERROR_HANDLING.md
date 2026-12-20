# 错误与覆盖语义

- **用途:** 定义错误传播与结果可见性
- **范围:** Core、CLI、Desktop、P1 Provider
- **状态:** Confirmed 行为；错误文本不作为机器契约
- **相关文档:** [接口](API_CONTRACTS.md)、[CLI](CLI_SPEC.md)
- **同步更新:** [测试](TEST_STRATEGY.md)、[存储](DATA_MODEL.md)

| 类别 / 稳定码 | 行为 |
|---|---|
| `invalid_input`、`invalid_config` | 入场校验失败；指出字段及安全来源，不回显秘密。CLI 参数/配置为 2。 |
| `not_found`、`permission_denied`、`io` | 区分根或 Run 无效与逐文件不可读。局部缺口计覆盖；不能安全继续的运行失败，CLI 3。 |
| `busy` | 第二个写入者立即拒绝，不排队、不创建 Run；读历史仍可用；CLI 3。 |
| `resource_limit`、`timeout`、`storage_limit`、`storage` | 分别为累计预算、时间、容量与存储错误。失败不露暂存；CLI 3，不混风险退出码。 |
| `source_changed`、`invalid_encoding`、`unsupported_encoding` | 文件级机器原因，按规范跳过/剪枝，未得物理行数为 null。重新分析或可修复后重试。 |
| `cancelled`、`too_late` | 用户取消终态 CLI 4；`too_late` 只表示发布已取得裁决权，不是分析失败。 |
| P1 `provider`、`unsupported_capability` | 单独 AI 请求失败或能力不足，保留本地 Run，不改确定性结论。 |

错误 DTO 含稳定码、安全消息、可重试标志；另有不含隐私的阶段/预算上下文。日志不直接转储底层错误、源码、凭据、私有请求或敏感路径。外部失败不能用无说明 `unwrap`/`panic` 或吞错处理；内部不变量缺陷与用户错误分开报告。

覆盖区别：明确策略排除是范围外；超单文件上限、编码不支持、读取失败、变化或规则目录剪枝造成覆盖缺口；累计越界/总超时/取消不发布。有效完整事务可发布带明确覆盖缺口的 Run，`--require-complete` 触发 CLI 3，不把已提交状态重写为失败。退出 1 专指成功输出且命中阈值。导出失败保留本地成功 Run、旧文件和错误类别。
