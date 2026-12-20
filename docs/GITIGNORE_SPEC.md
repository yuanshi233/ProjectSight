# gitignore 完整规范

- **用途:** 唯一 ignore 编码、作用域、算法和测试契约
- **范围:** T01 可行性、T03 实现及后续回归
- **状态:** Confirmed 设计；规则预算初值未实测
- **相关文档:** [扫描](SCANNING_ENGINE.md)、[预算](PERFORMANCE_BUDGETS.md)
- **同步更新:** [安全](SECURITY_MODEL.md)、[T03](tasks/T03-scanning-and-exact-duplicates.md)

## 输入与规则编译

只允许选定根内部的 `.gitignore`，无 `.git` 的目录也生效。不读父级、全局 Git/XDG、`.git/info/exclude` 或 `.ignore` 作为规则源。`.ignore` 可作为普通文件分析，不成为忽略源。

同一受限目录能力读取完整且预算内字节。只接受严格 UTF-8，偏移 0 有 `EF BB BF` 时只剥一次；不删除其他行首/行内 U+FEFF，不裁剪 Unicode。UTF-16/32、不合法 UTF-8 明确规则文件失败，禁有损解码；偏移 0 连续两个 BOM 只能剥第一个。

每个规则文件以其所在目录调用 `GitignoreBuilder::new(root)`，显式 `case_insensitive(false)`，保持行序 `add_line(Some(ignore_path), line)`。规则行不自行 trim，换行移除按库约定和夹具验证。只有解码、全部 add_line 和 build 都成功、没超限才启用整个匹配器；异常丢整份、剪枝该目录并计覆盖，不回退父匹配器继续进入。

## 近层优先与剪枝

对候选文件或待进入目录，从最近已载入的祖先匹配器开始调用 `matched(path, is_dir)`。Ignore → 排除并停止，Whitelist → 结束 ignore 查找，None → 查父层，项目根为上界。同一文件内部最后命中胜出。Whitelist 只通过 ignore 层，不能绕敏感、永久、显式和默认排除或 include。

先判断能否进目录再加载内部规则。已排除目录立即剪枝，不打开内部 `.gitignore`，后代否定不能恢复。例：根排除 `*.tmp`，子层 `!keep.tmp` 可恢复仍可达目录中的文件；根排除 `blocked/` 时，`blocked/.gitignore` 里任何否定无效。P0 include 不剪不匹配目录，见扫描规范。

## 禁用自动访问与 WalkBuilder 对照

生产路径不调用 `WalkBuilder.build/build_parallel/build_matchers`，不调用 `GitignoreBuilder.add/build_global`、`Gitignore.new/global` 等会按路径自动读取的 API。`add_line` 的来源路径只用于语义/诊断，不授权其读取；T01 核验锁定版本。Core 文件访问不以此库作为安全边界。

隔离对照测试若使用 WalkBuilder，先 `standard_filters(false)`，再全部显式：`hidden(false)`、`parents(false)`、`ignore(false)`、`git_ignore(true)`、`git_global(false)`、`git_exclude(false)`、`require_git(false)`、`ignore_case_insensitive(false)`、`follow_links(false)`、`same_file_system(true)`、`skip_stdout(false)`。不注册 add_ignore、自定义文件名、overrides、types，不以 current_dir 引入规则，不以 filter_entry 当安全策略。无论选项如何，不能替代受限访问。

## 预算和失败

规则预算数字仅在 [预算规范](PERFORMANCE_BUDGETS.md) 定义。原始字节包含 BOM/注释/换行；规则长度是剥一次 BOM 后、不含行终止符的 UTF-8 字节。非空且不以未转义 `#` 起始的原始行都计规则，空白非空行、否定、重复和被拒绝行不豁免。

受限读最多额外探测 1 字节区分恰达与超限，全部读取含重读计项目 I/O。发现并进入编译处理的规则文件即计数，失败不退；同路径一次稳定重读不重复计文件数。规则送入编译器前计数、失败不退。解码/逐行/add_line/build 串行计时，不含磁盘等待；构建前后/批次检查时间。同步 build 无硬抢占，返回才发现超限也丢弃，不先启用。仅当前遍历分支保留匹配器，退出释放。

单文件超限/编码/编译错误剪枝该目录，记限制值和安全原因，旁支可继续；根失败造成根下覆盖缺口也不得改成扫描。累计规则/文件/编译预算需要越界时停止整个任务 `resource_limit`，不发布暂存；恰达且已完成不报错，总截止先到 `timeout`。不记规则正文。

## 必需测试

| ID | 验证 |
|---|---|
| IGN-01 | .github/.vscode 及真实 Windows Hidden 可发现；根/嵌套 ignore、非 Git 目录生效 |
| IGN-02 | .ignore 不作规则；全局/XDG、info/exclude、根外父 ignore 不影响且禁止来源未打开 |
| IGN-03 | BOM/无 BOM 等价、首条命中；后续 U+FEFF 保留、重复 BOM 只剥一个；非法后续字节和 UTF-16/32 令整份失效；夹具核对行终止符移除及不自行 trim |
| IGN-04 | 近层 Ignore/Whitelist 胜出，None 上溯，同文件末条生效，根排除目录不读取后代规则 |
| IGN-05 | 深层 include 可达，邻文件不是候选；include/否定不能恢复硬保护或不安全路径 |
| IGN-06 | 规则文件 symlink、祖先 junction/替换、读中变化不越界、不扩扫，隐私保护优先 |
| IGN-07 | 六类限额恰达/越界、并发计量、build 返回后越时；局部失败无部分规则，全局失败无发布 |

### T01 最小子集

执行 `IGN-03（T01 最小子集）`：在 T01 必需的原生环境之一，用锁定版本 `ignore`、受限读取和真实内存 matcher，不用 mock 或自动读取 API。用含非 ASCII 的有效 UTF-8 规则字节作基线；比较有且仅有一个首 BOM 与无 BOM 的版本，首规则都要命中。用所在目录作为 matcher 根，检查目录相对匹配；按输入顺序调 `add_line`，用同文件冲突规则证明末条命中胜出。至少一个前行已加入、后续编译失败的夹具须证明没有任何部分 matcher 被启用。不要求在 T01 实现遍历、剪枝或完整预算裁决。

保存平台、库锁版本、输入字节/夹具、命令、匹配与失败观测、单文件编译计时和 RSS 原始样本（含硬件与测量口径）。断言与采样记录齐全才通过此子集；无有效证据按 DoD 记录。采样只证明可测，不证明性能达标或完整 ignore 功能已实现。

### T03 完整集

执行 IGN-01–07 全集和 T01 子集回归：含表中全部编码边界、行终止符、层级优先级、否定/剪枝、显式 exclude 与 include 交互、禁读来源、真实 Windows Hidden 与不安全对象、六类预算、并发计量、越时、局部覆盖缺口和全局失败不发布。完整语义依赖真实遍历、受限读取、计量与 Run 发布集成，故放在 T03，不从 T01 子集推断结果。在 Ubuntu/26H2 执行真对象集成，并在 25H2 执行适用兼容回归，参见 [原生矩阵](SECURITY_MODEL.md#原生文件系统验证矩阵)；用原始数据校准预算。

上游核对入口为 `https://docs.rs/ignore/latest/ignore/gitignore/struct.GitignoreBuilder.html` 与 `https://git-scm.com/docs/gitignore`。实施时核对锁定版本，不把 latest URL 当依赖版本承诺。
