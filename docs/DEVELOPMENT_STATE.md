# 开发状态

最后复核：2026-12-10。当前分支：`feature/agyflow-rename`。

| 范围 | 当前状态 | 证据与边界 |
|---|---|---|
| R0 环境与架构审计 | PARTIALLY_VALIDATED | 本机 CLI 帮助、版本/模型目录与 OMA 源码只读检查；Runtime 部署 Git 来源及全量 revision 一致性未验证 |
| R1 项目身份、元数据与隔离 | HOST_VALIDATED / MOCK_VALIDATED | linked worktree 共享项目 ID；文件系统、恶意路径与隔离行为由临时 fixture 覆盖 |
| R1 策略与 Runtime binding | HOST_VALIDATED | 活动 V4.2 策略校验 PASS，指纹 `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2`；binding PASS 只证明配置路径与必需入口存在 |
| R1 原生 CLI 兼容 | PARTIALLY_VALIDATED | 安装版帮助、版本元数据、模型目录与插件静态校验已检查；实际 Controller 选择、权限链、session 绑定及规则生效未验证 |
| R1 真实启动/恢复 | BLOCKED | 无项目级 Runtime 状态、原子 fencing 所有权和原生 session binding；`start` / `resume` 不生成 launch argv |
| Runtime conformance | UNVERIFIED | 部署声明的 revision 无法从本地部署目录验证；路由、Registry、租约标签与活动策略仍有已记录差异 |
| R2-A 全局策略 | HOST_VALIDATED | V4.2 已激活；备份与隔离副本 rollback 证据见迁移报告 |
| R2-B 门禁与契约 | CONTRACT_ONLY | `gate` 为 DENY；契约 v1 为 UNIMPLEMENTED；生产适配器不可用，Mock 仅用于测试 |
| 当前代码提交 | `81b7d9731b7926604160500b58e7713d0f5ddd5b` | rename、隔离 fixture、pinned snapshot 物化与校验、job-specific release artifact 及 `AGYFLOW_BIN` 绑定；见 [rename 报告](AGYFLOW_RENAME_MIGRATION_REPORT.md) |
| 当前树验证 | PASS | Slurm job `3518435`，干净 revision `81b7d97`；Rust 1.89.0，11 单元 + 18 CLI + 2 exit-code 测试，Python 30 项 |
| 当前独立审查 | PASS（代码 revision `dfca42e`；`81b7d97` 待复审） | 多轮只读复审的 P1/P2 已修复；独立只读会话对 `dfca42e` 给出 0 P1 / 0 P2，其 P3 一致性建议随后采纳并形成 `81b7d97`，该修订由 Slurm 作业 `3518435` 验证 |
| Production activation | NOT_AUTHORIZED | 不启动 Runtime、不派发模型、不更改生产插件或策略 |
| 下一阶段 | R2 Runtime 接口实现 | 需单独授权 `allow_oma_patch` 或由 Runtime 维护方提供独立分支 |

本表是当前状态汇总。R0 能力细节见 [架构审计](R0_AUDIT_AND_ARCHITECTURE.md)，CLI 证据见 [兼容性矩阵](AGYCOLLAB_CLI_COMPATIBILITY_MATRIX.md)，Runtime 差异见 [conformance gap](V4.2_RUNTIME_CONFORMANCE_GAP.md)，测试和审查 provenance 见 [验证记录](VALIDATION_EVIDENCE.md) 与 [R1 审查记录](AGYCOLLAB_R1_INDEPENDENT_REVIEW.md)。

`Runtime binding PASS` 不等于 `Runtime conformance PASS`。实际 CLI 当前返回 `DENY`，阻断项为项目状态、所有权、会话和 conformance 未验证。Runtime 按 [接口契约](R2_RUNTIME_INTERFACE_CONTRACT.md) 完成实现、审计并获授权前，`start` / `resume` 保持 `BLOCKED`。生产激活与 OMA 源码修改仍需单独授权。
