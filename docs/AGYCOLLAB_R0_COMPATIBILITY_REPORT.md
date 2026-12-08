# R0 兼容性结论

R0 为 PARTIALLY_VALIDATED。环境确认有三个官方 CLI、全局协作配置和 OMA Runtime 部署。同日复核中，Antigravity changelog 首项从 1.5.25 变为 1.5.26。此证据仅描述 changelog，不能确定二进制精确版本。早期部署绑定记录的是 1.5.18。OpenCode 与 Codex 可独立返回版本。

R1 的 Go 门禁成立，因为权威配置与 Runtime 源码可安全读取。生产依赖的租约、状态查询、专用 agent、授权路由和会话绑定没有通过门禁。更完整的 CLI 实测及文档出处见 [R0 审计](R0_AUDIT_AND_ARCHITECTURE.md)。
