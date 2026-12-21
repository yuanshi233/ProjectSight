# 安全报告与维护政策

- **用途:** 公开安全入口
- **范围:** ProjectSight 自身的漏洞报告和版本维护
- **状态:** Confirmed 政策；公开预览与 GitHub 私下报告已启用；正式签名与维护版本 Pending
- **相关文档:** [SECURITY_MODEL.md](docs/SECURITY_MODEL.md)、[THREAT_MODEL.md](docs/THREAT_MODEL.md)
- **同步更新:** [RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md)、[DOCUMENTATION_REVIEW.md](docs/DOCUMENTATION_REVIEW.md)

项目所有者已授权公开仓库并发布未签名 `v0.1.0-preview` 预览。GitHub Private Vulnerability Reporting 已启用，入口为仓库 Security 页面的“Report a vulnerability”；维护与受理人为仓库所有者，不额外声明邮箱、响应时限或 SLA。不要在公开 issue 中粘贴漏洞细节、真实凭据或客户源码；非敏感缺陷可使用公开 Issues，正式签名身份与长期维护承诺仍待确定。

报告应包括受影响版本/提交、平台、期望/实际行为、影响和最小无害复现；不要发真实凭据、客户源码或可复用攻击工具。使用仓库 Security 页面的“Report a vulnerability”私下提交；若入口不可用，只在公开议题说明入口异常，不要粘贴敏感材料。

维护者分类影响与可达性，保留脱敏证据，登记修复与回归。未解决的 Critical/High 阻断合并和发行。对外披露须协调，不把 lint 或用例通过等同于安全证明。
