# SQLite 逻辑数据模型

- **用途:** 定义事实、键和生命周期
- **范围:** P0 表与 P1 扩展；非 SQL 迁移
- **状态:** Confirmed 逻辑字段；精确 DDL 随任务形成
- **相关文档:** [迁移](DATABASE_MIGRATIONS.md)、[数据流](DATA_FLOW.md)
- **同步更新:** [契约](API_CONTRACTS.md)、[错误](ERROR_HANDLING.md)

```mermaid
erDiagram
  PROJECT ||--o{ RUN : owns
  PROJECT ||--o| PROJECT_SETTINGS : configures
  RUN ||--o{ SCAN_FILE : contains
  RUN ||--o{ FINDING : publishes
  RULE ||--o{ FINDING : explains
  FINDING ||--o{ EVIDENCE : supports
  RUN ||--o{ DUPLICATE_GROUP : collects
  DUPLICATE_GROUP ||--o{ DUPLICATE_MEMBER : includes
  SCAN_FILE ||--o{ DUPLICATE_MEMBER : identifies
```

| 表 | 主键、关联与最小字段 |
|---|---|
| `projects`、`project_settings` | ProjectId、名称、规范根路径；覆盖按 ProjectId 外键和唯一约束关联。绝对根不输出到可移植报告。 |
| `analysis_runs` | RunId → ProjectId；模式、状态、覆盖、时间、规则/引擎/解析器版本、生效配置摘要、预算、诊断和统计。P1 可存 Git 元数据。 |
| `scan_files` | FileId → RunId；`(run_id, relative_path)` 唯一；大小、mtime、摘要、语言候选、内容分类、编码、物理行数及状态。未知行数为 null。 |
| `rules`、`findings`、`finding_evidence` | 规则以稳定 ID+版本区分；FindingId → Run/规则/可用文件，含严重度、证据充分度、稳定指纹和安全描述；证据按 Finding 关联，位置从 1 起、未知空值，不存原始秘密或源码正文。 |
| `duplicate_groups`、`duplicate_members` | GroupId → Run，成员引用同 Run 文件；保存成员与逻辑字节统计，不推断物理磁盘回收。 |
| P1 扩展 | 依赖、边、告警含清单/版本/来源时间；AI Insight 独立于 Finding；可重建分析缓存不是历史来源。 |

索引最少覆盖项目时间、Run/路径、Run/严重度和规则；分页用稳定排序键。SQLite 外键开启；不能把其他 Run 的文件/证据关联到当前 Run。已发布事实不可重写；暂存只归内部写路径；外部只能在 `succeeded` 下查明细。不保存历史源码；预览重新校验当前内容。P0 导出不为登记报告元数据再争数据库写锁；不要求建立单独的 `reports` 表。确切主键存储类型、游标编码和列名在 T02/T04 随迁移及夹具确认。

## 留存与空间

已成功历史不自动删。默认清理候选同时满足：不在每项目最近 20 次成功 Run 内且超过 90 天；保护每项目每模式最新一次成功 Run。失败/取消/崩溃只保留有限诊断，默认 7 天、每库最多 100 条；写锁下维护回收，运行任务不入候选。清理需要预览、摘要确认、变化重算，事务级联删除应用数据并记录无敏感内容的操作时间、范围、数量、结果；不删源文件或已导出的报告。

展示主库/WAL/SHM、空闲页、备份与卷余量。活跃库合计 2 GiB 告警；达到 4 GiB 或剩余卷空间低于 512 MiB 拒绝新分析，分批写间复查；这是入场/持续检查，不是精确物理大小上限。允许已发布查询和受控清理。新库增量回收；显式 compact 取得独占模式锁后分批回收并尝试 checkpoint/truncate，受阻明确返回，不无限等，不自动完整 VACUUM。备份不随历史自动清理。
