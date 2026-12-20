# 依赖与供应链政策

- **用途:** 准入、审计、来源、升级和例外
- **范围:** Rust、npm、原生库、字体/grammar 与 CI
- **状态:** Confirmed 流程；已有 T01 开发检查入口，未完成签收
- **相关文档:** [门禁](QUALITY_GATES.md)、[发行](RELEASE_PROCESS.md)
- **同步更新:** [ADR](ARCHITECTURE_DECISIONS.md)、[安全](THREAT_MODEL.md)

新增或升级 PR 说明需求、标准库替代、维护状态、许可、已知公告、传递依赖/来源、跨平台、构建体积。工具链/锁文件固定，依赖升级独立审查，禁止自动全量更新/自动 audit fix、来源不明或无依据同类重复。实际选择的精确版本/许可以锁和清单为准，不凭库名推定兼容。

Rust cargo-deny 检查许可、公告、来源与重复依赖；默认可信 registry，Git/URL 依赖需单独批准。cargo-audit 定时和候选发行复核同锁 RustSec，不能把同库两次审计写成独立漏洞发现能力。重复版本审反向依赖/成本，不为数字归零强制破坏兼容。公告检查以已知安全公告匹配为范围。

npm 固定 lock，用 npm ci；锁的来源与完整性检查独立于 npm audit，许可另生成清单。生命周期脚本默认不执行，必须的构建安装步骤锁定/审查后显式批准，不靠一刀切禁脚本令工程不可构建。第三方 Action 固定完整 SHA，工具版本/下载完整性固定，PR 不读发行密钥、不执行不可信高权限工作流。

Gitleaks 扫 PR 范围，定时/首次公开前扫相关历史；合成标记动态生成，日志脱敏。工具/公告源不可用 NOT TESTED，不等空绿。真实 Secret、未知来源、不兼容许可、未解决 Critical/High 阻断。较低风险例外须编号、依据、范围、补偿、负责人/批准、到期；过期失败，不无期限白名单。

T01 开发检查见 [cargo-deny 配置](../deny.toml)、[npm 锁检查](../scripts/check_npm_lock.py)及[工作流](../.github/workflows/product-bootstrap.yml)。项目自身 PD-01 的许可待定不改变第三方依赖检查。

SBOM 与第三方声明覆盖实际 Rust/npm/SQLite/grammar/字体及发行组件，许可决定仍由所有者确认；公开源码不推定 MIT。工具更新需审查差异，复验负向样例能被门禁拒绝。
