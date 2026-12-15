# 开发状态

最后复核：2026-12-15。当前分支：`feature/r2-hardening`。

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
| R2-C 可配置角色路由 | 4A_3_COMMANDS_VERIFIED | 4A-1 设计 PASS（绑定 `c11ef7a`）；4A-2 已关闭（`c97b047`）；4A-3.1 实现 Profile 文档层（`src/profile.rs`：严格 TOML 解析、关闭字段集、64 KiB 上限、UTF-8/BOM 检查、`NOFOLLOW` 读取、Schema §7.1 规范化指纹）并接线 `config validate` 的结构阶段；两轮独立复审完成：首轮 `AMEND_REQUIRED` → 修复（`a1bb2ae`）→ 复核 `ACCEPT_WITH_LIMITATIONS` → 收尾（`608ec6b`，Slurm `3551919`）关闭；4A-3.2 resolver 已实现并关闭：五轮独立复审（两轮 `ACCEPT_WITH_LIMITATIONS` + 两轮 `AMEND_REQUIRED` + 最终 `ACCEPT_WITH_LIMITATIONS`，0 个 P2），最终验证 `b8b0387`/Slurm `3552725`；余下 6 项 P3 随 4A-3.3 处理。4A-3.3 已把命令层接到 resolver：`config validate` 执行完整流水线并以 `AUTHORIZED` 为 0 的唯一条件，`config show`/`explain --field` 复用同一信封与退出谓词（explain 只接受叶子字段），`profiles list` 逐条解析并交给 resolver，`models list` 过滤 Registry 并在过滤前脱敏不安全标识符，`roles`/`agents list` 分别输出内嵌约束集与冻结 Agent 表（最终 `5984036`/Slurm `3553349`：82 单元 / 30 CLI / 3 退出码 / 34 Python）。三轮独立复审均为 `ACCEPT_WITH_LIMITATIONS`（0 个 P1/P2；3 个 P2 已关闭，余下 3 项 P3（`agents.<cli>` 分支无测试、`binding_source` 无 provenance、`RESOLVE`/越界下标与 list 形状缺断言）随覆盖选项增量）。4A-3.4 已接线覆盖选项、全局 `schema = 2`、项目选择与 `doctor --profile`，并把 3 个遗留 P3（`agents.<cli>` 分支、`binding_source` provenance、`RESOLVE`/越界下标断言）一并关闭；首轮独立 Codex CLI 复审（A1，`2e2fe6e`/Slurm `3558170`：89 单元 / 42 CLI / 3 退出码 / 34 Python）判 `AMEND_REQUIRED`（0 个 P1；4 个 P2 + 3 个 P3），修复轮已实现 `checked_profile` 复用、全局配置/Profile 分量 `NOFOLLOW`、无覆盖基线 provenance 与覆盖归因、闩锁先于选择 I/O、Clap 文本/JSON 脱敏、全局配置错误覆盖与门禁/doctor 强断言，完整 Slurm 验证为 `ca965bf`/`3558527`（91 单元 / 46 CLI / 3 退出码 / 34 Python，binary `7e0e572b…64a5`，manifest `f392a763…e5dd`）；第二轮独立 Codex CLI 复审（`ca965bf`/`3558527`）仍判 `AMEND_REQUIRED`（0 个 P1；4 个 P2 + 4 个 P3），修复（`profiles_report` 复用缓存、原始路径分量校验、非 UTF-8 映射、闩锁先于覆盖解析、前任原始 stdout 夹具）与 4A-4 规范/矩阵澄清（最终绑定 M1–M10、Runtime v2 全记录集复核与唯一 reason、共享 `worktree_id`、删除与 `REVOKED` 区分）已由 `e516657`/Slurm `3558606` 验证（91 单元 / 47 CLI / 3 退出码 / 34 Python，binary `489ae82d…9306f`，manifest `9dcf7b4b…c82933`）；独立第三轮复审待执行，重审通过前不得记为 `ACCEPT*`。`gate`/`start`/`resume` 仍为 `DENY`/`BLOCKED`，`binding` 恒为 `NOT_BOUND` |
| R2-C 授权记录（4A-4） | DESIGNED / PENDING_APPROVAL | 采用独立 `authorizations/*.toml` 方案：记录绑定 Profile/策略/约束集指纹、`project_id`、可选 `worktree_id`、有效期与撤销列表；`AUTHORIZED` 以 `validation = PASS` 与记录集全局前置条件（全目录结构合法、无重复 id、无重叠/多记录歧义）为强制门，至多一条生效记录贡献并进入信封；逐槽位仅替换主模型等值，不放宽 M1–M10 与 Registry 授权范围；无签名（信任边界已声明）；七个追加诊断码（`INVALID > DUPLICATE > AMBIGUOUS > REVOKED > NOT_YET_VALID > EXPIRED > MISMATCH`）待批准，不进入 Runtime v1 词表。本批次未创建记录、未改授权入口 |
| Runtime 配置权威 | DRIFT_CONFIRMED | 只读审计确认执行期路由来自 `routes.py` 代码常量，权威 `ROUTING.yaml`/`MODEL_REGISTRY.yaml` 不参与执行；Runtime 快照与活动副本哈希不同 |
| 已验证代码提交 | `e516657` | 上述 R2-B 硬化 + 4A-2（约束集嵌入、Registry 解析与授权匹配外置、排除归一化与身份等式，`c97b047` 关闭）+ 4A-3.1 Profile 文档解析与规范化指纹（两轮复审修复）+ 4A-3.2 resolver（授权谓词、E1–E5、回退/能力/参数/provenance/有效配置指纹）+ 4A-3.3 命令层（完整流水线、`show`/`explain`、四个 `list`）+ 4A-3.4 覆盖层、项目选择、全局 `schema = 2`、`doctor --profile`、A1 修复（`e7fb1f4`/`ca965bf`）与第二轮修复（`8efb180`：列表复用 `checked_profile`、原始路径分量校验、非 UTF-8 映射、闩锁先于覆盖解析、前任 stdout 夹具）及测试收尾（`c377dd0`/`e516657`）；4A-1 设计文档绑定 `c11ef7a` |
| 当前树验证 | PASS（代码 revision `e516657`） | Slurm job `3558606`：格式、Clippy、Rust 91 unit + 47 CLI + 3 exit-code、Python 34 项、release、隔离 smoke 与 artifact manifest 全部 PASS；binary `489ae82d...9306f`，manifest `9dcf7b4b...c82933`。中间失败作业如实保留：`3558591`（`8efb180` 测试编译失败与死代码）由 `c377dd0` 修复；`3558595`（`c377dd0` CLI 46/47，前任 stdout 夹具策略指纹未替换）由 `e516657` 修复。此前 `3558170`（`2e2fe6e`）与 `3558527`（`ca965bf`）为完整通过作业。4A-3.4 中间失败作业如实保留：`3557850`（选择文件 fixture 缺少 `project.toml`）、`3557851`/`3557852`（符号链接 `project.toml` 复制顺序与内容）、`3557856`（Clippy：大 `Err` 变体、8 参数函数、测试 `unwrap`）、`3557862`（`gate` 选择缺陷仍期望精确指纹码）；修复后 `3557858`/`3557864`/`3557870`/`3557877` 通过，`3557867`（`89673ff`）、`3557872`（`582dead`）、`3557890`（`273bd2e`）、`3557895`（`7563295`）与 `3558170`（`2e2fe6e`）亦为完整通过作业。4A-3.1 的三个中间失败作业如实保留：`3551717`（Clippy 3 处）、`3551722`（`toml::Value::from_str` 误把文档当值，11 个 Profile 测试失败）与 `3551732`（缺失 Profile 被误报为 `PROFILE_PATH_INVALID`，CLI 20/21），均未产生产物；修复提交为 `ca536d4`、`93d80da`、`901fcf7`、`a1bb2ae`、`608ec6b`；4A-3.2 中间失败 `3551942`/`3551948`/`3551954` 与复审修复的 `3552270`/`3552287`/`3552306`/`3552459`/`3552467`/`3552513`/`3552721` 亦未产生产物；4A-3.3 中间失败 `3552943`（`RoleEntry` 借用生命周期）、`3552950`（Clippy 两处）、`3552956`（`AUTHORIZED_SLOTS.contains` 借用）、`3553212`（未使用绑定）、`3553225`（explain fixture 名称）、`3553329`（数组叶子测试槽位）均如实保留；早于实现的 `3552881`（脚本归档 HEAD，验证 `505b9b2`）与通过的 `3552963`（`2709526`）亦记录在案 |
| 当前独立审查 | 代码：`ACCEPT_WITH_LIMITATIONS`（绑定 `e799419`，第二轮复审）；`f4189a6` 的修复 diff 未单独复审。4A-2 增量 1：`ACCEPT_WITH_LIMITATIONS`（绑定 `9ee2655`，2 项 P2 + 4 项 P3 已在 `58c7a69` 闭合）；增量 2：`ACCEPT_WITH_LIMITATIONS`（绑定 `58c7a69`，2 项 P2 + 4 项 P3）；`b4a4c67` 复审留有排除归一化与 reviewer 身份谓词两项，已由 `1d73ef0` 修复并复审为 `ACCEPT`（4 个 P3）；`d882056` 与 `c97b047` 处理其 P3 并复审为 `ACCEPT`（1 个措辞 P3），4A-2 已关闭。4A-3.1：`AMEND_REQUIRED`（`901fcf7`）→ 修复 → `ACCEPT_WITH_LIMITATIONS`（`a1bb2ae`）→ 收尾一致性检查通过并关闭（`608ec6b`）。4A-3.2：resolver 已实现；首轮复审 `ACCEPT_WITH_LIMITATIONS`（4 个 P2 + 7 个 P3）→ 修复 `709eb1b`/`3552182`；第二轮复审 `ACCEPT_WITH_LIMITATIONS`（0 FAIL/P1；3 个 P2 + 8 个 P3）→ 修复 `a7d49dd`/`3552319`；第三轮复审 `AMEND_REQUIRED`（2 个 P2：`Policy` 可伪造、矩阵覆盖声明不实）→ 修复 `964fafa`/`3552534`；第四轮复审 `AMEND_REQUIRED`（`Policy` 字段仍可改写、6 处映射无专属断言）→ 修复 `b8b0387`/`3552725`；第五轮复核 `ACCEPT_WITH_LIMITATIONS`（0 个 P2；6 个 P3 随 4A-3.3），4A-3.2 关闭。4A-3.3：命令层已实现并验证（`5984036`/`3553349`），三轮独立复审 `ACCEPT_WITH_LIMITATIONS`（0 个 P1/P2；P2 为 explain 退出码、`--role` 下的 `MODEL_ID_UNSAFE`、数组叶子不可解释，均已关闭；余下 3 项 P3（`agents.<cli>` 分支无测试、`binding_source` 无 provenance、`RESOLVE`/越界下标与 list 形状缺断言）随覆盖选项增量）。设计：4A-1 `PASS`（绑定 `c11ef7a`，`ACCEPT_WITH_LIMITATIONS`，3 项文档精度残留已修）。4A-3.4：已实现并验证（`2e2fe6e`/`3558170`）；独立复审被工作区子代理额度阻断（2026-12-15），已完成内部审计并修复 3 项（选择名称文法、重复允许列表项、`doctor --profile` 未解析仍退出 0），**复审前不得记为 `ACCEPT*`**。4A-3.4 A1 修复轮：独立 Codex CLI 首轮 `AMEND_REQUIRED`（4 P2 + 3 P3），修复代码与规范/矩阵修订已通过完整 Slurm `ca965bf`/`3558527`；第二轮独立 Codex CLI 复审仍判 `AMEND_REQUIRED`（4 P2 + 4 P3），修复与测试收尾已通过完整 Slurm `e516657`/`3558606`，待第三轮独立重审。4A-4：规范与矩阵已修订（`validation` 全局门、记录集全局前置条件、单记录贡献、单记录信封、七码优先级、共享 `worktree_id` 派生与 Runtime v2 全记录集复核/唯一 reason 映射），待独立复审与批准，未实现 | 第一轮绑定 `13cb5db`；历史 PASS 绑定 `dfca42e` / `e28733a`，均不能转移。复审未执行构建/测试，测试证据归属 Slurm job `3551505` / `3551575` / `3551627` / `3551652` / `3551672` / `3551742` / `3551785` / `3551919` / `3551965` / `3552182` / `3552319` / `3552534` / `3552725` / `3552986` / `3553254` / `3553349` |
| Production activation | NOT_AUTHORIZED | 不启动 Runtime、不派发模型、不更改生产插件或活动策略 |
| 下一阶段 | 4A-3.4 重审 → 4A-4 批准与实现 → 4B 隔离只读纵切片 | 4A-3.1 已关闭（`608ec6b`）；4A-3.2 已关闭（`b8b0387`/`3552725`）；4A-3.3 已关闭（`5984036`/`3553349`）；4A-3.4 第二轮修复已完整 Slurm 验证（`e516657`/`3558606`），待第三轮独立 Codex CLI 重审；4A-4 规范与矩阵已修订（七个追加诊断码）待批准；4B 已获隔离 OMA 分支/只读接口/测试授权（`allow_oma_patch` 等），隔离候选分支 `feature/v4.2-readonly-contract` 提交 `2052d3e` 待独立复审，生产修改仍禁止 |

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
| [CLI 覆盖验证报告](AGYFLOW_CLI_OVERRIDE_VALIDATION_REPORT.md) | CFG-CLI-01…10 的接线、语法词表、优先级、强制约束与指纹证据 |
| [Profile 选择验证报告](AGYFLOW_PROFILE_SELECTION_VALIDATION_REPORT.md) | 全局 schema 2、项目选择文件、安全打开、指纹固定、来源审计、门禁行为 |
| [授权记录规范](AGYFLOW_AUTHORIZATION_RECORD_SPEC.md) | 4A-4 设计：形态选择、字段、逐槽位谓词、不可放宽约束、撤销/到期、TOCTOU、实施计划 |
| [授权绑定验证矩阵](AGYFLOW_AUTHORIZATION_BINDING_VALIDATION_MATRIX.md) | 33 条已落地前置 + 37 条记录绑定断言 + 缺口与阻塞 |
| [Batch 4A 剩余工作报告](AGYFLOW_BATCH4A_REMAINING_WORK_REPORT.md) | 批次状态、批准项、阻塞项、不变量与下一步 |

冻结结论：

- Profile 是**选择**，`ROUTING.yaml` 是**授权**；无授权记录的 Profile 只能是 `NOT_AUTHORIZED`。
- 有效配置指纹必须绑定 Profile、策略、约束集与最终角色绑定。
- 授权命令不接受模型/effort 覆盖；诊断命令覆盖必须带 `--dry-run`。
- 现有执行期路由来自 Runtime `src/oma/routes.py` 常量，权威 YAML 不参与执行；因此在 Runtime 契约 v2 前，Profile 只能是诊断对象。
- 4A-1 设计阶段零代码、零配置、零 Runtime 修改；4A-2 起仅新增嵌入式约束集与单元测试，活动策略、Runtime 与 `gate`/`start`/`resume` 行为不变。
