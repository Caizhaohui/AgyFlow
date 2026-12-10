# 开发状态

最后复核：2026-12-10。当前分支：`feature/r2-hardening`。

| 范围 | 当前状态 | 证据与边界 |
|---|---|---|
| R0 环境与架构审计 | PARTIALLY_VALIDATED | 本机 CLI 帮助、版本/模型目录与 OMA 源码只读检查；Runtime 部署 Git 来源及全量 revision 一致性未验证 |
| R1 项目身份、元数据与隔离 | HOST_VALIDATED / MOCK_VALIDATED | linked worktree 共享项目 ID；文件系统、恶意路径与隔离行为由临时 fixture 覆盖 |
| R1 策略与 Runtime binding | HARDENED_MOCK_VALIDATED / ACTIVE_MIGRATION_PENDING | 仓库候选已要求 Architect `effort: high`、四个复杂度层级和授权模型全集；活动部署仍是旧 V4.2 包，需单独授权迁移 |
| R1 原生 CLI 兼容 | PARTIALLY_VALIDATED | 安装版帮助、版本元数据、模型目录与插件静态校验已检查；实际 Controller 选择、权限链、session 绑定及规则生效未验证 |
| R1 真实启动/恢复 | BLOCKED | 无项目级 Runtime 状态、原子 fencing 所有权和原生 session binding；`start` / `resume` 不生成 launch argv，授权路径也拒绝候选策略覆盖 |
| Runtime conformance | UNVERIFIED | binding 必须携带 release/audit revision；conformance 仍为自报契约缺失，部署内容一致性未验证 |
| R2-A 全局策略 | DEPLOYED_2026-12-08 / REPOSITORY_AHEAD | 活动 V4.2 指纹仍为 `16b73f3e...`；仓库候选加入未部署的 routing 加固，迁移需单独授权 |
| R2-B 门禁与契约 | HARDENED_CONTRACT_ONLY | `gate` 检查兼容性、契约协商、部署 root/revision 与运行时一致性后仍 fail closed；契约 v1 为 UNIMPLEMENTED，生产适配器不可用，Mock 仅用于测试 |
| 已验证代码提交 | `e799419488f67a3c31714e6b68ab7383cb874f59` | gate/契约硬化、conformance identity/issues 交叉校验、策略与 Registry 语义收紧、迁移 PATH 消除、恢复 marker 测试、artifact manifest 与隔离 authoritative smoke |
| 当前树验证 | PASS（代码 revision `e799419`） | Slurm job `3520333`：Rust 11 unit + 18 CLI + 3 exit-code，Python 34 项，release 与隔离 smoke PASS；binary `df7533b6...b78b8f`，manifest `564164a0...db9ce` |
| 当前独立审查 | `ACCEPT_WITH_LIMITATIONS`（revision `13cb5db`）；其 2 个 P2 已在 `e799419` 修复并通过 Slurm，但修复 diff 尚未独立复审 | 历史 PASS 分别绑定 `dfca42e` / `e28733a`，不能转移到硬化学法 |
| Production activation | NOT_AUTHORIZED | 不启动 Runtime、不派发模型、不更改生产插件或活动策略 |
| 下一阶段 | 批次 4：真实 Runtime 只读纵切片 | 需单独授权 `allow_oma_patch` 或由 Runtime 维护方提供独立分支；当前未实施 |

本表是当前状态汇总。R0 能力细节见 [架构审计](R0_AUDIT_AND_ARCHITECTURE.md)，CLI 证据见 [兼容性矩阵](AGYCOLLAB_CLI_COMPATIBILITY_MATRIX.md)，Runtime 差异见 [conformance gap](V4.2_RUNTIME_CONFORMANCE_GAP.md)，测试和审查 provenance 见 [验证记录](VALIDATION_EVIDENCE.md) 与 [R1 审查记录](AGYCOLLAB_R1_INDEPENDENT_REVIEW.md)。

`Runtime binding PASS` 不等于 `Runtime conformance PASS`。实际 CLI 当前返回 `DENY`，阻断项包括项目状态、所有权、会话、conformance、Controller 兼容性和契约协商未验证。Runtime 按 [接口契约](R2_RUNTIME_INTERFACE_CONTRACT.md) 完成实现、审计并获授权前，`start` / `resume` 保持 `BLOCKED`。生产激活、活动策略迁移与 OMA 源码修改仍需单独授权。
