# GitHub 分支治理

- **用途:** 记录分支保护核验、启用步骤和证据要求
- **范围:** 公开仓库 `yuanshi233/ProjectSight` 的 `main` 与 PR；不含 T01 实施和发布
- **状态:** 2026-12-22 已按所有者授权公开；规则集已激活，合并正向路径随公开化文档 PR 验证
- **相关文档:** [质量门禁](QUALITY_GATES.md)、[代码审查](CODE_REVIEW.md)、[贡献流程](CONTRIBUTING.md)
- **同步更新:** [交接](AGENT_HANDOFF.md)、[文档审查](DOCUMENTATION_REVIEW.md)

## 2026-12-21 私有仓库历史快照

以下快照保留公开化之前的取证。它不代表当前仓库可见性或规则状态。

| 只读取证 | 实际结果 |
|---|---|
| `gh repo view yuanshi233/ProjectSight --json visibility,defaultBranchRef,viewerPermission`；`git ls-remote --symref origin HEAD refs/heads/main` | `PRIVATE`、`main`、`ADMIN`；远端 `HEAD` / `main` 均指向 `3d9e88573ab278df0c845840f4aa4cd335585660`。 |
| `gh api repos/yuanshi233/ProjectSight/branches/main` | HTTP 200；`protected: false`、`protection.enabled: false`、无必需检查。 |
| `gh api -i` 读取 `branches/main/protection`、`rulesets`、`rules/branches/main`（同一仓库前缀） | 均为 HTTP 403，GitHub 返回：`Upgrade to GitHub Pro or make this repository public to enable this feature.` 这是当前私有仓库的功能门槛，不是缺少仓库管理员角色，也不证明账号订阅名称。 |
| `gh api --paginate` 读取 `collaborators`、`invitations`（同一仓库前缀） | 只有所有者 `yuanshi233` 一名 `admin`；无待接受邀请。 |
| `gh api repos/yuanshi233/ProjectSight`；`gh pr list --repo yuanshi233/ProjectSight --state open`；`gh run list --repo yuanshi233/ProjectSight` | Merge、Squash、Rebase 当时均可选；无自动合并或合并后自动删分支；当时无开放 PR 或工作流运行记录。 |

当时保护配置为 **BLOCKED**，原因是私有免费仓库不提供该 API。2026-12-22 项目所有者明确授权将仓库设为公开并发布未签名预览，旧“保持私有”限制由该新决定取代；下文记录实际生效配置。

## 2026-12-22 公开化与规则集

- 项目所有者通过当前会话明确授权“合并吧，然后发布预览版，仓库公布”；授权范围记录于 [LICENSING_DECISION](LICENSING_DECISION.md)。
- `yuanshi233/ProjectSight` 已由 `PRIVATE` 切换为 `PUBLIC`，默认分支仍为 `main`。
- GitHub Private Vulnerability Reporting 已启用并核验为 `enabled: true`；不声明响应 SLA。
- 仓库原有一个 `disabled` 状态的 `main` ruleset；未叠加第二套规则，而是将其更新为 `active`。
- 生效规则：阻止删除与强制推送；要求 PR、对话解决、push 后旧 review 失效；`required_approving_review_count = 0`（单人维护过渡，不替代非作者人工审查）；状态检查必须基于最新分支并通过。
- 已绑定 7 个实际成功的 GitHub Actions checks（App ID `15368`）：`Documentation validation`、`Core and CLI (Ubuntu development runner)`、`Desktop and web smoke (ubuntu-24.04)`、`Desktop and web smoke (windows-2025)`、`Documentation and PR diff`、`Dependency and secret checks`、`Bootstrap smoke result (not GATE-01)`。
- `bypass_actors` 为空，`current_user_can_bypass = never`；管理员不能绕过。经典 branch-protection API 在此仓库返回 404，因为生效路径是 ruleset API。
- 公开前完整历史 Gitleaks 8.30.1 扫描 110 个提交，无泄漏；公开化后以实际 PR 的检查结果验证正向合并路径。

## 所有者操作：启用并绑定真实检查

1. 确认功能可用后，在仓库 **Settings → Branches → Branch protection rules → Add classic branch protection rule** 创建精确匹配 `main` 的规则；已存在匹配规则则先审查覆盖范围和实际生效结果，再编辑，不叠加来历不明的规则。[GitHub 操作说明](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/managing-a-branch-protection-rule)。
2. 勾选 **Require a pull request before merging**、**Require conversation resolution before merging**、**Do not allow bypassing the above settings**。不设置 PR bypass 或管理员豁免，不勾选 **Allow force pushes**、**Allow deletions**、**Require linear history** 或 **Lock branch**。点击 **Create**（修改时 **Save changes**）后即可先保护分支，不必等待检查出现；必需检查未绑定时仍不得以配置代替取证。
3. **Required approving reviews**：仅在重新核实单人阶段确无第二位有资格审查者时，过渡用 `0`（classic 中不勾选 **Require approvals**，仍要求 PR）。GitHub 不允许 PR 作者批准自己的 PR。零计数不免除[重要变更非作者人工审查](CODE_REVIEW.md)：留存审查人、针对的最终 SHA、结论及问题处置；没有真实非作者人工审查则保持阻塞，不用 AI、自签或第二账号替代。有经所有者授权的合格审查人后，重评并改为至少 `1`，启用新提交使旧批准失效（**Dismiss stale pull request approvals when new commits are pushed**）。[GitHub 审查说明](https://docs.github.com/en/pull-requests/how-tos/review-pull-requests/approving-a-pull-request-with-required-reviews)。
4. 从真实 PR 的 **Checks** / **Actions** 核对工作流、实际运行 ID、被检查提交与实际 check 名称；通过 `gh api repos/yuanshi233/ProjectSight/commits/<被检查的SHA>/check-runs` 核对对应 `name`、`head_sha`、`conclusion` 和 `app.slug` / `app.id`；以 PR 实际使用的 head SHA 或测试合并 SHA 为准。先验证合法文档成功、无效输入失败，必需 job 不设条件跳过或容错成功、不用路径筛选抑制触发（GitHub 可接受 `skipped` / `neutral` 的 check 结论）；不要绑定占位检查、推测的名称或尚未跑过的工作流。真实检查在此仓库过去七天内成功后，再回到规则勾选 **Require status checks to pass before merging**，选择实际、唯一的 check，并在来源下拉框明确选 **GitHub Actions**，不选任意来源；启用 **Require branches to be up to date before merging**。来源选不了或检查未出现时继续排查，不降低要求补绿。文档 CI 仅证明文档检查，不代替整个 GATE-01。[检查来源](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches) · [必需检查排障](https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/troubleshooting-required-status-checks)。
5. 在 **Settings → General → Pull Requests** 保留 **Allow merge commits**；集成 PR 选 **Create a merge commit**，不用 Squash/Rebase 改写代理提交。若所有者要求平台只提供此路径，可取消另外两种合并方式，保留 **Automatically delete head branches** 关闭；仅记录真实保存结果。[GitHub 合并设置](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/configuring-commit-merging-for-pull-requests)。

若选择 branch ruleset 代替 classic：在 **Settings → Rulesets → Rulesets → New ruleset → New branch ruleset** 精确定位 `main`，设为 **Active**，**Bypass list** 留空（包括管理员、机器人和 App）。启用 **Restrict deletions**、**Block force pushes**、**Require a pull request before merging**（包含对话解决；审批人数适用上文边界）；真实检查可选后用 **Require status checks to pass** 绑定 GitHub Actions App 和 up-to-date 要求。保持 **Require linear history** 关闭；不用 **Restrict updates** 来代替 PR 规则。不要在无变更记录的情况下把两套规则叠加。[创建 ruleset](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/creating-rulesets-for-a-repository) · [规则含义](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)。

## 生效验证与留证

- 保存操作人、UTC 时间、授权记录、目标分支、变更前后配置和 PR 链接。classic 用 `GET /repos/yuanshi233/ProjectSight/branches/main/protection` 核对 PR/审批与对话规则、`enforce_admins`、`allow_force_pushes`、`allow_deletions`、`required_linear_history`，及实际检查 `checks[].context`、`checks[].app_id` 和 `strict`。ruleset 读 `GET /repos/yuanshi233/ProjectSight/rulesets`、对应 `rulesets/{id}` 与 `rules/branches/main`，交叉核对 Active、实际命中规则、空 `bypass_actors` 和 CI `integration_id`。另读仓库的合并设置。[保护 API](https://docs.github.com/en/rest/branches/branch-protection#get-branch-protection) · [Ruleset API](https://docs.github.com/en/rest/repos/rules#get-rules-for-a-branch)。
- 拒绝实验只能在经批准的隔离测试分支或私有临时仓库复制规则后执行，分支名与目标 ref 先复核，**不得真实直推、强推或删除 `main`，不得以故意坏样例向 `main` 提 PR**。分别验证管理员直接更新、强推、删除被拒；PR 有未解决对话、检查失败或缺失、适用的批准不足时不能合并；修复后只用合并提交合入隔离目标。保存隔离目标的规则和实际拒绝/接受输出，标明结论仅适用于隔离测试。这里验证的是未经过 PR 的更新被拒；GitHub 在部分配置下可接受满足规则的本地 PR 合并提交，本项目仍要求用 GitHub PR 界面合并，不把规则描述为禁止所有 Git push。
- 对真实 `main`，以读取生效配置和获准的正常集成 PR 验证正向路径：保存 PR、审查与最终 SHA、CI run ID、合并提交及其两个父提交，确认保留原独立提交。保护规则可读不代表拒绝路径已测试，文档 CI 绿色不证明保护。当前未写入远端设置、未验证正向或拒绝路径，实际规则执行为 **NOT TESTED**。
- 管理员仍可能拥有修改规则的权力，但不能以管理权限绕过已启用的规则。不得通过关闭规则、加入绕过者或更改来源来完成普通合并；规则变更须事先获所有者批准，留存前后配置、变更原因、影响、操作者与复核记录。若界面提供规则历史或审计记录，一并保存；不可用则注明，不宣称平台已产生日志。任何配置不可读、不能证明规则生效或缺失必要审查，均明确报告，不视作已治理。
