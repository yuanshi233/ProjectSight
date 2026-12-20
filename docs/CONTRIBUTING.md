# 贡献与实施流程

- **用途:** 开发者和代理共同工作入口
- **范围:** 工程建立后的日常变更
- **状态:** Confirmed 流程；产品工程未初始化
- **相关文档:** [交接](AGENT_HANDOFF.md)、[门禁](QUALITY_GATES.md)
- **同步更新:** [审查](CODE_REVIEW.md)、[变更](CHANGELOG.md)

先读交接和任务卡，检查当前 Git/实现/依赖与他人改动；没有工程不假装命令可运行。T01 才经授权初始化产品工具链、Workspace、Web 和完整工程 CI；前置治理的文档 CI 不授权启动 T01。环境需 Rust 固定版本、Node/npm、目标原生 SDK/WebView；具体版本与安装方法由 T01 实际核验后填入，不在文档阶段安装。

采用主分支 + 短期 PR 分支；提交建议 `type(scope): summary`，实际提交/推送需要用户授权。每 PR 聚焦单目标，保留他人改动，不 reset 未知文件。描述目标、范围、契约/安全/性能影响、测试及未跑原因、关联 ADR/任务/问题；重要变更非作者审查。

本地统一入口运行相关格式/lint/type/tests/build，成功再 PR 跑对应 CI；门禁和独立审查未过不合并、不更新任务为完成。变更共享接口同步两端/生成绑定/schema/夹具与文档；依赖升级独立审查不顺手批量更新。关键冲突先登记报告，例行实现选择可自行解决但需测试，不制造未授权的外部操作。

## 前置治理文档检查

在仓库根目录执行 `python -X utf8 -B scripts/validate_docs.py`、`python -B -m unittest discover -s scripts -p "test_validate_docs.py"`。在 PR 分支核对 `git diff --check origin/main HEAD`（先确认远端基线），另检查未提交差异。推送评审分支后，核对[文档工作流](../.github/workflows/docs.yml)对应 PR 版本的实际运行；缺失、跳过、取消或失败不算通过。脚本和负例只覆盖文档门禁，不是产品构建、原生验收或 T01 签收。

使用保留历史的合并提交。服务器尚未启用保护时，不把流程约束写成平台强制；重要变更仍须真实非作者人工审查，不得因只有一名管理员而代签或改走直推。配置、权限阻塞与复验见 [GitHub 治理](GITHUB_GOVERNANCE.md)。
