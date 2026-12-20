# 发行、完整性与回滚

- **用途:** 定义平台、产物、版本和正式签收
- **范围:** P0 预览与 T12 正式候选
- **状态:** Confirmed 规划；无发行、密钥或可运行产物
- **相关文档:** [门禁](QUALITY_GATES.md)、[迁移恢复](DATABASE_MIGRATIONS.md)
- **同步更新:** [安全政策](../SECURITY.md)、[变更](CHANGELOG.md)

## 平台和产物

P0 Windows 11 26H2 x64 本地 NTFS 为完整平台验收主环境，25H2 x64 为兼容回归；Windows 10 仅开发/冒烟。Ubuntu 24.04 x64/ext4 为 Linux 目标；P1 macOS 15+ Intel 与 Apple Silicon 各原生验证。发行前按 [Microsoft 版本信息](https://learn.microsoft.com/en-us/windows/release-health/windows11-release-information) 重新核对版本和产品类型的支持周期及补丁；文档日期不推断实际测试机可用。普通服务器 runner 不代 Windows 11 实机/干净 VM。

CLI 独立压缩包；Desktop 首发 Windows NSIS、Ubuntu deb、macOS dmg。各平台原生构建，验证 WebView2 缺失/安装、WebKitGTK 依赖、用户权限、升级/卸载、长路径/DPI、数据库恢复；Windows 25H2 跑安装启动、扫描预览取消、busy、历史报告和隐藏/链接安全兼容。T07 仅 Windows/Linux 内部预览，三平台正式门禁在 T12，不把 macOS 延后当成取消支持。

## T07 内部预览流程

按 [T07 §16](tasks/T07-p0-validation-and-preview.md#16-验收标准) 在 Windows/Linux 原生构建并验证安装/升级/卸载、离线、安全、恢复与回滚及同环境性能。归档最终被验收字节的摘要、产物清单、SPDX JSON SBOM、第三方许可和预览/变更说明，经独立审查后留作内部预览。允许未签，须如实标识签名状态；不套用正式签名或公证，不宣称正式发行，未经明确授权不上传。

## T12 正式发行流程

以下顺序只用于 T12 正式发行候选及获批后的发布，不是 T07 内部预览前置：批准提交与变更记录 → 固定工具链/锁构建 → 原生验收和性能/安全/恢复 → 收集最终产物 → 平台签名/公证 → 重新核对最终字节摘要及安装 → 产物清单/SBOM/第三方许可 → 人工批准发布。版本规划 P0 0.1、T12 1.0 候选；精确 tag/预发行号在发行前确认。没有发行记录就不编造历史版本。

采用 SPDX JSON SBOM，交叉核对解析依赖与打包组件，记录提交/平台/工具和校验和；托管 provenance 可附加，不替代签名或原生测试。Windows 签名、macOS 签名/公证、Linux 清单签名须有真实身份与授权，不用自签内部包冒充正式包。最终被验收和上传的是同一字节，不上传时重建。公开源码许可/版权、报告渠道和发布身份未落实保持内部候选。

预览手动更新；自动更新服务与遥测不在本期。回滚分别检查程序与 schema，旧版不支持新 schema 则停进程并恢复升级前已验证备份，再验证旧历史与导出；不拿旧程序强开新库。记录回滚可能丢失备份后的记录，需明确选择，禁止自动清库。
