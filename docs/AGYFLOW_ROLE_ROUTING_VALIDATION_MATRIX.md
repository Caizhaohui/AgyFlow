# AgyFlow 角色路由验证矩阵

状态：`DESIGN_FROZEN_4A`。

本文件把架构约束转成可执行的验证项。它同时是**实现验收清单**与**现有覆盖基线**：标 `IMPLEMENTED` 的项已有代码与测试；标 `DESIGNED` 的项属于 4A-2/4A-3 待实现；标 `RUNTIME_REQUIRED` 的项必须等 Runtime 授权后才有真实证据。

配套：[架构](AGYFLOW_ROLE_CONFIGURATION_ARCHITECTURE.md)、[Schema](AGYFLOW_PROFILE_SCHEMA_SPEC.md)、[CLI 契约](AGYFLOW_CLI_OVERRIDE_CONTRACT.md)、[Runtime 兼容性](AGYFLOW_RUNTIME_CONFIGURATION_COMPATIBILITY.md)。

## 1. 术语

| 标记 | 含义 |
|---|---|
| 强制点 `A` | AgyFlow 校验器拒绝 |
| 强制点 `R` | Runtime 事务内复核 |
| 强制点 `A+R` | 两层都必须拒绝，单层不足 |
| `IMPLEMENTED` | 当前 `e799419` 已有代码与测试 |
| `DESIGNED` | 本阶段冻结，待实现 |
| `RUNTIME_REQUIRED` | 依赖 Runtime 修改，需授权 |

## 2. 现有覆盖基线（IMPLEMENTED）

以下为硬化分支已具备并已由 Slurm job `3520333`（`e799419`）验证的控制项。保留它们是为了防止 Profile 实现造成回归。

| ID | 控制 | 代码 | 现有测试 |
|---|---|---|---|
| BASE-01 | 策略版本必须 4.2、含独立审查声明 | `policy.rs:99-104` | `policy_accepts_structure_and_fingerprints_inputs` |
| BASE-02 | 四文件指纹可重算且与期望值一致（可选 pin） | `policy.rs:94-112` | 同上 |
| BASE-03 | Registry schema/version、授权 key 全集、排除规则 | `policy.rs:177-226` | `registry_effort_policy_version_and_independence_are_required` |
| BASE-04 | 六个授权角色 + 四个复杂度层级 | `policy.rs:228-302` | `rejects_unauthorized_route_shapes` |
| BASE-05 | Architect `effort: high` | `policy.rs:259-265` | `registry_effort_policy_version_and_independence_are_required` |
| BASE-06 | 非法 Routing 不回显角色键 | `policy.rs:138-144` | `global_xdg_config_wins_and_unknown_values_are_not_echoed` |
| BASE-07 | 未知/未授权角色阻断 | `gate.rs:67-76,138-151` | `contract_is_deterministic_and_unknown_roles_are_rejected` |
| BASE-08 | 授权命令拒绝 `--policy-dir` | `cli.rs:158-165` | `v42_candidate_package_validates_with_explicit_policy_dir` |
| BASE-09 | `policy` 在 binding FAIL 时退出 2 | `cli.rs:187-191` | `gate_fails_closed_until_runtime_contract_exists` |
| BASE-10 | Runtime binding 需 release/audit revision，拒绝 symlink | `runtime.rs:65-101` | `status_keeps_missing_or_unqueryable_runtime_unknown` |
| BASE-11 | 门禁 conformance 身份、issues、revision 交叉校验 | `gate.rs:245-289` | `runtime_inconsistencies_are_blocked` |
| BASE-12 | 门禁兼容性与契约协商 | `gate.rs:291-330` | `gate_fails_closed_until_runtime_contract_exists` |
| BASE-13 | JSON 解析错误写失败返回 2 | `main.rs` | `cli_exit_codes.rs` |
| BASE-14 | 迁移进程扫描 `/proc`、wrapper 解释器、恢复 marker | `policy_migration.py`、`migrate_policy_v42.sh` | Python 34 项 |

## 3. 角色与 Controller 约束

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-ROLE-01 | 槽位名必须属于 Role Registry | `ROLE_UNKNOWN` | A | DESIGNED |
| CFG-ROLE-02 | `KNOWN_NOT_AUTHORIZED` 槽位不可绑定 | `ROLE_NOT_AUTHORIZED` | A | DESIGNED |
| CFG-ROLE-03 | 六个必需槽位必须齐全 | `ROLE_BINDING_MISSING` | A | DESIGNED |
| CFG-ROLE-04 | Controller Agent 必须为 `agy` | `CONTROLLER_EXCLUSIVITY_VIOLATION` | A+R | DESIGNED |
| CFG-ROLE-05 | Controller 恰好一个绑定 | `CONTROLLER_EXCLUSIVITY_VIOLATION` | A | DESIGNED |
| CFG-ROLE-06 | Controller 无回退 | `CONTROLLER_FALLBACK_FORBIDDEN` | A+R | DESIGNED |
| CFG-ROLE-07 | Scientist 无升级 | `ESCALATION_FORBIDDEN` | A+R | DESIGNED |
| CFG-ROLE-08 | 未知槽位不得回显原始键 | — | A | DESIGNED（沿用 BASE-06 语义） |

## 4. Agent、Provider、模型

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-MODEL-01 | Agent 必须在内置注册表 | `AGENT_UNREGISTERED` | A | DESIGNED |
| CFG-MODEL-02 | Agent 必须与 Registry 条目 `cli` 一致 | `AGENT_CLI_MISMATCH` | A | DESIGNED |
| CFG-MODEL-03 | Provider 必须等于 Registry `provider` | `PROVIDER_MISMATCH` | A | DESIGNED |
| CFG-MODEL-04 | 排除 Provider 一律拒绝（cursor、`*-free`、go、omo、pi、非 flash DeepSeek） | `PROVIDER_EXCLUDED` | A | DESIGNED（BASE-03 部分覆盖） |
| CFG-MODEL-05 | 模型必须用 Registry key，禁止原始 `model_id` | `MODEL_UNKNOWN` / `PROFILE_UNKNOWN_FIELD` | A | DESIGNED |
| CFG-MODEL-06 | 模型必须 `enabled = true` | `MODEL_DISABLED` | A | DESIGNED（BASE-03 已覆盖 Registry 侧） |
| CFG-MODEL-07 | `model_id` 必须通过安全字符与前缀检查 | `MODEL_ID_UNSAFE` | A | DESIGNED（`safe_model_id` 已存在） |
| CFG-MODEL-08 | `authorization_scope` 必须覆盖槽位 | `MODEL_NOT_AUTHORIZED_FOR_ROLE` | A | DESIGNED |
| CFG-MODEL-09 | 同一 Profile 内主绑定不得重复 | `MODEL_DUPLICATE_BINDING` | A | DESIGNED |

## 5. effort

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-EFFORT-01 | Architect 必须 `high` | `EFFORT_CONSTRAINT_CONFLICT` | A+R | DESIGNED（BASE-05 结构侧） |
| CFG-EFFORT-02 | Reviewer routine/critical 必须 `high` | `EFFORT_CONSTRAINT_CONFLICT` | A+R | DESIGNED |
| CFG-EFFORT-03 | Controller 必须 `medium` | `EFFORT_CONSTRAINT_CONFLICT` | A | DESIGNED |
| CFG-EFFORT-04 | Scientist 必须 `high` | `EFFORT_CONSTRAINT_CONFLICT` | A | DESIGNED |
| CFG-EFFORT-05 | effort 必须在 `supported_efforts` 内 | `EFFORT_UNSUPPORTED` | A | DESIGNED |
| CFG-EFFORT-06 | `EFFORT_UNVERIFIED` 模型不得声明显式 effort | `EFFORT_UNSUPPORTED` | A | DESIGNED |
| CFG-EFFORT-07 | 要求 `effort_control` 能力时 Agent 必须 VERIFIED | `CAPABILITY_UNVERIFIED` | A | DESIGNED |

## 6. 回退链

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-FB-01 | Developer 回退 ≤ 2 | `FALLBACK_CHAIN_TOO_LONG` | A+R | DESIGNED |
| CFG-FB-02 | 第 1 回退必须是 `google` Provider 的 opencode 绑定 | `FALLBACK_UNAUTHORIZED` | A | DESIGNED |
| CFG-FB-03 | 第 2 回退必须是 `deepseek/deepseek-flash` | `FALLBACK_UNAUTHORIZED` | A+R | DESIGNED |
| CFG-FB-04 | 回退候选必须 `fallback_eligible` | `FALLBACK_UNAUTHORIZED` | A | DESIGNED |
| CFG-FB-05 | 回退候选必须满足与主绑定相同的能力与安全约束 | `FALLBACK_UNAUTHORIZED` | A | DESIGNED |
| CFG-FB-06 | Reviewer 回退必须非 GPT 家族 | `REVIEWER_FALLBACK_MUST_BE_NON_GPT` | A+R | DESIGNED |
| CFG-FB-07 | 回退顺序即优先级，不允许重复或占位 | `FALLBACK_DUPLICATE` | A | DESIGNED |
| CFG-FB-08 | 全部候选不可用 → DENY/暂停，禁止未授权付费切换 | `FALLBACK_EXHAUSTED` | A+R | DESIGNED |

## 7. 能力

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-CAP-01 | 能力名必须在固定词汇表 | `CAPABILITY_MISSING` | A | DESIGNED |
| CFG-CAP-02 | 能力下限必须由 VERIFIED 能力满足 | `CAPABILITY_UNVERIFIED` | A | DESIGNED |
| CFG-CAP-03 | `DECLARED` 不满足下限 | `CAPABILITY_UNVERIFIED` | A | DESIGNED |
| CFG-CAP-04 | `session_ref` / `tool_permissions` 未验证时相关角色 BLOCKED | `CAPABILITY_UNVERIFIED` | A | DESIGNED |

## 8. 预算与并发

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-LIM-01 | `max_attempts ∈ [1,4]` | `BUDGET_EXCEEDS_CEILING` | A+R | DESIGNED |
| CFG-LIM-02 | `max_repair_rounds ∈ [0,3]` | `BUDGET_EXCEEDS_CEILING` | A+R | DESIGNED |
| CFG-LIM-03 | `concurrency ≤ 全局 max_concurrent` | `CONCURRENCY_EXCEEDS_CEILING` | A+R | DESIGNED |
| CFG-LIM-04 | Controller 并发恒为 1 | `CONCURRENCY_EXCEEDS_CEILING` | A | DESIGNED |
| CFG-LIM-05 | GLM 池绑定并发 ≤ 1 | `CONCURRENCY_EXCEEDS_CEILING` | A | DESIGNED |
| CFG-LIM-06 | `timeout_s ∈ [60,3600]`，Controller ≤ 1800 | `TIMEOUT_OUT_OF_RANGE` | A | DESIGNED |
| CFG-LIM-07 | Profile 不得声明货币预算或配额豁免 | `PROFILE_UNKNOWN_FIELD` | A | DESIGNED |

## 9. 配置解析与来源

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-CFG-01 | 未知字段/段必须失败 | `PROFILE_UNKNOWN_FIELD` | A | DESIGNED |
| CFG-CFG-02 | 同优先级冲突必须失败 | `CONFIG_SOURCE_CONFLICT` | A | DESIGNED |
| CFG-CFG-03 | 高优先级不得静默改写违反约束的值 | `*_CONSTRAINT_CONFLICT` | A | DESIGNED |
| CFG-CFG-04 | `schema = 2` 对旧二进制结构化拒绝 | `PROFILE_CONFIG_INVALID` | A | DESIGNED |
| CFG-CFG-05 | Profile 名称合法且与文件名一致 | `PROFILE_NAME_INVALID` | A | DESIGNED |
| CFG-CFG-06 | 文件 ≤64 KiB、UTF-8、无 BOM | `PROFILE_SCHEMA_INVALID` | A | DESIGNED |
| CFG-CFG-07 | 拒绝符号链接与非普通文件 | `PROFILE_PATH_INVALID` | A | DESIGNED |
| CFG-CFG-08 | 项目选择文件不得逃逸工作树 | `PROJECT_PROFILE_NOT_ALLOWED` | A | DESIGNED |
| CFG-CFG-09 | 项目只能选择允许的 Profile | `PROFILE_NOT_ALLOWED_FOR_PROJECT` | A | DESIGNED |
| CFG-CFG-10 | 固定指纹不匹配即失败 | `PROFILE_FINGERPRINT_MISMATCH` | A | DESIGNED |
| CFG-CFG-11 | 四个复杂度层级与六个角色仍由 `ROUTING.yaml` 授权 | `ROLE_NOT_AUTHORIZED` | A | IMPLEMENTED（BASE-04） |

## 10. CLI 与授权

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-CLI-01 | 授权命令拒绝模型覆盖 | `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION` | A | DESIGNED |
| CFG-CLI-02 | 授权命令拒绝 effort 覆盖 | `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION` | A | DESIGNED |
| CFG-CLI-03 | 授权命令只接受与解析一致的 `--profile` | `PROFILE_OVERRIDE_NOT_ALLOWED` | A | DESIGNED |
| CFG-CLI-04 | 无解析结果时 `--profile` 失败 | `PROFILE_NOT_RESOLVED` | A | DESIGNED |
| CFG-CLI-05 | 诊断命令覆盖必须带 `--dry-run` | `DRY_RUN_REQUIRED_FOR_OVERRIDE` | A | DESIGNED |
| CFG-CLI-06 | 覆盖语法非法 | `OVERRIDE_SYNTAX_INVALID` | A | DESIGNED |
| CFG-CLI-07 | 覆盖不得指定 Agent/Provider/原始模型 | `OVERRIDE_FIELD_NOT_ALLOWED` | A | DESIGNED |
| CFG-CLI-08 | 诊断命令 PASS 不等于可派发（`binding = NOT_BOUND`） | — | A | DESIGNED |
| CFG-CLI-09 | 现有命令与 JSON 键不回归 | — | A | DESIGNED（回归测试） |

## 11. Runtime 绑定

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-RT-01 | Effective Configuration 未绑定时 `gate` DENY | `PROFILE_UNBOUND` | A | DESIGNED |
| CFG-RT-02 | 有效配置指纹不一致时 DENY | `RUNTIME_EFFECTIVE_CONFIG_MISMATCH` | A+R | RUNTIME_REQUIRED |
| CFG-RT-03 | 逐角色绑定漂移即 DRIFT | `RUNTIME_CONFORMANCE_DRIFT` | A+R | RUNTIME_REQUIRED |
| CFG-RT-04 | 未知角色/模型在 Runtime 侧 fail closed | `ROUTE_UNAUTHORIZED` | R | RUNTIME_REQUIRED |
| CFG-RT-05 | dispatch 持久化策略指纹与有效配置指纹 | — | R | RUNTIME_REQUIRED |
| CFG-RT-06 | 同一项目不同 worktree 的有效配置分别绑定 | `WORKTREE_CONFIG_MISMATCH` | A+R | RUNTIME_REQUIRED |

## 12. 负例测试计划

新增 fixture 必须隔离：临时 `HOME`、临时 `XDG_CONFIG_HOME`、临时策略目录、临时 git 工作树。不得读取生产配置或 Runtime。

| 测试文件 | 覆盖 | 关键负例 |
|---|---|---|
| `tests/profile_schema.rs` | Schema 与解析 | 未知字段、未知版本、超大文件、BOM、符号链接、重复键、类型错误 |
| `tests/profile_roles.rs` | 角色与 Controller | 未知槽位、未授权槽位、两个 Controller、Controller 回退、Controller 非 agy |
| `tests/profile_models.rs` | 模型与 Provider | 未注册 Agent、Provider 不符、原始 model_id、disabled 模型、排除 Provider、scope 不含槽位 |
| `tests/profile_effort.rs` | effort 与能力 | Architect 省略 high、OpenCode 声明显式 effort、`DECLARED` 冒充 VERIFIED |
| `tests/profile_fallbacks.rs` | 回退链 | 三级回退、错误第 1 回退、DeepSeek 非 flash、GPT 评审回退、候选重复 |
| `tests/profile_precedence.rs` | 合并与 provenance | 同层冲突、CLI 覆盖被约束拒绝、遮蔽链完整、指纹可复现 |
| `tests/cli_config.rs` | CLI 契约 | `config validate/show/explain`、四个 list、`--dry-run` 缺失、JSON 键稳定 |
| `tests/cli_authorization_overrides.rs` | 授权命令 | 三类覆盖被拒、`--profile` 不一致、退出码 2、`gate` 仍 DENY |
| `tests/profile_fingerprint_vectors.rs` | 指纹 | 跨语言共享向量、键序、整数、缺失字段、长度分帧 |

每个负例必须断言：退出码、稳定错误码、JSON 中存在/不存在特定键。仅断言「非零退出」不合格。

## 13. 跨语言指纹向量

Rust 与 Python 实现必须共享同一组测试向量，至少覆盖：

1. 最小合法配置（单角色）。
2. 全角色 + 两级回退。
3. 键序不同的等价输入 → 相同指纹。
4. 只差一个 effort → 不同指纹。
5. 只差 `description`（不参与指纹）→ 相同指纹。
6. 只差 `provenance`（不参与指纹）→ 相同指纹。
7. 整数边界（1/4、0/3、60/3600）。
8. 非 ASCII 路径与描述（描述不参与，路径不参与）。
9. 长度前缀歧义（`["ab","c"]` vs `["a","bc"]`）→ 不同指纹。

向量文件置于仓库并由两侧测试共同读取，避免手抄。

## 14. 覆盖记账与放行条件

| 阶段 | 必须全部通过 | 不得放行 |
|---|---|---|
| 4A-1（当前） | 五份文档 + 只读复审 | 任何代码或配置改动 |
| 4A-2 | BASE-01…14 不回归；CFG-CFG-11 不变 | 未覆盖 M1–M10 |
| 4A-3 | CFG-ROLE/MODEL/EFFORT/FB/CAP/LIM/CFG/CLI 全绿 | 任一负例仅断言「非零退出」 |
| 4A-4 | 授权记录与策略/Profile 指纹双向绑定 | 无授权的 Profile 进入 `AUTHORIZED` |
| 4B | CFG-RT-01…06 + 真实只读纵切片 | `start`/`resume` 变为可用 |
| 4C | ownership/session 端到端 + 故障矩阵 | 未经独立复审的 `ALLOW` |

当前事实：Profile 相关项全部 `DESIGNED`；`RUNTIME_REQUIRED` 项全部未实现。因此 4A-1 的交付是**契约冻结**，不是能力上线。
