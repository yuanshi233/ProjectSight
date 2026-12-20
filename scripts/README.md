# 文档质量验证

- **用途:** 在本地复现文档 CI 并理解验收范围
- **范围:** 版本化 Markdown 与 PR 变更的基础检查
- **状态:** 已提供执行入口；不代表 GATE-01 整体通过
- **相关文档:** [质量门禁 DOCS](../docs/QUALITY_GATES.md#t01-gate-01-必跑矩阵)、[工程标准](../docs/ENGINEERING_STANDARDS.md)
- **同步更新:** [验证脚本](validate_docs.py)、[回归测试](test_validate_docs.py)、[工作流](../.github/workflows/docs.yml)

Python 3.10+、Git，无第三方 Python 依赖。从项目根目录运行：

```text
python -X utf8 -B scripts/validate_docs.py
python -B -m unittest discover -s scripts -p test_validate_docs.py -v
```

验证器按 Git 索引选择文件，读取当前工作区内容；先暂存新文档才能纳入。通过返回 `0`，发现错误返回 `1` 并打印文件/行号，无法枚举时返回 `2`。检查用项目现有 Markdown 样式：ATX 标题、顶层围栏、单行内联链接和引用定义（含目的路径内的平衡括号）、本地 Markdown 常见标题锚点。它不是完整的 GFM 渲染器，不验证外部地址、复杂/多行 Markdown 构造、Mermaid 或接口语义。调整已批准任务依赖时须同步检查器中的依赖断言。

GitHub PR 另外对事件所指的合并树与其 base 执行 `git diff --check`；base 缺失或不一致时失败，PR 合并树无法生成时 GitHub 不运行该工作流，不构成通过。Linux CI 零回归用例、回归跳过或失败均不通过；本地 Windows 权限导致的跳过应如实记录，不替代 Linux 运行。文档检查不替代完整 GATE-01、产品测试或独立审查。
