# 开发状态

最后复核：2026-12-14。当前分支：`feature/r2-hardening`。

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
| R2-C 可配置角色路由 | DESIGN_PASS_PENDING_IMPLEMENTATION | 4A-1 设计 PASS（五轮只读复审，绑定 `c11ef7a`，`ACCEPT_WITH_LIMITATIONS`）；未实现、未改变运行时行为；4A-2 约束集外置可开工 |
| Runtime 配置权威 | DRIFT_CONFIRMED | 只读审计确认执行期路由来自 `routes.py` 代码常量，权威 `ROUTING.yaml`/`MODEL_REGISTRY.yaml` 不参与执行；Runtime 快照与活动副本哈希不同 |
| 已验证代码提交 | `f4189a696a54c2123dfb2d41f05b1f86acb5ad94` | gate/契约硬化、conformance identity/issues 交叉校验、artifact 发布守卫前移、conformance 报告脱敏与格式校验、可配置角色路由设计冻结 |
| 当前树验证 | PASS（代码 revision `f4189a6`） | Slurm job `3550483`：Rust 13 unit + 18 CLI + 3 exit-code，Python 34 项，release 与隔离 smoke PASS；binary `fd2281f8...ecf5d`，manifest `4ff91cb9...9d4d` |
| 当前独立审查 | 代码：`ACCEPT_WITH_LIMITATIONS`（绑定 `e799419`，第二轮复审）；其 P2/P3 修复在 `f4189a6` 并通过 Slurm，但修复 diff 尚未单独复审。设计：4A-1 `PASS`（绑定 `c11ef7a`，`ACCEPT_WITH_LIMITATIONS`，3 项文档精度残留已修） | 第一轮绑定 `13cb5db`；历史 PASS 绑定 `dfca42e` / `e28733a`，均不能转移。复审未执行构建/测试，测试证据归属 Slurm job `3550483` |
| Production activation | NOT_AUTHORIZED | 不启动 Runtime、不派发模型、不更改生产插件或活动策略 |
| 下一阶段 | R2-C / 4A-2：约束集外置与 Registry 解析器（随后 4A-3 Profile 解析） | 4A-1 已 PASS 并绑定 `c11ef7a`；所有代码改动须经 Slurm 验证。批次 4B 真实 Runtime 纵切片仍需 `allow_oma_patch` 或维护方分支 |

本表是当前状态汇总。R0 能力细节见 [架构审计](R0_AUDIT_AND_ARCHITECTURE.md)，CLI 证据见 [兼容性矩阵](AGYCOLLAB_CLI_COMPATIBILITY_MATRIX.md)，Runtime 差异见 [conformance gap](V4.2_RUNTIME_CONFORMANCE_GAP.md)，测试和审查 provenance 见 [验证记录](VALIDATION_EVIDENCE.md) 与 [R1 审查记录](AGYCOLLAB_R1_INDEPENDENT_REVIEW.md)。

`Runtime binding PASS` 不等于 `Runtime conformance PASS`。实际 CLI 当前返回 `DENY`，阻断项包括项目状态、所有权、会话、conformance、Controller 兼容性和契约协商未验证。Runtime 按 [接口契约](R2_RUNTIME_INTERFACE_CONTRACT.md) 完成实现、审计并获授权前，`start` / `resume` 保持 `BLOCKED`。生产激活、活动策略迁移与 OMA 源码修改仍需单独授权。

## R2-C / Batch 4A 交付物

| 文档 | 内容 |
|---|---|
| [可配置角色路由架构](AGYFLOW_ROLE_CONFIGURATION_ARCHITECTURE.md) | 七个配置维度、优先级、有效配置、授权模型、M1–M10 不可配置约束、职责边界、实施阶段 |
| [Profile Schema 规格](AGYFLOW_PROFILE_SCHEMA_SPEC.md) | 全局 schema 2、Profile、项目选择、约束集、角色槽位、回退链、校验流水线、指纹算法、错误码 |
| [CLI 覆盖契约](AGYFLOW_CLI_OVERRIDE_CONTRACT.md) | 授权/诊断命令分类、覆盖语法、退出码、JSON 信封、逐命令规格、脱敏与兼容性 |
| [Runtime 配置兼容性](AGYFLOW_RUNTIME_CONFIGURATION_COMPATIBILITY.md) | 只读审计证据、所有权矩阵、路由漂移、C1–C10 前置条件、风险与验收 |
| [角色路由验证矩阵](AGYFLOW_ROLE_ROUTING_VALIDATION_MATRIX.md) | 现有基线、CFG-* 约束映射、负例测试计划、跨语言指纹向量、放行条件 |

冻结结论：

- Profile 是**选择**，`ROUTING.yaml` 是**授权**；无授权记录的 Profile 只能是 `NOT_AUTHORIZED`。
- 有效配置指纹必须绑定 Profile、策略、约束集与最终角色绑定。
- 授权命令不接受模型/effort 覆盖；诊断命令覆盖必须带 `--dry-run`。
- 现有执行期路由来自 Runtime `src/oma/routes.py` 常量，权威 YAML 不参与执行；因此在 Runtime 契约 v2 前，Profile 只能是诊断对象。
- 本阶段零代码、零配置、零 Runtime 修改；`gate`/`start`/`resume` 行为不变。
