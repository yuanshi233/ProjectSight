# 工程与编码标准

- **用途:** 统一类型、风格、可维护性和文档纪律
- **范围:** 第一方 Rust/Web/Tauri 及文档
- **状态:** Confirmed 规范；配置尚未建立
- **相关文档:** [模块](MODULE_DESIGN.md)、[质量门禁](QUALITY_GATES.md)
- **同步更新:** [审查](CODE_REVIEW.md)、[DoD](DEFINITION_OF_DONE.md)

## 实现纪律

三 crate 起步，Core 内按责任模块分层。API 用强类型和 Newtype 区分 Project/Run/Job/File ID、授权根/相对路径；输入校验不可依赖 UI。结果与错误显式，不用 bool 表示多个业务终态。避免无用途 Clone、分配、缓存和全局可变状态；并发工作、通道、缓冲有预算。辅助函数只在消除真实重复或隔离不变量时引入，不建通用框架替代当前需求。

Rust fmt/Clippy、严格警告和 rustdoc，公共非平凡 API 有运行示例。外部错误不得无理由 unwrap/expect/panic、吞 Result 或空 catch；不变量使用须说明依据和负向边界，测试断言与外部输入处理分开。命名用领域术语，代码保持人可读，注释解释原因/安全条件而非复述语句。模块顶部链接目的、输入输出、依赖、数据流、错误、安全和测试；权威细节不复制多份。

## Unsafe

第一方默认 deny(unsafe_code)，Domain forbid；确有平台 FFI 需求，仅最小适配模块局部豁免。每区域给 SAFETY 不变量、备选与必要性、句柄/内存/并发生命周期、实机针对性测试和独立人工安全审查。不能为了缩短代码或绕编译器使用 unsafe。依赖中的 unsafe 不受第一方 lint 证明，另审准入和调用边界。

React 使用 strict TypeScript，unknown 外部值校验，默认禁止 any，例外局部说明。不重算风险，设计 token 统一；加载、空、失败/取消明确。Tauri 权限最小化和生产 CSP，插件另审。P0 不引入业务状态框架或额外服务解决尚不存在的问题。

## 文档状态

Confirmed 表明已批准设计；Proposed 为待确认建议；Pending 为缺失决定；Implemented 需代码位置；Verified 需实际命令/平台/结果证据。后两者可与设计状态并存，不从文档存在推导。每文档声明用途、范围、状态、相关和同步文档；章节默认继承头部设计状态，局部覆盖显式标明。测试结果 PASS/FAIL/BLOCKED/NOT TESTED 是另一维度。

先检查仓库和前置、按授权单目标实施、相关测试后扩大回归、审最终 diff、同步文档。不能以文件/行/crate/测试数或覆盖率单指标证明质量。发生公共契约、安全、持久化关键冲突先报告，不能靠局部兼容绕过。
