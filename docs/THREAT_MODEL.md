# 威胁模型

- **用途:** 关联信任边界、风险和验证
- **范围:** P0/P1 资产及残余风险
- **状态:** Confirmed 防御目标；有效性待实测
- **相关文档:** [安全模型](SECURITY_MODEL.md)、[质量门禁](QUALITY_GATES.md)
- **同步更新:** [AI 安全](AI_SECURITY.md)、[追溯](TRACEABILITY_MATRIX.md)

```mermaid
flowchart LR
  Src[Untrusted project bytes] --> Restricted[Restricted file access]
  Restricted --> Core[Trusted application core]
  Web[Untrusted WebView inputs] --> IPC[Validated IPC]
  IPC --> Core
  Core --> Store[(Local analysis and history)]
  Core --> Consent[Explicit P1 consent and redaction]
  Consent --> Provider[External provider]
  Supply[Dependencies and build inputs] --> Builder[Protected release process]
```

保护资产是用户源码、文件边界、历史完整性、密钥、执行权限和发行产物。威胁主体包括恶意项目作者、非授权本机调用者、异常 Provider 和不可信依赖/构建输入；用户明确授予的范围不自动转授其他模块。

| 优先级 / 边界 | 主要失败风险 → 控制与证据 | 残余风险 |
|---|---|---|
| High 文件与配置 | 路径穿越、链接纪元变化、异常 ignore/文件 → 受限句柄、剪枝、有界预算；T01/T03 真对象和根外未读 | 可写目录不是快照；未知 FS 拒绝 |
| High 内容与渲染 | 凭据、恶意源码片段、资源耗尽 → 严格解码、有界输入、文本渲染/导出脱敏；T03/T04/T06 负向回归 | 规则存在漏报，不宣称扫描无风险 |
| High IPC | 权限滥用、跨项目/进程取消或预览 → Capability + Core 归属；T06 真实窗口拒绝 | 合法用户仍可访问其明确授权内容 |
| High SQLite | 崩溃、损坏、越权清理 → 未发布隔离、锁、确认、备份恢复；T02/T07 故障注入 | 备份过旧可能丢失后来记录 |
| High P1 Provider | 外泄、指令注入、异常响应 → 授权摘要、端点/密钥绑定、脱敏、无工具通路、本地验证；T11 零未获授权请求 | 脱敏不是绝对秘密识别；无法安全脱敏则不发 |
| High 供应链 | 依赖/CI 污染或产物替换 → 锁、来源/SBOM、最小权限、签名；T01/T07/T12 | 审计不能证明无未知漏洞 |

记录责任人、测试证据和剩余风险，未解决 Critical/High 阻断。不要用 Clippy 或“全部测试”替代边界证据。
