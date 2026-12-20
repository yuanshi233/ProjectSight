# T01 IGN-03：原生受限读取夹具

- **用途:** 复验 IGN-03 的受限读取与单文件 matcher 样本
- **范围:** T01 合成规则夹具，不涉及产品扫描
- **状态:** 已提供测试入口；正式原生验收 NOT TESTED
- **相关文档:** [规则规范](../../docs/GITIGNORE_SPEC.md)、[T01](../../docs/tasks/T01-engineering-bootstrap.md)
- **同步更新:** [单文件采样入口](../../scripts/measure_ignore_boot.ps1)

只运行测试自建的 `/var/tmp/projectsight-ign03-*`，不读取任何被扫描项目。不接入产品 Scanner；不替代 FS-BOOT 的系统级打开/读取独立观测，也不代签 T03。

- 实现仅支持 Linux x86_64 GNU。在已验证的同挂载 ext 系文件系统、root 所有的 sticky `/var/tmp` 下创建新 `0700` 目录。读规则时以根 fd 调用 `openat2`，启用 `BENEATH | NO_SYMLINKS | NO_XDEV`；先用 `O_PATH` 核对单链接普通对象，再打开、对比身份和元数据，限制为 64 KiB + 1 字节，同句柄读后重新核对。无降级路径。非支持平台标 `NOT TESTED`，强制执行该占位用例或样本入口会返回非零。
- 用真实文件/目录 symlink（含根和祖先）、绝对路径、父跳转、硬链接拒绝和同步等长身份替换检验边界；测试夹具由单个进程控制。按名重新打开并核验的方案**不证明**能抵抗不可信并发替换、也不宣称原子快照。系统、文件系统和权限不满足时失败，不回退普通读。写入与清理由固定名字控制，不递归删除。
- 成功用例从嵌套规则目录受限读入 BOM/无 BOM 的相同非 ASCII 规则，用其所在目录建立内存 matcher，检查首条、相对层级、大小写、末条否定。失败用例先证明首条有效，再让下一条 `add_line` 失败，断言没有部分 matcher。

## 正式执行命令

在 **原生 Ubuntu 24.04 x64 / 本地 ext4**、普通用户权限执行（WSL 或其他版本仅开发预检）。`OUT` 设在工作树外的受控证据目录。保存匹配/拒绝输出、计时、RSS 原始数据及命令退出码。依赖锁应保留完整副本，`ignore` 固定 `0.4.33`，不要重新生成锁。

```bash
set -euo pipefail
: "${OUT:?set OUT to a new evidence directory outside the checkout}"
mkdir -- "$OUT"
git rev-parse HEAD > "$OUT/revision.log"
git status --porcelain >> "$OUT/revision.log"
{ rustc -Vv; cargo -V; uname -a; cat /etc/os-release; id;
  findmnt -T /var/tmp -no TARGET,FSTYPE,SOURCE; } > "$OUT/toolchain.log"
cp Cargo.lock "$OUT/Cargo.lock"
cargo test --locked -p projectsight-core --release --test ignore_boot \
  --no-run --message-format=json > "$OUT/build.jsonl" 2> "$OUT/build.stderr"
bin=$(python3 -c 'import json,sys
for line in sys.stdin:
    item=json.loads(line)
    if item.get("reason")=="compiler-artifact" and item["target"]["name"]=="ignore_boot" and item.get("executable"):
        print(item["executable"])' < "$OUT/build.jsonl")
: "${bin:?no ignore_boot executable}"
"$bin" --nocapture --test-threads=1 2>&1 | tee "$OUT/functional.log"
pwsh -NoProfile -File scripts/measure_ignore_boot.ps1 -TestBinary "$bin" \
  2>&1 | tee "$OUT/samples.log"
```

采样入口需要 PowerShell 7 和 GNU `/usr/bin/time`。第一组为一个全新进程中的首次编译和五次重复（不清磁盘缓存；计时排除夹具 I/O、匹配、析构）。第二组为分别启动的 baseline/compile 进程峰值 RSS（GNU time 原始 KiB 转字节，不用差值估算 matcher 内存）。两组都走同一个原生受限读路径。固定 512 条合成规则（22,019 B）；这不是预算或性能结论。
