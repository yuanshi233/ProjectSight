# 跨模块数据流

- **用途:** 解释数据和控制流
- **范围:** 导入、扫描、持久化、导出与 AI
- **状态:** Confirmed 设计
- **相关文档:** [架构](ARCHITECTURE.md)、[API](API_CONTRACTS.md)
- **同步更新:** [模型](DATA_MODEL.md)、[取消和错误](ERROR_HANDLING.md)

```mermaid
sequenceDiagram
  participant U as CLI or Desktop
  participant A as Core Application
  participant F as Restricted scanner
  participant S as SQLite Storage
  U->>A: Request analysis for selected project
  Note over A,S: Exact admission sequence pending AC-P01
  alt Writer occupied
    A-->>U: BUSY, no Run created
  else Admitted
    A->>F: Scan with budget and cancellation
    F-->>A: Facts, findings and coverage
    A->>S: Stage bounded batches
    alt Cancellation or fatal failure wins
      A->>S: End without publishing staged facts
    else Publishing wins
      A->>S: Atomic final visibility commit
      S-->>U: Published Run available
    end
  end
  U->>A: Query or export published Run
```

1. 导入根用于建立目录能力和登记记录；配置保持来源信息，未验证的路径与 ID 不直接打开。图只表达入场结果和发布边界，不规定配置在哪一步读取或固定。`start_analysis` 中取锁、预算建账、正式入场、读取/校验配置、固定生效配置和创建 Run 的顺序，以及配置变化时的重读、错误与 Run 可见性，见 [AC-P01（Pending）](DOCUMENTATION_REVIEW.md#ac-p01)。已确认用于分析的实际配置读取计入累计扫描 I/O；独立 `resolve_config` 的限额、计量与读取/校验时序不能据此推定。
2. 阶段为发现、读取/哈希、分析、存储；P1 可插入解析。受限枚举依次执行永久/敏感排除、用户排除、默认目录与层级 ignore；目录通过以后才读取内部规则。`include` 在文件层收窄；逐文件事实与覆盖原因进入同一 Run。
3. 规则和完全重复生成稳定事实，暂存数据与 Run 绑定。取消、超时、预算失败及崩溃按 [API 裁决](API_CONTRACTS.md#任务与裁决)；图不为同时出现的失败条件排优先级，见 [AC-P02（Pending）](DOCUMENTATION_REVIEW.md#ac-p02)。只有进入最终发布且提交成功，查询和报告才看见该 Run 的全套已保存事实。分析范围存在个别缺口时，按覆盖字段明确声明，不把失败 Run 变成部分结果。
4. 报告查询已发布快照，按授权目标无覆盖发布；导出故障不删除 Run。P1 AI 先基于已发布 Run 生成脱敏预览和请求摘要，再经确认调用 Provider；返回本地结构验证，仅保存独立 Insight，不改原事实。
