# AgyFlow 角色路由验证矩阵

状态：`DESIGN_FROZEN_4A`。

本文件把架构约束转成可执行的验证项。它同时是**实现验收清单**与**现有覆盖基线**：标 `IMPLEMENTED` 的项已有代码与测试；标 `DESIGNED` 的项属于 4A-2/4A-3 待实现；标 `RUNTIME_REQUIRED` 的项必须等 Runtime 授权后才有真实证据。

配套：[架构](AGYFLOW_ROLE_CONFIGURATION_ARCHITECTURE.md)、[Schema](AGYFLOW_PROFILE_SCHEMA_SPEC.md)、[CLI 契约](AGYFLOW_CLI_OVERRIDE_CONTRACT.md)、[Runtime 兼容性](AGYFLOW_RUNTIME_CONFIGURATION_COMPATIBILITY.md)。

**错误码权威**：[Schema §8](AGYFLOW_PROFILE_SCHEMA_SPEC.md#8-错误码)。本文件不定义新码；出现不一致时以 Schema §8 为准并触发一次复审。

## 1. 术语

| 标记 | 含义 |
|---|---|
| 强制点 `A` | AgyFlow 校验器拒绝 |
| 强制点 `R` | Runtime 事务内复核 |
| 强制点 `A+R` | 两层都必须拒绝，单层不足 |
| `IMPLEMENTED` | 当前 `5984036`（4A-3.3 命令层接线）已有代码与测试；逐行实际测试见 §12.1，凡由相邻全局约束覆盖的行在该列注明 |
| `DESIGNED` | 本阶段冻结，待实现 |
| `RUNTIME_REQUIRED` | 依赖 Runtime 修改，需授权 |

## 2. 现有覆盖基线（IMPLEMENTED）

以下为硬化分支已具备并已由 Slurm job `3550483`（代码 revision `f4189a6`）验证的控制项。保留它们是为了防止 Profile 实现造成回归。

| ID | 控制 | 代码 | 现有测试 |
|---|---|---|---|
| BASE-01 | 策略版本必须 4.2、含独立审查声明 | `policy_version` / `has_review_declaration` | `policy_accepts_structure_and_fingerprints_inputs` |
| BASE-02 | 四文件指纹可重算且与期望值一致（可选 pin） | `digest` | 同上 |
| BASE-03 | Registry schema/version、授权 key 全集、排除规则 | `models_valid` | `registry_effort_policy_version_and_independence_are_required` |
| BASE-04 | 六个授权角色 + 四个复杂度层级 | `authorized_registry_keys` / `routing_valid` | `rejects_unauthorized_route_shapes` |
| BASE-05 | Architect `effort: high` | `models_valid` | `registry_effort_policy_version_and_independence_are_required` |
| BASE-06 | 非法 Routing 不回显角色键 | `routing_valid` | `global_xdg_config_wins_and_unknown_values_are_not_echoed` |
| BASE-07 | 未知/未授权角色阻断 | `gate.rs:67-81,171-183` | `contract_is_deterministic_and_unknown_roles_are_rejected` |
| BASE-08 | 授权命令拒绝 `--policy-dir` | `cli.rs:158-165` | `v42_candidate_package_validates_with_explicit_policy_dir` |
| BASE-09 | `policy` 在 binding FAIL 时退出 2 | `cli.rs:187-191` | `gate_fails_closed_until_runtime_contract_exists` |
| BASE-10 | Runtime binding 需 release/audit revision，拒绝 symlink，失败原因可区分 | `runtime.rs:39-101` | `status_keeps_missing_or_unqueryable_runtime_unknown` |
| BASE-11 | 门禁 conformance 身份、issues、release/audit revision 交叉校验 | `gate.rs:278-330` | `runtime_inconsistencies_are_blocked` |
| BASE-12 | 门禁兼容性与契约协商 | `gate.rs:331-366` | `gate_fails_closed_until_runtime_contract_exists` |
| BASE-13 | JSON 解析错误写失败返回 2 | `main.rs` | `cli_exit_codes.rs` |
| BASE-14 | 迁移进程扫描 `/proc`、wrapper 解释器、恢复 marker | `policy_migration.py`、`migrate_policy_v42.sh` | Python 34 项 |
| BASE-15 | `CONFORMANT` 携带 issues 才报 `RUNTIME_CONFORMANCE_ISSUES_REPORTED`；`DRIFT` 只报 `RUNTIME_CONFORMANCE_DRIFT` | `gate.rs:283-300` | `conformant_issue_reports_are_the_only_issue_blocker` |
| BASE-16 | conformance `issues` 条数与长度受限、控制字符归一化 | `gate.rs:378-411` | `conformance_issues_are_bounded_and_sanitized` |
| BASE-17 | audited revision 两侧先做格式校验再交叉比对，缺失/非法为 `_UNAVAILABLE` | `gate.rs:305-329` | `runtime_inconsistencies_are_blocked` |

## 3. 角色与 Controller 约束

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-ROLE-01 | 槽位名必须属于 Role Registry | `ROLE_UNKNOWN` | A | IMPLEMENTED（4A-3.1/3.2） |
| CFG-ROLE-02 | `KNOWN_NOT_AUTHORIZED` 槽位不可绑定 | `ROLE_NOT_AUTHORIZED` | A | IMPLEMENTED（4A-3.1/3.2） |
| CFG-ROLE-03 | 六个必需槽位必须齐全 | `ROLE_BINDING_MISSING` | A | IMPLEMENTED（4A-3.1/3.2） |
| CFG-ROLE-04 | Controller Agent 必须为 `agy` | `CONTROLLER_EXCLUSIVITY_VIOLATION` | A+R | DESIGNED |
| CFG-ROLE-05 | Controller 恰好一个绑定 | `CONTROLLER_EXCLUSIVITY_VIOLATION` | A | DESIGNED |
| CFG-ROLE-06 | Controller 无回退 | `CONTROLLER_FALLBACK_FORBIDDEN` | A+R | IMPLEMENTED（4A-3.1） |
| CFG-ROLE-07 | Scientist 无升级 | `ESCALATION_FORBIDDEN` | A+R | IMPLEMENTED（4A-3.1） |
| CFG-ROLE-08 | 未知槽位键不得回显，路径为 `roles.[REDACTED_ROLE]` | `ROLE_UNKNOWN` | A | IMPLEMENTED（4A-3.1） |

## 4. Agent、Provider、模型

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-MODEL-01 | Agent 必须在内置注册表 | `AGENT_UNREGISTERED` | A | IMPLEMENTED（4A-3.2） |
| CFG-MODEL-02 | Agent 必须与 Registry 条目 `cli` 一致 | `AGENT_CLI_MISMATCH` | A | IMPLEMENTED（4A-3.2） |
| CFG-MODEL-03 | Provider 必须等于 Registry `provider`；`policy = PASS` 不要求 `provider` 存在，缺失只在 resolver 失败关闭 | `PROVIDER_MISMATCH` | A | IMPLEMENTED（4A-3.2） |
| CFG-MODEL-04 | 排除 Provider 一律拒绝；清单**只**来自 `MODEL_REGISTRY.excluded_providers` | `PROVIDER_EXCLUDED` | A | IMPLEMENTED（4A-3.2） |
| CFG-MODEL-05 | 模型必须用 Registry key，禁止原始 `model_id` | `MODEL_UNKNOWN` / `PROFILE_UNKNOWN_FIELD` | A | IMPLEMENTED（4A-3.2） |
| CFG-MODEL-06 | 模型必须 `enabled = true` | `MODEL_DISABLED` | A | IMPLEMENTED（4A-3.2） |
| CFG-MODEL-07 | `model_id` 必须通过安全字符与前缀检查 | `MODEL_ID_UNSAFE` | A | IMPLEMENTED（4A-3.2） |
| CFG-MODEL-08 | `authorization_scope` 必须覆盖槽位或回退伪槽位 | `MODEL_NOT_AUTHORIZED_FOR_ROLE` | A | IMPLEMENTED（4A-3.2） |
| CFG-MODEL-09 | 同一 Profile 内主绑定不得重复 | `MODEL_DUPLICATE_BINDING` | A | DESIGNED |
| CFG-MODEL-10 | 新增排除项无需改代码即被拒绝（清单单一来源） | `PROVIDER_EXCLUDED` | A | DESIGNED |

## 5. effort

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-EFFORT-01 | Architect 必须 `high` | `EFFORT_CONSTRAINT_CONFLICT` | A+R | IMPLEMENTED（4A-3.2） |
| CFG-EFFORT-02 | Reviewer routine/critical 必须 `high` | `EFFORT_CONSTRAINT_CONFLICT` | A+R | IMPLEMENTED（4A-3.2） |
| CFG-EFFORT-03 | Controller 必须 `medium` | `EFFORT_CONSTRAINT_CONFLICT` | A | IMPLEMENTED（4A-3.2） |
| CFG-EFFORT-04 | Scientist 必须 `high` | `EFFORT_CONSTRAINT_CONFLICT` | A | IMPLEMENTED（4A-3.2） |
| CFG-EFFORT-05 | effort 必须在 `supported_efforts` 内 | `EFFORT_UNSUPPORTED` | A | IMPLEMENTED（4A-3.2） |
| CFG-EFFORT-06 | `default_effort = EFFORT_UNVERIFIED` 时不得声明显式 effort | `EFFORT_UNSUPPORTED` | A | IMPLEMENTED（4A-3.2） |
| CFG-EFFORT-07 | 要求 `effort_control` 能力时 Agent 必须 VERIFIED | `CAPABILITY_UNVERIFIED` | A | IMPLEMENTED（4A-3.2） |
| CFG-EFFORT-08 | 声明值 ≠ `default_effort` 时 Agent 必须 `effort_control = VERIFIED` 且可显式传值 | `EFFORT_UNSUPPORTED` | A | IMPLEMENTED（4A-3.2） |
| CFG-EFFORT-09 | `agy` 的 `effort_control` 只能记为 `DECLARED`，不得用于 E2 例外 | `EFFORT_UNSUPPORTED` | A | IMPLEMENTED（4A-3.2） |

## 6. 回退链

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-FB-01 | Developer 回退必须**恰好** 2 个，Reviewer 恰好 1 个，其余 0 个 | `FALLBACK_CHAIN_TOO_LONG` / `FALLBACK_UNAUTHORIZED` | A | IMPLEMENTED（4A-3.2） |
| CFG-FB-02 | 第 1 回退必须是 `opencode_gemini_4_hydrogen`（`google` / opencode） | `FALLBACK_UNAUTHORIZED` | A | IMPLEMENTED（4A-3.2） |
| CFG-FB-03 | 第 2 回退必须是 `opencode_deepseek_flash` | `FALLBACK_UNAUTHORIZED` | A | IMPLEMENTED（4A-3.2） |
| CFG-FB-04 | 回退候选必须 `fallback_eligible` | `FALLBACK_UNAUTHORIZED` | A | IMPLEMENTED（4A-3.2） |
| CFG-FB-10 | 回退候选能力下限必须满足 | `CAPABILITY_UNVERIFIED` / `CAPABILITY_MISSING` 且 `FALLBACK_UNAUTHORIZED` | A | IMPLEMENTED（4A-4） |
| CFG-FB-05 | 回退候选必须经过与主绑定相同的 `check_model`（Agent/Provider/启用/排除/标识符/scope） | 专用码（如 `MODEL_ID_UNSAFE`、`MODEL_DISABLED`、`AGENT_UNREGISTERED`）且按 §3.6.1 同时附 `FALLBACK_UNAUTHORIZED` | A | IMPLEMENTED（4A-4） |
| CFG-FB-06 | Reviewer 回退 Agent 必须非 `codex`；模型家族分离在无 `family` 字段前为 `UNVERIFIED` | `REVIEWER_FALLBACK_MUST_BE_NON_GPT` | A+R | IMPLEMENTED（4A-3.2） |
| CFG-FB-07 | 回退顺序即优先级，不允许重复、占位或与主绑定相同 | `FALLBACK_DUPLICATE` | A | IMPLEMENTED（4A-3.2） |
| CFG-FB-08 | 全部候选在调度期不可用 → DENY/暂停，禁止未授权付费切换 | `FALLBACK_EXHAUSTED` | **R** | RUNTIME_REQUIRED |
| CFG-FB-09 | 回退位置必须映射到冻结伪槽位（`*_QUOTA_FALLBACK` 等），不得用主槽位 scope 顶替 | `MODEL_NOT_AUTHORIZED_FOR_ROLE` | A | IMPLEMENTED（4A-3.2） |

## 7. 能力

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-CAP-01 | 能力名必须在固定词汇表 | `CAPABILITY_MISSING` | A | IMPLEMENTED（4A-3.2） |
| CFG-CAP-02 | 能力下限必须由 VERIFIED 能力满足 | `CAPABILITY_UNVERIFIED` | A | IMPLEMENTED（4A-3.2） |
| CFG-CAP-03 | `DECLARED` 不满足下限 | `CAPABILITY_UNVERIFIED` | A | IMPLEMENTED（4A-3.2） |
| CFG-CAP-04 | `session_ref` / `tool_permissions` 未验证时相关角色 BLOCKED | `CAPABILITY_UNVERIFIED` | A | IMPLEMENTED（4A-3.2） |

## 8. 预算与并发

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-LIM-01 | `max_attempts ∈ [1,4]`（声明上限） | `BUDGET_EXCEEDS_CEILING` | A+R | IMPLEMENTED（4A-3.1） |
| CFG-LIM-02 | `max_repair_rounds ∈ [0,3]`（声明上限） | `BUDGET_EXCEEDS_CEILING` | A+R | IMPLEMENTED（4A-3.1） |
| CFG-LIM-03 | `concurrency` v1 仅允许 1；Runtime 可有更低上限 | `CONCURRENCY_EXCEEDS_CEILING` | A+R | IMPLEMENTED（4A-3.1） |
| CFG-LIM-04 | Controller 并发恒为 1 | `CONCURRENCY_EXCEEDS_CEILING` | A | IMPLEMENTED（4A-3.1） |
| CFG-LIM-05 | GLM 池绑定并发 ≤ 1 | `CONCURRENCY_EXCEEDS_CEILING` | A | IMPLEMENTED（4A-3.1） |
| CFG-LIM-06 | `timeout_s ∈ [60,1800]`（v1） | `TIMEOUT_OUT_OF_RANGE` | A | IMPLEMENTED（4A-3.1） |
| CFG-LIM-07 | Profile 不得声明货币预算、配额豁免、凭据或 Slurm 资源 | `PROFILE_UNKNOWN_FIELD` | A | IMPLEMENTED（4A-3.1） |
| CFG-LIM-08 | 执行参数不参与授权谓词：单独修改参数不得改变 `AUTHORIZED` | — | A | IMPLEMENTED（4A-3.2） |

## 9. 配置解析与来源

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-CFG-01 | 未知字段/段必须失败，路径归一化为 `[REDACTED_FIELD]`（有父路径时 `父路径.[REDACTED_FIELD]`） | `PROFILE_UNKNOWN_FIELD` | A | IMPLEMENTED（4A-3.1） |
| CFG-CFG-02 | 同优先级冲突必须失败 | `CONFIG_SOURCE_CONFLICT` | A | IMPLEMENTED（4A-3.4：重复 TOML 键、重复 `allowed`、重复覆盖） |
| CFG-CFG-03 | 高优先级不得静默改写违反约束的值 | 专用码优先（如 `TIMEOUT_OUT_OF_RANGE`、`EFFORT_CONSTRAINT_CONFLICT`）；无专用码才 `POLICY_CONSTRAINT_CONFLICT` | A | IMPLEMENTED（4A-3.4） |
| CFG-CFG-04 | 当前二进制：不支持的整数 schema 结构化拒绝；旧二进制（`5984036`）读取 `schema = 2` 失败关闭 | 当前二进制 `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED`；前任为退出 2 的通用 JSON 错误（无 `error_code`） | A | IMPLEMENTED（当前二进制 `schema = 3` 精确 `error_code` 断言；前任行为由独立二进制观察记录） |
| CFG-CFG-05 | Profile 名称合法且与文件名一致；不合规名称在构造路径前拒绝 | `PROFILE_NAME_INVALID` | A | IMPLEMENTED（4A-3.1） |
| CFG-CFG-06 | Profile ≤64 KiB、全局配置 ≤1 MiB、UTF-8、无 BOM | 超限 `PROFILE_PATH_INVALID` / `PROFILE_CONFIG_INVALID`；编码 `PROFILE_SCHEMA_INVALID` | A | IMPLEMENTED：Profile 与选择文件有独立 64 KiB/编码/BOM 负例；全局配置由 `read_global_text` 强制 1 MiB 上限，非 UTF-8 映射 `PROFILE_SCHEMA_INVALID` 并有负例（未单列 >1 MiB 负例） |
| CFG-CFG-07 | 拒绝符号链接与非普通文件；逐分量 `openat + O_NOFOLLOW` | `PROFILE_PATH_INVALID`（Profile/项目）/ `PROFILE_CONFIG_INVALID`（全局配置） | A | IMPLEMENTED：Profile（4A-3.1）、项目选择（4A-3.4）、全局配置 `agyflow/`/`agy-collab/`/`config.toml` 与 XDG 根的 dirfd 逐分量打开均有专属正负例（`config_paths_refuse_symlinked_components_and_accept_a_symlinked_xdg_root`） |
| CFG-CFG-08 | 项目选择文件不得逃逸工作树；`.agyflow` 为符号链接即拒绝 | `PROFILE_PATH_INVALID` | A | IMPLEMENTED（4A-3.4） |
| CFG-CFG-09 | 项目只能选择允许的 Profile | `PROFILE_NOT_ALLOWED_FOR_PROJECT` | A | IMPLEMENTED（4A-3.4） |
| CFG-CFG-10 | 固定指纹与**规范化内容指纹**不一致即失败 | `PROFILE_FINGERPRINT_MISMATCH` | A | IMPLEMENTED（4A-3.4） |
| CFG-CFG-11 | 四个复杂度层级与六个角色仍由 `ROUTING.yaml` 授权 | `ROLE_NOT_AUTHORIZED` | A | IMPLEMENTED（BASE-04） |
| CFG-CFG-12 | 项目未初始化时出现选择文件即失败 | `PROJECT_NOT_INITIALIZED` | A | IMPLEMENTED（4A-3.4） |
| CFG-CFG-13 | 解析与指纹使用同一次读取的字节（含 `profiles list` 选中行） | — | A | IMPLEMENTED（4A-3.1 Profile；4A-3.4 选择校验的 `checked_profile` 缓存复用，解析与列表路径均不重读文件） |
| CFG-CFG-14 | 项目选择只能选择 Profile，不能声明 `roles`/`defaults`/`policy_dir` | `PROFILE_UNKNOWN_FIELD` | A | IMPLEMENTED（4A-3.4） |

## 10. CLI 与授权

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-CLI-01 | 授权命令拒绝模型覆盖 | `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION` | A | IMPLEMENTED（4A-3.4） |
| CFG-CLI-02 | 授权命令拒绝 effort 覆盖 | `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION` | A | IMPLEMENTED（4A-3.4） |
| CFG-CLI-03 | 授权命令只接受与解析一致的 `--profile` | `PROFILE_OVERRIDE_NOT_ALLOWED` | A | IMPLEMENTED（4A-3.4） |
| CFG-CLI-04 | 无解析结果时 `--profile` 失败 | `PROFILE_NOT_RESOLVED` | A | IMPLEMENTED（4A-3.3，已复审） |
| CFG-CLI-05 | 诊断命令覆盖必须带 `--dry-run` | `DRY_RUN_REQUIRED_FOR_OVERRIDE` | A | IMPLEMENTED（4A-3.4） |
| CFG-CLI-06 | 覆盖语法非法 | `OVERRIDE_SYNTAX_INVALID` | A | IMPLEMENTED（4A-3.4） |
| CFG-CLI-07 | 覆盖不得指定 Agent/Provider/原始模型 | `OVERRIDE_FIELD_NOT_ALLOWED` | A | IMPLEMENTED（4A-3.4） |
| CFG-CLI-08 | 诊断命令 PASS 不等于可派发（`binding = NOT_BOUND`） | — | A | IMPLEMENTED（4A-3.3，已复审） |
| CFG-CLI-09 | 现有命令与 JSON 键不回归 | — | A | IMPLEMENTED（回归测试） |
| CFG-CLI-10 | 覆盖结果带 `origin=CLI_OVERRIDE`，指纹必不同于等值文件 | — | A | IMPLEMENTED（4A-3.4） |
| CFG-CLI-11 | `config explain` 未知字段路径 | `CONFIG_FIELD_UNKNOWN` | A | IMPLEMENTED（4A-3.3，已复审） |

## 11. Runtime 绑定

| ID | 规则 | 失败码 | 强制点 | 状态 |
|---|---|---|---|---|
| CFG-RT-01 | 已解析 Profile 且授权通过但未绑定时 `gate` 追加阻断码；未选择 Profile 时输出不变 | `PROFILE_UNBOUND` | A | IMPLEMENTED（A 侧，4A-3.4）；Runtime 绑定仍 BLOCKED |
| CFG-RT-02 | 有效配置指纹不一致时 DENY | `RUNTIME_EFFECTIVE_CONFIG_MISMATCH` | A+R | RUNTIME_REQUIRED |
| CFG-RT-03 | 逐角色绑定漂移即 DRIFT | `RUNTIME_CONFORMANCE_DRIFT` | A+R | RUNTIME_REQUIRED |
| CFG-RT-04 | 未知角色/模型在 Runtime 侧 fail closed | `RUNTIME_ROUTE_UNAUTHORIZED` | R | RUNTIME_REQUIRED |
| CFG-RT-05 | dispatch 持久化策略指纹与有效配置指纹 | — | R | RUNTIME_REQUIRED |
| CFG-RT-06 | 同一项目不同 worktree 的有效配置分别绑定 | `RUNTIME_WORKTREE_CONFIG_MISMATCH` | A+R | RUNTIME_REQUIRED |

## 12. 负例测试计划

新增 fixture 必须隔离：临时 `HOME`、临时 `XDG_CONFIG_HOME`、临时策略目录、临时 git 工作树。不得读取生产配置或 Runtime。

| 测试文件 | 覆盖 | 关键负例 |
|---|---|---|
| `tests/profile_schema.rs` | Schema 与解析 | 未知字段、未知版本、超大文件、BOM、重复键、类型错误、未知键路径归一化 |
| `tests/profile_paths.rs` | 路径安全 | `.agyflow` 为符号链接、`profile.toml` 为符号链接、Profile 目录为符号链接、库存文件、超限文件、`$XDG_CONFIG_HOME/agyflow` 为符号链接（4A-2 dirfd 补齐前标 `BLOCKED`）；`$XDG_CONFIG_HOME` 根为符号链接是**正例**（须接受） |
| `tests/profile_roles.rs` | 角色与 Controller | 未知槽位、未授权槽位、两个 Controller、Controller 回退、Controller 非 agy |
| `tests/profile_models.rs` | 模型与 Provider | 未注册 Agent、Provider 不符、原始 model_id、disabled 模型、排除 Provider、scope 不含槽位/伪槽位、fixture 新增排除项 |
| `tests/profile_effort.rs` | effort 与能力 | Architect 省略 high、Controller 非 medium、`agy` 声明非默认 effort、OpenCode 声明显式 effort、`DECLARED` 冒充 VERIFIED |
| `tests/profile_fallbacks.rs` | 回退链 | 三级回退、少一级回退、错误第 1 回退、DeepSeek 非 flash、codex 评审回退、候选重复、伪槽位错误 |
| `tests/profile_precedence.rs` | 合并与 provenance | 同层冲突、CLI 覆盖被约束拒绝、遮蔽链完整、同一次读取、只改 `timeout_s` 不改变授权 |
| `tests/cli_config.rs` | CLI 契约 | `config validate/show/explain`、四个 list、`--dry-run` 缺失、JSON 键稳定、`fingerprint_input` 可重算 |
| `tests/cli_authorization_overrides.rs` | 授权命令 | 三类覆盖被拒、`--profile` 不一致、退出码 2、`gate` 仍 DENY、未选 Profile 时 blockers 精确不变 |
| `tests/profile_fingerprint_vectors.rs` | 指纹 | 跨语言共享向量、键序、整数、缺失字段、域分离、长度分帧 |
| `tests/cli_global_schema.rs` | 全局配置（计划名；实际已合并在 `tests/cli.rs`） | 当前二进制：不支持的整数 schema + 旧解析路径 → `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED`；前任 `5984036` 读取 `schema = 2` → 退出 2 通用 JSON 错误（无 `error_code`） |

每个负例必须断言：退出码、稳定错误码、JSON 中存在/不存在特定键。仅断言「非零退出」不合格。

### 12.1 CFG-ID → 测试的可追溯表

下表是 4A-1 冻结的**计划名**。`tests/profile_*.rs` 与 `tests/cli_*.rs` 尚未创建；4A-3.1/4A-3.2 的实际覆盖位于 `src/profile.rs::tests`、`src/effective.rs::tests` 与 `tests/cli.rs`（集成）。标为 `IMPLEMENTED` 的行以「实际测试」为准（括号注明），计划名不得当作已存在的文件；`DESIGNED` 行的计划名仍待实现，不得作为覆盖证据。

| CFG ID | 计划测试（文件未创建） | 实际测试（`src::tests` / `tests/cli.rs`） |
|---|---|---|
| CFG-ROLE-01 | `profile_roles::unknown_slot_is_rejected` | `profile::tests::unknown_fields_never_echo_the_key` |
| CFG-ROLE-02 | `profile_roles::unauthorized_slot_is_rejected` | `profile::tests::missing_required_roles_are_reported_per_slot` |
| CFG-ROLE-03 | `profile_roles::required_slots_must_be_present` | `profile::tests::missing_required_roles_are_reported_per_slot` |
| CFG-ROLE-04 | `profile_roles::controller_agent_must_be_agy` | —（待实现） |
| CFG-ROLE-05 | `profile_roles::controller_is_unique` | —（待实现） |
| CFG-ROLE-06 | `profile_roles::controller_fallback_is_forbidden` | `profile::tests::fallback_counts_and_uniqueness_are_structural` |
| CFG-ROLE-07 | `profile_roles::scientist_escalation_is_forbidden` | `profile::tests::fallback_counts_and_uniqueness_are_structural` |
| CFG-ROLE-08 | `profile_roles::unknown_slot_is_redacted` | `profile::tests::unknown_fields_never_echo_the_key` |
| CFG-MODEL-01 | `profile_models::unregistered_agent_is_rejected` | `effective::tests::an_unregistered_agent_and_provider_are_redacted_too` |
| CFG-MODEL-02 | `profile_models::agent_cli_mismatch_is_rejected` | `effective::tests::a_codex_reviewer_fallback_is_rejected`、`effective::tests::provider_and_agent_assertions_fail_closed` |
| CFG-MODEL-03 | `profile_models::provider_mismatch_is_rejected` | `effective::tests::an_unregistered_agent_and_provider_are_redacted_too`、`effective::tests::provider_and_agent_assertions_fail_closed` |
| CFG-MODEL-04 | `profile_models::excluded_provider_is_rejected` | `effective::tests::excluded_models_and_unsafe_identifiers_are_rejected` |
| CFG-MODEL-05 | `profile_models::raw_model_id_is_rejected` | `effective::tests::unknown_models_and_disabled_models_are_rejected`（原始 `glm-5.4` 值 → `MODEL_UNKNOWN`） |
| CFG-MODEL-06 | `profile_models::disabled_model_is_rejected` | `effective::tests::unknown_models_and_disabled_models_are_rejected` |
| CFG-MODEL-07 | `profile_models::unsafe_model_id_is_rejected` | `effective::tests::excluded_models_and_unsafe_identifiers_are_rejected`、`effective::tests::a_fallback_is_held_to_the_same_identifier_rules` |
| CFG-MODEL-08 | `profile_models::scope_must_cover_slot` | `effective::tests::fallback_scope_is_a_pseudo_slot_assertion` |
| CFG-MODEL-09 | `profile_models::duplicate_primary_binding_is_rejected` | —（待实现） |
| CFG-MODEL-10 | `profile_models::registry_exclusion_list_is_single_source` | —（待实现） |
| CFG-EFFORT-01 | `profile_effort::architect_requires_high` | `effective::tests::a_mandated_effort_must_be_declared_exactly`、`effective::tests::every_mandated_slot_rejects_a_different_supported_effort` |
| CFG-EFFORT-02 | `profile_effort::reviewer_requires_high` | `effective::tests::a_mandated_effort_must_be_declared_exactly`、`effective::tests::every_mandated_slot_rejects_a_different_supported_effort` |
| CFG-EFFORT-03 | `profile_effort::controller_requires_medium` | `effective::tests::a_mandated_effort_must_be_declared_exactly`、`effective::tests::every_mandated_slot_rejects_a_different_supported_effort` |
| CFG-EFFORT-04 | `profile_effort::scientist_requires_high` | `effective::tests::a_mandated_effort_must_be_declared_exactly`、`effective::tests::every_mandated_slot_rejects_a_different_supported_effort` |
| CFG-EFFORT-05 | `profile_effort::effort_must_be_supported` | `effective::tests::an_unsupported_mandated_effort_fails_e1_only` |
| CFG-EFFORT-06 | `registry::parse` 拒绝哨兵声明（结构守卫，先于 resolver）；resolver 侧 `EFFORT_UNSUPPORTED` 由 EFFORT-01/05 覆盖 | `registry::tests::an_unverified_effort_cannot_be_advertised` |
| CFG-EFFORT-07 | `profile_effort::effort_control_capability_must_be_verified` | `effective::tests::capability_gaps_are_reported_per_slot`、`effective::tests::a_declared_agent_cannot_satisfy_effort_control` |
| CFG-EFFORT-08 | `profile_effort::non_default_effort_requires_verified_agent` | `effective::tests::a_mandated_effort_must_be_declared_exactly`、`effective::tests::explicit_effort_requires_a_verified_agent` |
| CFG-EFFORT-09 | `profile_effort::agy_effort_control_is_declared_only` | `registry::tests::effort_requires_support_and_verified_control_for_non_defaults`、`effective::tests::a_mandated_effort_must_be_declared_exactly` |
| CFG-FB-01 | `profile_fallbacks::fallback_count_must_match_policy` | `profile::tests::fallback_counts_and_uniqueness_are_structural`、`effective::tests::a_different_fallback_order_is_not_authorized`、`tests/cli.rs::config_validate_reports_role_specific_fallback_ceilings`（Architect/Reviewer 上限） |
| CFG-FB-02 | `profile_fallbacks::first_fallback_must_be_google_opencode` | `effective::tests::a_different_fallback_order_is_not_authorized`、`effective::tests::fallback_candidates_must_be_eligible` |
| CFG-FB-03 | `profile_fallbacks::second_fallback_must_be_deepseek_flash` | `effective::tests::a_different_fallback_order_is_not_authorized`、`effective::tests::fallback_candidates_must_be_eligible` |
| CFG-FB-04 | `profile_fallbacks::candidate_must_be_fallback_eligible` | `effective::tests::a_different_fallback_order_is_not_authorized`、`effective::tests::fallback_candidates_must_be_eligible` |
| CFG-FB-05 | `profile_fallbacks::candidate_must_meet_primary_constraints` | `effective::tests::an_unregistered_agent_and_provider_are_redacted_too`、`effective::tests::excluded_models_and_unsafe_identifiers_are_rejected` |
| CFG-FB-06 | `effective::tests::a_codex_reviewer_fallback_is_rejected`（4A-3.2） | `effective::tests::a_codex_reviewer_fallback_is_rejected` |
| CFG-FB-07 | `profile_fallbacks::duplicate_or_placeholder_is_rejected` | `profile::tests::fallback_counts_and_uniqueness_are_structural` |
| CFG-FB-08 | `gate::fallback_exhaustion_is_runtime_enforced`（mock） | —（待实现） |
| CFG-FB-09 | `profile_fallbacks::pseudo_slot_mapping_is_required` | `effective::tests::fallback_scope_is_a_pseudo_slot_assertion` |
| CFG-FB-10 | `profile_fallbacks::fallback_capability_floor_is_enforced` | `profile::tests::capabilities_must_be_known_and_non_empty`、`effective::tests::fallback_capability_gaps_also_report_fallback_unauthorized` |
| CFG-CAP-01 | `profile_effort::capability_name_must_be_known` | `profile::tests::capabilities_must_be_known_and_non_empty` |
| CFG-CAP-02 | `profile_effort::capability_floor_must_be_verified` | `effective::tests::capability_gaps_are_reported_per_slot`、`effective::tests::a_declared_agent_cannot_satisfy_effort_control` |
| CFG-CAP-03 | `profile_effort::declared_capability_is_insufficient` | `effective::tests::capability_gaps_are_reported_per_slot`、`effective::tests::a_declared_agent_cannot_satisfy_effort_control` |
| CFG-CAP-04 | `profile_effort::session_and_tool_capabilities_block_roles` | `effective::tests::capability_gaps_are_reported_per_slot`（逐个断言 `session_ref` 与 `tool_permissions` 的 resolver 路径）、`agents::tests::capability_states_match_the_frozen_table` |
| CFG-LIM-01 | `profile_precedence::max_attempts_range_is_enforced` | `profile::tests::execute_parameters_are_capped` |
| CFG-LIM-02 | `profile_precedence::max_repair_rounds_range_is_enforced` | `profile::tests::execute_parameters_are_capped` |
| CFG-LIM-03 | `profile_precedence::concurrency_is_clamped_to_one` | `profile::tests::execute_parameters_are_capped` |
| CFG-LIM-04 | 全局 `concurrency = 1` 上界同时覆盖 Controller（无角色级用例） | `profile::tests::execute_parameters_are_capped` |
| CFG-LIM-05 | 全局 `concurrency = 1` 上界同时覆盖 GLM 角色（无角色级用例） | `profile::tests::execute_parameters_are_capped` |
| CFG-LIM-06 | `profile_precedence::timeout_range_is_enforced` | `profile::tests::execute_parameters_are_capped` |
| CFG-LIM-07 | `profile_precedence::budget_and_quota_fields_are_rejected` | `profile::tests::unknown_fields_never_echo_the_key`、`profile::tests::model_id_and_unknown_role_fields_are_rejected` |
| CFG-LIM-08 | `effective::tests::execution_parameters_and_policy_change_the_fingerprint`（断言 `AUTHORIZED` 不变，4A-3.2） | `effective::tests::execution_parameters_and_policy_change_the_fingerprint` |
| CFG-CFG-01 | `profile::tests::unknown_fields_never_echo_the_key`；`config_validate_fails_closed_and_redacts_unknown_keys`（4A-3.1） | `profile::tests::unknown_fields_never_echo_the_key`、`profile::tests::model_id_and_unknown_role_fields_are_rejected` |
| CFG-CFG-02 | `profile_precedence::same_layer_conflict_is_rejected` | —（待实现） |
| CFG-CFG-03 | `profile_precedence::override_cannot_bypass_constraint` | `tests/cli.rs::overrides_cannot_bypass_mandatory_constraints`（`EFFORT_CONSTRAINT_CONFLICT` 且值保留） |
| CFG-CFG-04 | `cli_global_schema::schema_two_is_rejected_by_v1_parser` | `tests/cli.rs::global_schema_two_is_structured_and_fail_closed`（`error_code` 断言） |
| CFG-CFG-05 | `profile::tests::schema_version_and_name_are_enforced`；`invalid_names_never_reach_the_filesystem`；`config_validate_reports_a_missing_config_root_as_unknown`；`config_validate_rejects_unknown_names_and_symlinked_sources`（4A-3.1） | `profile::tests::schema_version_and_name_are_enforced`、`profile::tests::invalid_names_never_reach_the_filesystem` |
| CFG-CFG-06 | `config_validate_enforces_the_size_encoding_and_bom_rules`（含 `document` 路径断言，4A-3.1）；全局配置上限待 schema 2 增量 | `tests/cli.rs::config_validate_enforces_the_size_encoding_and_bom_rules` |
| CFG-CFG-07 | `config_validate_refuses_non_regular_and_symlinked_profile_files`（符号链接文件 + FIFO 非普通文件）；`config_validate_rejects_unknown_names_and_symlinked_sources`（符号链接目录，4A-3.1） | `tests/cli.rs::config_validate_refuses_non_regular_and_symlinked_profile_files` |
| CFG-CFG-08 | `profile_paths::symlinked_agyflow_directory_is_rejected` | `tests/cli.rs::project_profile_selection_is_validated`（符号链接叶子与符号链接 `.agyflow`） |
| CFG-CFG-09 | `cli_config::project_allowlist_is_enforced` | `tests/cli.rs::project_profile_selection_is_validated` |
| CFG-CFG-10 | `profile_precedence::project_fingerprint_must_match_normalized_profile` | `tests/cli.rs::project_profile_selection_is_validated` |
| CFG-CFG-11 | 路由形状测试断言退出码 2 与 `validation = FAIL`；4A-3.3 完整流水线另有 `MODEL_NOT_AUTHORIZED_FOR_ROLE`/`PROFILE_NOT_AUTHORIZED` 可观察断言 | `tests/cli.rs::rejects_unauthorized_route_shapes`、`tests/cli.rs::config_validate_never_widens_an_unauthorized_profile` |
| CFG-CFG-12 | `profile_paths::uninitialized_project_selection_is_rejected` | `tests/cli.rs::project_profile_selection_is_validated` |
| CFG-CFG-13 | `config_validate_runs_the_full_pipeline`（`sources[]` 的 `sha256` 等于原始字节摘要，Profile 来源带 `id`） | `tests/cli.rs::config_validate_runs_the_full_pipeline` |
| CFG-CFG-14 | `profile_schema::project_file_cannot_declare_roles` | `tests/cli.rs::project_profile_selection_is_validated` |
| CFG-CLI-01 | `cli_authorization_overrides::gate_rejects_role_model` | `tests/cli.rs::authorization_commands_never_accept_overrides` |
| CFG-CLI-02 | `cli_authorization_overrides::gate_rejects_role_effort` | `tests/cli.rs::authorization_commands_never_accept_overrides` |
| CFG-CLI-03 | `cli_authorization_overrides::profile_must_match_resolution` | `tests/cli.rs::authorization_commands_never_accept_overrides` |
| CFG-CLI-04 | `config_validate_without_a_profile_never_passes`（4A-3.3） | `tests/cli.rs::config_validate_without_a_profile_never_passes` |
| CFG-CLI-05 | `cli_config::diagnostic_override_requires_dry_run` | `tests/cli.rs::diagnostic_overrides_require_the_dry_run_latch` |
| CFG-CLI-06 | `cli_config::override_syntax_is_validated` | `src/overrides.rs::syntax_and_vocabulary_fail_closed`、`tests/cli.rs::diagnostic_overrides_use_one_error_vocabulary` |
| CFG-CLI-07 | `cli_config::override_cannot_set_agent_provider_or_model_id` | `src/overrides.rs::syntax_and_vocabulary_fail_closed`、`tests/cli.rs::diagnostic_overrides_use_one_error_vocabulary` |
| CFG-CLI-08 | `config_validate_runs_the_full_pipeline`（`binding = NOT_BOUND`，4A-3.3） | `tests/cli.rs::config_validate_runs_the_full_pipeline` |
| CFG-CLI-09 | `policy_accepts_structure_and_fingerprints_inputs`、`status`/`gate` 既有测试（4A-3.3 回归） | `tests/cli.rs::policy_accepts_structure_and_fingerprints_inputs` |
| CFG-CLI-10 | `profile_fingerprint_vectors::override_fingerprint_differs_from_file`（计划，§13 向量未落地） | `tests/cli.rs::diagnostic_overrides_require_the_dry_run_latch`（逐字段断言指纹差异、`origin`、`binding_source`、`provenance`） |
| CFG-CLI-11 | `config_show_and_explain_follow_the_same_envelope`（未知字段 → `CONFIG_FIELD_UNKNOWN`，4A-3.3） | `tests/cli.rs::config_show_and_explain_follow_the_same_envelope` |
| CFG-RT-01 | `cli_authorization_overrides::unselected_profile_keeps_blockers_identical`（A 侧） | `tests/cli.rs::selected_profile_is_bound_only_diagnostically`、`tests/cli.rs::authorization_commands_never_accept_overrides` |
| CFG-RT-02 | `runtime_slice::effective_config_mismatch_denies`（4B） | —（待实现） |
| CFG-RT-03 | `runtime_slice::per_role_drift_is_denied`（4B） | —（待实现） |
| CFG-RT-04 | `runtime_slice::unauthorized_route_fails_closed`（4B） | —（待实现） |
| CFG-RT-05 | `runtime_slice::dispatch_persists_both_fingerprints`（4B） | —（待实现） |
| CFG-RT-06 | `runtime_slice::worktree_binding_mismatch_denies`（4B） | —（待实现） |

## 13. 跨语言指纹向量

**状态：DESIGNED，未落地。** `tests/fixtures/fingerprint_vectors.json` 与两侧读取器尚不存在，因此本表是冻结的设计向量，不是覆盖证据；落地时 Rust 与 Python 必须共享同一组向量文件并共同读取。算法见 [Schema §7](AGYFLOW_PROFILE_SCHEMA_SPEC.md#7-规范化与指纹)。

| # | 输入 | 期望 |
|---|---|---|
| 1 | 最小合法配置（单角色） | 固定 `profile_fingerprint` 与 `effective_fingerprint` |
| 2 | 全角色 + 两级回退 | 固定两值 |
| 3 | 键序不同的等价输入 | `profile_fingerprint` 相同；`effective_fingerprint` 相同 |
| 4 | 只差一个 effort | 两值都不同 |
| 5 | 只差 `description` | 两值都相同 |
| 6 | 只差 `provenance` | `effective_fingerprint` 相同 |
| 7 | 整数边界（1/4、0/3、60/1800） | 合法输入固定值；越界输入对应 `BUDGET_EXCEEDS_CEILING`、`CONCURRENCY_EXCEEDS_CEILING`、`TIMEOUT_OUT_OF_RANGE` |
| 8 | 非 ASCII 路径与描述 | 路径与描述都不参与；两值相同 |
| 9 | 字符串边界（`["ab","c"]` vs `["a","bc"]`） | 规范化 JSON 不同 → 两值不同 |
| 10 | 相同数值，`origin=FILE` vs `origin=CLI_OVERRIDE` | `effective_fingerprint` 不同 |
| 11 | 域分离：同一载荷分别作为 Profile 与 Effective | 两值不同（域前缀不同） |

向量 3 的「键序不同」只改变文本顺序，不改变语义内容，因此规范化后必须相同；向量 5 的 `description` 在 `P` 中不出现，因此也必须相同。原始字节摘要不参与这两个断言，只由 `sources[].sha256` 展示。

## 14. 覆盖记账与放行条件

| 阶段 | 必须全部通过 | 不得放行 |
|---|---|---|
| 4A-1 | 五份文档 + 只读复审（**已 PASS，绑定 `c11ef7a`**） | 任何代码或配置改动 |
| 4A-2（已关闭） | BASE-01…17 不回归；CFG-CFG-11 不变；新增码表与现有实现一致 | 未覆盖 M1–M10 全部可执行路径；约束集已嵌入（`9ee2655`），Registry 解析与授权匹配已外置并强制 M1/M3/M5/M6/M7 与 effort 能力（`58c7a69`），排除条目归一化与 reviewer 身份等式见 `1d73ef0`/`d882056`；M3 模型家族、M8 参数钳制、M10 指纹绑定待 4A-3/4A-4 |
| 4A-3.1（已关闭，`608ec6b`） | 结构层：64 KiB 边界、UTF-8/BOM、符号链接文件与目录、非普通文件、穿越名称；TOML 文档解析、头部、`defaults` 与角色字段、回退数量上限（R0/R2/R7/R8）与占位、违规路径脱敏、Schema §7.1 规范化指纹；`config validate` 的 `STRUCTURE` 阶段（无 `--profile` 返回 `PROFILE_NOT_RESOLVED`/退出 2；全局配置错误时更早失败关闭） | resolver、E1–E5、M5 授权判定与 `effective_fingerprint` 未实现；该阶段输出不得作为授权或派发依据 |
| 4A-3.2（已关闭，`b8b0387`/`3552725`） | `src/effective.rs`：Schema §7.2 授权谓词、E1–E5、回退伪槽位与顺序、能力下限、参数默认与逐角色覆盖、provenance、`agyflow/effective-config/v1` 规范化指纹；Registry `provider`、内嵌约束集版本/指纹/默认值、Agent 能力表与 ROUTING baseline 由支撑改动提供 | 命令层仍未接线（`config validate` 仍只到 `STRUCTURE`）；`effective` 不作为派发依据 |
| 4A-3.3（已关闭，`5984036`/`3553349`） | 命令层：`config validate` 完整流水线（STRUCTURE→RESOLVE→AUTHORIZE，退出码 0/2）、`config show`、`config explain --field`（与 `validate`/`show` 共用授权退出谓词；标量与数组叶子可解释，对象/子树/越界下标 `CONFIG_FIELD_UNKNOWN`）、四个 `list`（`--json`、逐条失败隔离、`[REDACTED_MODEL]`/`[REDACTED_PROVIDER]`、`MODEL_ID_UNSAFE` 在 `--role` 过滤前求值）；`sources[]` 带 Profile `id` 与实际读取的 GLOBAL 来源；`effective` = 规范化 `E`，自指字段留在信封层 | 全局配置 `schema = 2` 的选择语义（`selected`/`allowed_for_project` 恒 `false`）、`--role-model`/`--role-effort`/`--dry-run` 覆盖（CFG-CLI-01…10 仍 `DESIGNED`）、`doctor --profile`、`gate`/`start`/`resume` 的 Profile 阻断码接线均未实现；`config validate` 的 `0` 仍不表示可派发 |
| 4A-3.4（多轮文档修订，待下一轮独立复审） | 覆盖选项、全局 `schema = 2`、项目选择、`doctor --profile`、路径分量 `NOFOLLOW`、`checked_profile` 复用、列表选中行缓存复用、原始路径分量校验、基线 provenance 兼容、前任原始 stdout 夹具、`Policy.checked_registry` 复用、枚举前删除失败关闭、中间 `/./` 与 `schema = -1` 负例；关闭 4A-3.3 遗留 3 个 P3 | 覆盖冒充文件授权、选择校验后重读、无覆盖输出变化、授权命令接受覆盖、路径 `./..` 绕过、前任 stdout 字节变化、校验后 Registry 重读、选中 Profile 删除后成功列表 |
| 4A-4（AgyFlow 侧步骤 1–5 已实现，待独立复审） | 授权记录：全局 validation 门（最终有效绑定 M1–M10）+ 记录集全局前置条件（结构/重复/歧义）+ 至多一条生效记录贡献 + 单条信封摘要；七个追加诊断码；不产生 Runtime 绑定；当前 Slurm `3562991`/revision `00bd7af`（120/54/3/50，binary `a1da1283…92b7`，manifest `e19b0ec6…2c1a`）；初始实现验证作业 `3561921`/revision `7983010`（104/50/3/36，binary `3612acab…f968`，manifest `859db744…a984`）为历史记录 | 无记录/无效/过期/撤销/不匹配时放宽主模型等值或绕过 M1–M10；Runtime v2 消费仍 BLOCKED |
| 4B | CFG-RT-01…06 + 真实只读纵切片 | `start`/`resume` 变为可用 |
| 4C | ownership/session 端到端 + 故障矩阵 | 未经独立复审的 `ALLOW` |

当前事实：Profile 文档层已由 4A-3.1 实现并关闭两轮独立复审（收尾 `608ec6b`）；resolver、授权判定与 provenance 已由 4A-3.2 实现并关闭（五轮独立复审，最终 `ACCEPT_WITH_LIMITATIONS`，0 个 P2；`b8b0387`/`3552725`）；4A-3.3 已把命令层接到 resolver 并完成三轮独立复审（`ACCEPT_WITH_LIMITATIONS`，0 个 P1/P2；最终 `5984036`/Slurm `3553349`：82 单元 / 30 CLI / 3 退出码 / 34 Python）；4A-3.4 已接线覆盖选项、全局 `schema = 2`、项目选择与 `doctor --profile`，首轮独立 Codex 复审（`2e2fe6e`/Slurm `3558170`）为 `AMEND_REQUIRED`（4 个 P2 + 3 个 P3），修复轮完成 `checked_profile` 复用、全局配置/Profile 目录逐分量 `NOFOLLOW`、无覆盖基线 provenance 与覆盖归因、闩锁先于选择 I/O、Clap 文本/JSON 脱敏、全局配置错误覆盖与门禁/doctor 强断言，完整 Slurm 验证为 `ca965bf`/`3558527`（91 单元 / 46 CLI / 3 退出码 / 34 Python，binary `7e0e572b…64a5`，manifest `f392a763…e5dd`）；第二轮独立 Codex CLI 复审仍判 `AMEND_REQUIRED`（0 个 P1；4 个 P2 + 4 个 P3），修复（`profiles_report` 复用缓存、原始路径分量校验、非 UTF-8 映射、闩锁先于覆盖解析、前任 stdout 夹具）与 4A-4 规范/矩阵澄清已由完整 Slurm `e516657`/`3558606` 验证（91 单元 / 47 CLI / 3 退出码 / 34 Python，binary `489ae82d…9306f`，manifest `9dcf7b4b…c82933`）；第三轮独立 Codex CLI 复审仍判 `AMEND_REQUIRED`（0 个 P1；3 个 P2 + 3 个 P3），修复（`205086c`：Registry 检查结果复用、枚举前删除失败关闭、中间 `/./` 与 `schema = -1` 负例、文档对齐、4A-4 归一化指纹与 B38 贡献记录绑定）与 Clippy 收尾（`7633e3e`）已由完整 Slurm `3558666` 验证（92 单元 / 47 CLI / 3 退出码 / 34 Python，binary `e94baac3…ffa6`，manifest `45557c92…f047`）；第四轮独立 Codex CLI 复审（`e3a9e3f`）仍判 `AMEND_REQUIRED`（0 个 P1；2 个 P2 均为 4A-4 文档：仅工作树不匹配候选的优先级 2 定义与 Runtime v2 单次一致快照；P3 测试计数已修），文档修订（`6a9884f`）后第五轮独立 Codex CLI 复审仍判 `AMEND_REQUIRED`（0 个 P1；2 个 P2 均为 4A-4 文档：请求/绑定工作树不一致缺少独立优先级 2 条件、撤销在最终检查后至派发提交前的同步窗口；P3 台账滞后已修），第六轮独立 Codex CLI 复审（`d585e03`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 个 P1；3 个 P2：目录路径本身替换未纳入同步且 B38(d) 承诺不可证明、缺失目录空快照与打不开即拒绝冲突、矩阵缺缺失目录基线；1 个 P3 选择报告状态滞后），修复为 `3dfdda8`；第七轮独立 Codex CLI 复审（`3dfdda8`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 个 P1；2 个 P2：写入方先持上层父目录 `LOCK_EX` 创建目录后 Runtime 只锁新下层目录可绕过同步、`G_now` 有效目录替换直接拒绝与回滚重试规则冲突；1 个 P3：`DEVELOPMENT_STATE` 两行审查历史止于第五轮），修复为 `761eaf9`；第八轮独立 Codex CLI 复审（`761eaf9`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 个 P1；2 个 P2：默认根 `$XDG_CONFIG_HOME` 符号链接别名在事务中被重指向另一规范目录且未定义固定目标语义或覆盖别名、跨父目录 rename 双父目录锁缺确定性取锁序可死锁；已确认第七轮两项与台账 P3 闭合），修复为 `ea42146`；第九轮独立 Codex CLI 复审（`ea42146`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 个 P1；1 个 P2：跨父目录 rename 仍有移动父目录死锁——第三写入方只锁 `/cfg` 重命名 `/cfg/a` 可与分别等待两个移动父目录锁的写入方形成循环等待，B38(d1) 误写“前缀目录在祖先之前”且夸大路径外父目录必与 Runtime 锁重叠；1 个 P3：B40 需限定独立别名父目录；已确认默认根固定语义闭合），本轮文档修订（写入方预计算所有受影响父目录完整祖先链并集与锁模式、按规范绝对路径原始字节字典序一次性取锁、锁后 `O_NOFOLLOW` 复核路径 inode、有效变化释放重试与安全失败关闭、移动父目录交错不形成循环等待、仅授权路径上的父目录/祖先保证与 Runtime 锁重叠、修正 B38(d1) 为祖先目录在后代之前、B40/§3/§9.1.1 限定独立别名父目录）提交为 `81a8bda`；第十轮独立 Codex CLI 复审（`81a8bda`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 个 P1；1 个 P2：移动父目录死锁仍可在取得共同祖先锁前的旧 inode 计划窗口发生——写入方按旧计划对已打开 A 阻塞等待 B，另一写入方按新路径锁 B 等待 A；2 个 P3：§3 打开规则缺独立别名父目录限定、4B 第四轮状态与台账不一致），已确认第九轮修正与 B39 闭合；修复提交 `a957b85`（§3 补齐独立别名父目录限定；§9.1.1 写入方预先固定含每目录预期 device/inode 的锁计划，自 `/` 向下逐分量经已持锁且核验父目录 fd 以 `O_NOFOLLOW` 重新打开核对 inode/普通目录后才允许对该分量 `flock` 阻塞，取锁前任何路径/父目录变化必须在阻塞于该分量或更下层锁前释放全部已取锁重算重试，绝不对旧 inode/旧句柄直接阻塞；多级缺失新建目录经已锁父目录打开核验后取 `LOCK_EX`；跨父目录 rename 明确移动先于共同祖先锁/旧 inode 计划交错时重开不符即释放重试、移动在持锁后因祖先锁冲突阻塞；B38(d1) 同步；4B 状态另由 `52b2965` 对齐）第十一轮独立 Codex CLI 复审（`730c54c`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：bind-mount 别名可反转 inode 锁序——`/cfg/a`=A、`/cfg/b`=B、`/cfg/b/auth` 为 A 的 bind mount，写入方先锁 A 等 B，Runtime 经 `/cfg/b/auth` 先锁 B 等 A，会形成阻塞等待；经确认第十轮移动父目录旧 inode 计划交错与 §3/B40 闭合），修复提交 `22d4923` 增加 §3/§9.1.1 单路径 inode 拓扑强制校验（`statx` mount ID 与 `/proc/self/mountinfo`：挂载项 `root == /`、同超级块不得多个挂载项、计划/路径不得重复 `(st_dev,st_ino,mount_id)`；挂载身份纳入 `G_snap`/最终复核；违规或不可读失败关闭为 `ROUTE_UNAUTHORIZED`）与 B38(d3)；第十二轮独立 Codex CLI 复审（`f8dced1`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：原 bind mount 已拒绝，但不同挂载命名空间/有效根视图可反转锁序且预检后注入挂载可重建循环，要求强制共享挂载命名空间与有效根、拓扑保持至释放锁并扩展 B38；1 P3 台账），已确认 4A-3.4 代码无阻塞缺陷与第十轮/第十一轮闭合项，本轮文档修订（§3/§9.1.1 强制共享密封挂载域、域内单路径 inode 拓扑、`G_snap`/`G_now` 域/根/mount 身份失败关闭、B38(d3) 三类交错与台账补齐）提交 `28f961a`；第十三轮独立 Codex CLI 复审（`28f961a`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：域内嵌套 slave mount 可在预检后接收域外上游 master 传播注入锁定路径子树/别名，要求接纳参与者前整棵挂载树递归私有并从传播元数据校验失败关闭、新增 B38 `(d3-iv)`；2 P3：夹具/事务结果分类与台账计数），已确认 4A-3.4 代码无阻塞缺陷，本轮文档修订（递归私有传播校验、`G_snap`/`G_now` 传播状态、B38 `(d3-iv)`、步骤 1 安全失败立即唯一 `ROUTE_UNAUTHORIZED`、台账计数补齐）提交 `a74860d`；第十四轮独立 Codex CLI 复审（`a74860d`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：写入方缺失目录流程先创建目录、最终传播元数据复核在后，最终复核失败可遗留 `agyflow/authorizations/` 新路径，与失败不执行变更冲突，要求发布任何新路径分量前成功完成最终复核并新增 B38/B39 夹具断言目标路径不变；已确认第十三轮传播注入与夹具/事务结果分类/台账 P3 全部闭合及 4A-3.4 代码无阻塞缺陷），本轮文档修订（写入方终检前移至现存祖先锁后、创建首个缺失目录前，失败目标路径不变；创建/锁定失败逆序清理本轮新建空目录；B39 增加最终元数据读取失败与清理夹具，B38 引用；台账补齐）提交 `38ce42c`；第十五轮独立 Codex CLI 复审（`38ce42c`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2：回滚失败可遗留部分路径——逐级创建并 fsync 新目录后若后续失败且删除返回 `EIO` 仍留下已发布 `agyflow/`，要求定义不完整路径不进入目标的发布点、规定不确定结果恢复并新增 B39 清理失败用例；1 P3：矩阵 §D 第十四轮修复行与验证证据漏记 `38ce42c`；已确认第十四轮排程/夹具、第十三轮传播注入/结果分类闭合且无代码阻塞缺陷），本轮文档修订（隐藏暂存树+单次原子不覆盖 `renameat2` 发布点、目标路径永无部分树、发布前失败/清理失败目标路径不变仅隐藏残留、rename/fsync 不确定结果按完整旧状态或完整新树恢复、B39 清理 `EIO`/rename 失败/fsync `EIO` 夹具与断言、补齐 `38ce42c` 与台账），提交 `21220f2`；第十六轮独立 Codex CLI 复审（`21220f2`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；3 P2 + 1 P3：P2（1）单分量发布语义歧义——仅对多级缺失要求暂存而 B39 已对单级要求，要求任何目标分量缺失都必须暂存并显式测试单分量且发布时记录已就绪；（2）不确定恢复部分闭合——creator bullet/B39 仍承诺 rename 失败目标不变，要求目标不变仅限明确拒绝（`EEXIST`/不支持原子不覆盖），新增发布实际生效但报错的不确定用例，rename 不确定与父 fsync `EIO` 均须完整协议恢复；（3）崩溃恢复缺存储契约——要求文件系统崩溃原子 rename 与 fsync 持久化前置条件、不可证明失败关闭，并将崩溃恢复与注入 fsync 错误分开覆盖；P3：矩阵第十四轮 verdict 行仍称第十五轮待审，要求后续台账补记 `21220f2`；已确认第十五轮回滚/清理失败夹具与 `38ce42c` 引用闭合、无 4A-3.4 代码阻塞缺陷），本轮文档修订（§3 新增崩溃原子发布前置条件（受信部署描述符验证崩溃原子不覆盖目录 rename 与目录 fsync 持久化顺序，不可证明提前失败关闭）；§9.1.1/矩阵 B38/B39 任何目标分量缺失（单级/多级）均强制隐藏暂存树且单级记录发布前已就绪；区分明确拒绝（目标不变）与不确定结果（不确认/不盲目回滚/失败关闭，rename 不确定及父 fsync `EIO` 均重走完整协议并可能见完整新树）；B39 新增单级 `authorizations/`+记录发布、声明/不确定 rename、独立崩溃/重启恢复夹具与前置条件不可证明失败关闭；补齐 `21220f2` 与台账），提交 `225f727`；第十七轮独立 Codex CLI 复审（`225f727`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；2 P2 + 0 P3：第 16 轮 P2(1) 单级/多级暂存与 P3 台账闭合；2 个 P2 为第 16 轮 P2(2)/P2(3) 部分闭合：（1）writer rule/B39 仍无条件要求发布实际生效报错时恢复必须看到完整新树，忽略父 `fsync(P)` 未持久前崩溃可恢复完整旧状态及合规写入方可在恢复取锁前改变目标；要求仅对无崩溃且无并发变更的活体夹具强制新树，一般恢复在锁下评估实际完整状态；（2）目标部分/混合状态断言不可测——失败多级发布后存活 `agyflow/` 而无 `authorizations/` 与合法单级缺失外观相同，重启协议无可信预期状态区分；要求明确 Runtime 检查证据并在 B39 覆盖，或将失败关闭限于可观察违规并把完整性作为夹具级受信预期状态断言；无 4A-3.4 代码阻塞缺陷），本轮文档修订（§3 补充父 `fsync(P)` 未持久前崩溃允许完整旧状态或完整新树、持久化后才必须新树；明确完整性为受信存储前置条件与崩溃夹具受信预期状态断言而非 Runtime 从尾目录缺失推断；§9.1.1/矩阵 B38/B39 将强制见完整新树限定为发布实际生效报错且进程未崩溃、恢复取锁前无合规写入方改变目标的无并发变更活体夹具，一般恢复（含崩溃/并发变更）在锁下评估实际完整状态；Runtime 失败关闭限于可观察违规（I/O、前置条件无法证明或明确报告违反、类型/域/密封/拓扑/记录校验等），合法单级缺失按正常空快照处理；B39 崩溃夹具使用受信预期状态 oracle 覆盖父 fsync 前/持久化后时点并断言绝无部分树；补齐 `225f727` 与台账），提交 `61d9e2f`；第十八轮独立 Codex CLI 复审（`61d9e2f`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2 + 1 P3：第 17 轮 P2(2) 闭合；第 17 轮 P2(1) 部分闭合——§3、writer rule 与 B39 已按无崩溃/无并发变更活体夹具限定强制新树，但 creator bullet 与 B38(d1) 仍将一般恢复限制为原完整旧状态或预期完整新树，合规写入方可在恢复取锁前替换记录产生二者之外的合法记录集，要求二者改为锁下评估实际状态且精确旧/新比较仅用于崩溃夹具 oracle；P3：CLI 覆盖报告范围仍称第四至第十六轮、剩余工作报告/验证证据历史仍称待第十七轮、规范头缺 `225f727`/计数/链接；无 4A-3.4 代码阻塞缺陷），本轮文档修订（creator bullet 与 B38(d1) 改为在锁下评估实际观察到的完整状态，可为原完整旧状态、原完整新树或恢复取锁前已有合规写入方变更后的其他合法完整记录集，不强制假设必然新树；精确原旧状态/预期完整新树比较仅保留于 B39 崩溃夹具受信预期状态 oracle；修正 CLI 报告审查范围与历史状态、规范头补 `225f727`/计数/详细台账链接；补齐 `61d9e2f` 与台账），提交 `80d4cd3`；第十九轮独立 Codex CLI 复审（`80d4cd3`/`7633e3e`/Slurm `3558666`）仍判 `AMEND_REQUIRED`（0 P1；1 P2 + 1 P3：第 18 轮 P2 部分闭合——creator bullet 与 B38(d1) 已按锁下实际状态评估，但 B39 与 writer rule 仍保留未限定“目标最终状态仅可为原完整旧状态或预期完整新树”的表述，期间合规记录替换会违反该断言，要求将二者限定为单次 rename 的直接效果（无后续合规变更时）并保留崩溃夹具 oracle 精确比较与无崩溃/无变更活体夹具完整新树期望；P3 部分闭合——CLI 报告范围已到十八轮、详细历史已标 `225f727` 已复审、规范头含提交/计数/链接，但剩余工作状态行裁决范围止于十七轮、roadmap 仍先重复旧/新恢复简写、role-routing 历史行用“见下/见上”位置引用；要求扩展范围、统一实际状态规则并按轮次命名引用；无 4A-3.4 代码阻塞缺陷），本轮文档修订（§9.1.1 writer rule 与矩阵 B39 将“目标最终状态仅可为完整旧状态或完整新树”限定为单次 rename 的直接效果（在无后续合规写入方变更时），明确不限制恢复取锁前合规写入方对记录集作出其他合法完整变更，精确原旧/预期新树比较仅保留于 B39 崩溃夹具受信预期状态 oracle，保留无崩溃/无变更活体生效报错夹具须见完整新树；剩余工作状态行裁决范围扩展至第十八轮；roadmap 统一为锁下实际状态评估表述；role-routing 历史行改为按轮次命名引用；补齐 `80d4cd3` 与台账），提交 `9d5bb1f`；第二十轮独立 Codex CLI 复审（`9d5bb1f`/`7633e3e`/Slurm `3558666`）判 `AMEND_REQUIRED`（0 P1；0 P2 + 1 P3：第 19 轮 P2 及剩余第 18 轮 P2 闭合；第 19 轮 P3 部分闭合——role-routing `80d4cd3` 修复行同述待第十九轮与已由第十九轮复审、`DEVELOPMENT_STATE` 当前独立审查行先称第十八轮修订待第十九轮复审与批准后记录第十九轮完成裁决，要求两处改记第十九轮已完成，仅将待审状态留给第十九轮修订与第二十轮复审；无 4A-3.4 代码阻塞缺陷或 4A-4 技术设计阻塞），本轮文档修订（role-routing `80d4cd3` 修复行仅记已由第十九轮复审；`DEVELOPMENT_STATE` 当前独立审查行将第十八轮修订记为已由第十九轮复审、第十九轮修订记为已由第二十轮复审；统一九份台账记录第二十轮裁决与修复，补齐 `9d5bb1f`），提交 `fe2bdfc`；第二十一轮独立 Codex CLI 复审（`fe2bdfc`/`7633e3e`/Slurm `3558666`）判 `AMEND_REQUIRED`（0 P1；0 P2 + 1 P3：第 20 轮 P3 部分闭合——两处指正已落地，role-routing `80d4cd3` 修复行、`DEVELOPMENT_STATE` 当前独立审查行及 binding matrix 第十九轮裁决行均记已完成相应复审，但 role-routing 第十九轮裁决行仍以 `待第二十轮复审` 结尾、第二十轮修复摘要仍称第十九轮修订待第二十轮复审与批准，roadmap 第二十轮计数缺前轮发现闭合状态；要求改记第二十轮复审完成、仅第二十一轮修订待第二十二轮复审，并在 roadmap 补闭合状态或链接；无 4A-3.4 代码阻塞缺陷或 4A-4 技术设计阻塞），本轮文档修订（role-routing 第十九轮裁决行改记已由第二十轮复审，第二十轮修复摘要改记第十九轮修订已由第二十轮复审，roadmap 补第二十轮闭合状态与绑定矩阵链接；统一九份台账记录第二十一轮裁决、修复与待第二十二轮复审，补齐 `fe2bdfc`）待第二十二轮独立复审；4B 隔离候选经第六至第八轮 `AMEND_REQUIRED` 与修复（`e27bc9e`/`3559143` 108/108、`3559145` PASS；`c7f149f`/`3559293` 135/135、`3559294` PASS；`abc0c1f`/`3559389` 151/151、`3559390` PASS），第九轮独立 Codex CLI 复审（`abc0c1f`）判 `ACCEPT`（隔离只读候选，未激活，生产修改/激活仍禁止）；授权记录仍只有设计（方案 B + 七个 `AUTHORIZATION_RECORD_*` 诊断码待批准，规范增加 validation 全局门、记录集全局前置条件与至多一条生效记录贡献），跨语言向量与 `RUNTIME_REQUIRED` 项全部未实现。因此 4A-1 的交付是**契约冻结**，不是能力上线。4A-2 的增量只强化「已授权绑定」的校验层：M5/M6 与 Controller/Reviewer 分离已由代码强制；4A-3.1 已实现 Profile 文档层与 `STRUCTURE` 阶段诊断；4A-3.2 已实现 resolver 与授权判定并关闭（`b8b0387`/`3552725`），但授权记录尚未实现，`gate` 仍为 `DENY`；违规项按「阶段 → 槽位 → 字段 → 码」排序，阶段按码族划分（能力先于回退）；`ROLE_BINDING_MISSING`、`FALLBACK_CHAIN_TOO_LONG`、`CAPABILITY_MISSING` 在 resolver 内是对已解析 Profile 不可达的防御分支。

## 15. 复审修订记录

| 轮次 | 结论 | 处置 |
|---|---|---|
| 4A-3.4 第十轮（Codex CLI，`81a8bda`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；1 个 P2 + 2 个 P3） | P2：移动父目录死锁仍可在取得共同祖先锁前的旧 inode 计划窗口发生（写入方按旧计划对已打开 A 阻塞等待 B，另一写入方按新路径锁 B 等待 A），规范改为预先固定含每目录预期 device/inode 的锁计划，自 `/` 向下逐分量必须经已持锁且核验父目录 fd 以 `O_NOFOLLOW` 重新打开核对 inode/普通目录后才允许对该分量阻塞取锁，取锁前任何路径/父目录变化必须在阻塞于该分量或更下层锁前释放全部已取锁重算重试，多级缺失新建目录同样核验后取 `LOCK_EX`，跨父目录 rename 明确移动先于共同祖先锁/旧 inode 计划交错时重开不符即释放重试、持锁后移动因祖先锁冲突阻塞，B38(d1) 同步；规范 §3 打开规则补齐独立别名父目录限定。P3：§3 别名限定缺失；4B 第四轮状态与台账不一致（另由 `52b2965` 对齐）。已确认第九轮修正与 B39 闭合；修复提交 `a957b85`，代码无改动，已由第十一轮复审。 |
| 4A-3.4 第十一轮（Codex CLI，`730c54c`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；1 个 P2 + 1 个 P3） | P2：bind-mount 别名反转锁序（`/cfg/a`=A、`/cfg/b`=B、`/cfg/b/auth` bind mount A；跨父目录写入方先锁 A 等 B，Runtime 经 `/cfg/b/auth` 先锁 B 等 A，拓扑稳定、`O_NOFOLLOW`/路径核验均通过），规范增加单路径 inode 拓扑强制校验（`root == /`、同超级块不得重复挂载、计划/路径不得重复 `(st_dev,st_ino,mount_id)`、挂载身份纳入 `G_snap`/最终复核、违规或不可读失败关闭为 `ROUTE_UNAUTHORIZED`）并新增 B38(d3)；P3：4B 台账需记录第五轮 `AMEND_REQUIRED` 与新候选证据（本次同步）。已确认第十轮移动父目录旧 inode 计划交错、§3 别名限定与 B40 闭合；修复提交 `22d4923` 并同步 4B 台账（第六至第八轮 `AMEND_REQUIRED` 与修复，最终 `abc0c1f` 第九轮 `ACCEPT`，Slurm `3559389`/`3559390`），已由第十二轮复审 |
| 4A-3.4 第十二轮（Codex CLI，`f8dced1`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；1 个 P2 + 1 个 P3） | P2：原 bind mount 已在稳定共享命名空间拒绝，但写入方与 Runtime 处于不同挂载命名空间/不同有效根视图时（A 在写入方 `/cfg/a`、在 Runtime `/cfg/b/auth`，双方同见 B 于 `/cfg/b`，各自本地挂载表均合法）仍可反转 inode 锁序；预检后、阻塞取锁前注入挂载也可重建循环；要求所有参与者共享受强制挂载命名空间与有效根、拓扑保持至全部锁释放或采用容忍别名的锁协议，扩展 B38 覆盖两种调度，并明确目录校验不证明公共 chroot 视图或普通文件/overlay backing 无别名。P3：`VALIDATION_EVIDENCE` 缺 Track B 第五轮结论与作业 `3559017`/`3559019`/`3559024`/`3559026`；CLI 覆盖与 Profile 选择报告仍称第十一轮待复审。修复增加强制共享密封挂载域（可信启动描述符固定挂载命名空间/有效根、能力丢弃+`no_new_privs`+seccomp/LSM 禁止挂载与命名空间变更、首次阻塞取锁前/每次重试/最终复核失败关闭）、域内单路径 inode 拓扑、`G_snap`/`G_now` 域/根/mount 身份、B38(d3) 三类交错与夹具断言，并补齐台账；代码无改动，已由第十三轮复审 |
| 4A-3.4 第十三轮（Codex CLI，`28f961a`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；1 个 P2 + 2 个 P3） | P2：挂载传播缺口——域内嵌套 slave mount 可在预检后接收域外上游 master 的挂载事件并在原锁定路径注入子树挂载/别名，期间命名空间身份、有效根与参与者 syscall 限制均不变；要求可信启动上下文接纳参与者前将整棵挂载树递归设为 private、从传播元数据验证并失败关闭，新增 B38 `(d3-iv)`。P3：B38(d3) 要求全部夹具阻塞前失败关闭与真实 mount 被有效密封拒绝时仅该操作失败且合规请求可继续分类不一致；最终复核检测密封/挂载不一致应唯一 `ROUTE_UNAUTHORIZED` 与事务步骤 1 任何 `G_now` 变化均重试冲突；`DEVELOPMENT_STATE` 4A-4 行仍称第十二轮待审、roadmap 与 Profile 选择报告缺最新发现计数。修复补充递归私有传播元数据校验、传播状态纳入 `G_snap`/`G_now`、B38 `(d3-iv)` 与夹具/事务分类统一、台账计数补齐；代码无改动，已由第十四轮复审 |
| 4A-3.4 第十四轮（Codex CLI，`a74860d`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；1 个 P2 + 0 个 P3） | P2：写入方缺失目录发布顺序缺口——多级缺失目录流程先创建目录、最终传播元数据复核在取得完整锁集后；写入方可先创建 `agyflow/authorizations/`，随后最终传播元数据读取失败却遗留新路径，与规范“失败时不执行变更”冲突；要求在任何新路径分量发布前成功完成最终复核并新增 B38/B39 夹具（预检通过、最终元数据读取失败、断言目标路径不变）。已确认第十三轮挂载传播注入（1 P2）、夹具/事务结果分类与台账（2 P3）全部闭合；4A-3.4 代码无阻塞缺陷。修复将最终复核前移至取得现存祖先锁后、创建首个缺失目录前，失败释放锁且目标路径不变；创建/锁定失败逆序删除本轮新建空目录；完整锁集后复核区分非本轮分量变化重试与本轮新建分量失败清理；B39 增加最终元数据读取失败与中途创建失败清理夹具，B38 同步引用；台账计数补齐；代码无改动，已由第十五轮复审 |
| 4A-3.4 第十五轮（Codex CLI，`38ce42c`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；1 个 P2 + 1 个 P3） | P2：回滚失败可遗留部分路径——写入方在目标路径逐级创建并 fsync 新目录后才继续下一级；若创建并 fsync `agyflow/` 后后续打开/核验失败且删除返回 `EIO`，虽不写记录并返回失败仍留下已发布 `agyflow/`；要求定义保持不完整路径不进入目标的发布点、规定不确定文件系统结果恢复并新增 B39 注入清理失败用例。P3：矩阵 §D 第十四轮修复行与验证证据漏记修复提交 `38ce42c`。已确认第十四轮排程与夹具闭合、第十三轮传播注入/结果分类闭合，4A-3.4 代码无阻塞缺陷。修复将缺失目录创建改为隐藏暂存树+单次原子不覆盖 `renameat2` 发布点（目标路径永不出现部分树；发布前失败/清理失败目标路径保持原状仅隐藏暂存残留且加载器忽略；rename/fsync 不确定结果按完整旧状态或完整新树恢复并失败关闭），B39 注入清理 `EIO`/rename 失败或目标存在/fsync `EIO` 夹具与断言，补齐 `38ce42c` 与台账；代码无改动，已由第十六轮复审 |
| 4A-3.4 第九轮（Codex CLI，`ea42146`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；1 个 P2 + 1 个 P3） | P2：跨父目录 rename 双父目录锁仍可被移动父目录交错死锁（第三写入方仅锁 `/cfg` 重命名 `/cfg/a`，与分别获取两个移动父目录锁的写入方循环等待），规范未要求写入方阻塞前固定完整祖先锁集合与模式；B38(d1) 误写“前缀目录在祖先之前”且夸大授权路径外父目录必与 Runtime 锁重叠（改为预计算完整祖先链并集、阻塞前确定 `LOCK_EX`/`LOCK_SH`、按规范绝对路径原始字节字典序一次性取锁并向 `O_NOFOLLOW` 复核路径 inode、有效变化释放重试/失败关闭，B38(d1) 同步并改为“祖先目录在其后代之前”，明确仅授权路径上的父目录/祖先保证与 Runtime 锁集合重叠）。P3：B40 别名父目录不总在锁链外（限定独立别名父目录并说明若同时是规范路径祖先则已锁/复核）。已确认默认根事务固定语义闭合；代码无改动，已由第十轮复审 |
| 4A-3.4 第十六轮（Codex CLI，`21220f2`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；3 个 P2 + 1 个 P3） | P2（1）单分量发布语义歧义——writer 规则/creator bullet/B38(d1) 仅对多级缺失要求暂存而 B39 已对单级要求；要求任何目标分量缺失均强制暂存并显式测试单分量且记录发布前已就绪；（2）不确定恢复部分闭合——主规则不确认/不盲目回滚/重走协议，但 creator bullet 与 B39 仍承诺 rename 失败目标不变；要求目标不变仅限明确拒绝（`EEXIST`/不支持原子不覆盖），新增发布实际生效但报错的不确定 B39 用例，rename 不确定及父 fsync `EIO` 均须完整协议恢复；（3）崩溃恢复缺存储契约——规定文件系统崩溃原子 rename 与 fsync 持久化前置条件、不可证明失败关闭，并将崩溃恢复与注入 fsync 错误分开覆盖。P3：矩阵第十四轮 verdict 行仍称第十五轮待审；要求台账补记 `21220f2`。已确认第十五轮回滚/清理失败夹具与 `38ce42c` 引用闭合、无 4A-3.4 代码阻塞缺陷。修复改为任何缺失分量均隐藏暂存树（单级记录发布前就绪）、明确拒绝/不确定结果分离并完整协议恢复、§3 崩溃原子前置条件及 B39 独立崩溃恢复夹具；已由第十七轮复审 |
| 4A-3.4 第十六轮修复轮（文档-only，提交 `225f727`，已由第十七轮复审） | 上述 3 个 P2 + 1 个 P3：§3 新增崩溃原子发布前置条件（受信部署描述符验证崩溃原子不覆盖目录 rename 与目录 fsync 持久化顺序，不可证明失败关闭）；§9.1.1/矩阵 B38/B39 任何目标分量缺失（单级/多级）均强制隐藏暂存树且单级记录发布前已就绪；明确拒绝（目标不变）与不确定结果（不确认/不盲目回滚/失败关闭，rename 不确定及父 fsync `EIO` 均重走完整协议并可能见完整新树）分离；B39 新增单级 `authorizations/`+记录发布、声明/不确定 rename、独立崩溃/重启恢复夹具与前置条件不可证明失败关闭；补齐 `21220f2` 与台账；代码 `7633e3e`/Slurm `3558666` 不变，已由第十七轮复审 |
| 4A-3.4 第八轮（Codex CLI，`761eaf9`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；2 个 P2） | P2：默认根 `$XDG_CONFIG_HOME` 可为符号链接，事务中被重指向另一规范目录时旧目标复核仍通过，未定义规范目标固定语义或覆盖别名（明确单次命令/派发事务固定 `canonicalize` 结果、不重新解析别名、不切换/混用授权源，新增 B40）；跨父目录 rename 需同时锁源/目标父目录但缺确定性顺序，反向 rename 可死锁（改为按两条规范绝对路径原始字节字典序（前缀目录在前）依次取 `LOCK_EX` 并持有至两项目录 fsync，无法核对则失败关闭不执行 rename，B38(d1) 同步）。已确认第七轮写入方先持锁交错、`G_now` 有效变动回滚/安全失败分类、台账 P3 闭合；代码无改动，已由第九轮复审 |
| 4A-3.4 第十七轮（Codex CLI，`225f727`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；2 个 P2 + 0 个 P3） | 第 16 轮 P2(1) 单级/多级暂存与 P3 台账闭合；第 16 轮 P2(2) 部分闭合：writer rule/B39 仍无条件要求发布实际生效报错时恢复必须看到完整新树，忽略父 fsync 未持久前崩溃可恢复完整旧状态及合规写入方可在恢复取锁前改变目标；要求仅无崩溃且无并发变更活体夹具强制新树，一般恢复在锁下评估实际完整状态。第 16 轮 P2(3) 部分闭合：目标部分/混合状态断言不可测——失败多级发布后存活 `agyflow/` 而无 `authorizations/` 与合法单级缺失外观相同，重启协议无可信预期状态区分；要求明确 Runtime 检查证据并在 B39 覆盖，或将失败关闭限于可观察违规并把完整性作为夹具级受信预期状态断言。无 4A-3.4 代码阻塞缺陷；已由第十八轮复审 |
| 4A-3.4 第十七轮修复轮（文档-only，提交 `61d9e2f`，已由第十八轮复审） | 上述 2 个 P2：§3 补充父 `fsync(P)` 未持久前崩溃允许完整旧状态或完整新树、持久化后才必须新树，完整性明确为受信存储前置条件与崩溃夹具受信预期状态断言而非 Runtime 从尾目录缺失推断；§9.1.1/矩阵 B38/B39 强制见完整新树仅限发布实际生效报错且进程未崩溃、恢复取锁前无合规写入方改变目标的无并发变更活体夹具，一般恢复（含崩溃/并发变更）在锁下评估实际完整状态；Runtime 失败关闭限于可观察违规，合法单级缺失按正常空快照处理；B39 崩溃夹具使用受信预期状态 oracle 覆盖父 fsync 前/持久化后时点并断言绝无部分树；补齐 `225f727` 与台账；代码 `7633e3e`/Slurm `3558666` 不变，已由第十八轮复审 |
| 4A-3.4 第十八轮（Codex CLI，`61d9e2f`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；1 个 P2 + 1 个 P3） | 第 17 轮 P2(2) 闭合；第 17 轮 P2(1) 部分闭合：§3、writer rule 与 B39 已按无崩溃/无并发变更活体夹具限定强制新树，但 creator bullet 与 B38(d1) 仍将一般恢复限制为原完整旧状态或预期完整新树，合规写入方可在恢复取锁前替换记录产生二者之外的合法记录集，要求二者改为锁下评估实际状态且精确旧/新比较仅用于崩溃夹具 oracle。P3：CLI 覆盖报告范围仍称第四至第十六轮、剩余工作报告/验证证据历史仍称待第十七轮、规范头缺 `225f727`/计数/链接。无 4A-3.4 代码阻塞缺陷；修复改为锁下实际状态评估并统一台账，已由第十九轮复审 |
| 4A-3.4 第十八轮修复轮（文档-only，提交 `80d4cd3`，已由第十九轮复审） | 上述 1 个 P2 + 1 个 P3：creator bullet 与 B38(d1) 改为在锁下评估实际观察到的完整状态（可为原完整旧状态、原完整新树或恢复取锁前已有合规写入方变更后的其他合法完整记录集，不强制假设必然新树）；精确原旧状态/预期完整新树比较仅保留于 B39 崩溃夹具受信预期状态 oracle；修正 CLI 报告审查范围与历史状态、规范头补 `225f727`/计数/详细台账链接；补齐 `61d9e2f` 与台账；代码 `7633e3e`/Slurm `3558666` 不变，已由第十九轮复审 |
| 4A-3.4 第十九轮（Codex CLI，`80d4cd3`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；1 个 P2 + 1 个 P3） | 第 18 轮 P2 部分闭合：creator bullet 与 B38(d1) 已按锁下实际状态评估，但 B39 与 writer rule 仍保留未限定“目标最终状态仅可为原完整旧状态或预期完整新树”的表述，期间合规记录替换会违反该断言，要求限定为单次 rename 的直接效果（无后续合规变更时）并保留崩溃夹具 oracle 精确比较与无崩溃/无变更活体夹具完整新树期望。P3 部分闭合：CLI 报告范围已到十八轮、详细历史已标 `225f727` 已复审、规范头含提交/计数/链接，但剩余工作状态行裁决范围止于十七轮、roadmap 仍先重复旧/新恢复简写、role-routing 历史行用“见下/见上”位置引用；要求扩展范围、统一实际状态规则并按轮次命名引用。无 4A-3.4 代码阻塞缺陷；修复限定直接效果表述并统一台账，已由第二十轮复审（P2 闭合；P3 部分闭合，见下） |
| 4A-3.4 第十九轮修复轮（文档-only，提交 `9d5bb1f`，已由第二十轮复审） | 上述 1 个 P2 + 1 个 P3：§9.1.1 writer rule 与矩阵 B39 将“目标最终状态仅可为完整旧状态或完整新树”限定为单次 rename 的直接效果（无后续合规写入方变更时），不限制恢复取锁前合规写入方对记录集作出其他合法完整变更，精确原旧/预期新树比较仅保留于 B39 崩溃夹具受信预期状态 oracle，保留无崩溃/无变更活体生效报错夹具须见完整新树；剩余工作状态行裁决范围扩展至第十八轮；roadmap 统一为锁下实际状态评估表述；role-routing 历史行改为按轮次命名引用；补齐 `80d4cd3` 与台账；代码 `7633e3e`/Slurm `3558666` 不变，已由第二十轮复审（P2 闭合；P3 部分闭合，见下） |
| 4A-3.4 第二十轮（Codex CLI，`9d5bb1f`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；0 个 P2 + 1 个 P3） | 第 19 轮 P2 与剩余第 18 轮 P2 闭合；第 19 轮 P3 部分闭合：role-routing `80d4cd3` 修复行同述待第十九轮与已由第十九轮复审、`DEVELOPMENT_STATE` 当前独立审查行先称第十八轮修订待第十九轮复审与批准后记录第十九轮完成裁决，要求两处改记第十九轮已完成，仅将待审状态留给第十九轮修订与第二十轮复审。无 4A-3.4 代码阻塞缺陷或 4A-4 技术设计阻塞；修复改记第十九轮已完成并统一台账，已由第二十一轮复审（P2 闭合；P3 部分闭合，见下） |
| 4A-3.4 第二十轮修复轮（文档-only，提交 `fe2bdfc`，已由第二十一轮复审） | 上述 1 个 P3：role-routing `80d4cd3` 修复行仅记已由第十九轮复审；`DEVELOPMENT_STATE` 当前独立审查行将第十八轮修订记为已由第十九轮复审、第十九轮修订记为已由第二十轮复审；统一九份台账记录第二十轮裁决与修复，补齐 `9d5bb1f`；代码 `7633e3e`/Slurm `3558666` 不变，已由第二十一轮复审（P2 闭合；P3 部分闭合，见下） |
| 4A-3.4 第二十一轮（Codex CLI，`fe2bdfc`/`7633e3e`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；0 个 P2 + 1 个 P3） | 第 20 轮 P3 部分闭合：两处指正已落地，role-routing `80d4cd3` 修复行、`DEVELOPMENT_STATE` 当前独立审查行及 binding matrix 第十九轮裁决行均记已完成相应复审，但 role-routing 第十九轮裁决行仍以 `待第二十轮复审` 结尾、第二十轮修复摘要仍称第十九轮修订待第二十轮复审与批准，roadmap 第二十轮计数缺前轮发现闭合状态；要求改记第二十轮复审完成、仅第二十一轮修订待第二十二轮复审，并在 roadmap 补闭合状态或链接。无 4A-3.4 代码阻塞缺陷或 4A-4 技术设计阻塞；修复改记第二十轮复审完成并补 roadmap 闭合状态，已由第二十二轮复审 `ACCEPT` |
| 4A-3.4 第二十一轮修复轮（文档-only，提交 `6c61003`，已由第二十二轮复审） | 上述 1 个 P3：role-routing 第十九轮裁决行改记已由第二十轮复审，第二十轮修复摘要改记第十九轮修订已由第二十轮复审，roadmap 补第二十轮闭合状态与绑定矩阵链接；统一九份台账记录第二十一轮裁决、修复与待第二十二轮复审，补齐 `fe2bdfc`；代码 `7633e3e`/Slurm `3558666` 不变，已由第二十二轮复审 `ACCEPT` |
| 4A-3.4 第二十二轮（Codex CLI，`6c61003`/`7633e3e`/Slurm `3558666`） | `ACCEPT`（0 个 P1；0 个 P2 + 0 个开放 P3） | 第 21 轮 P3 闭合；4A-3.4 实现与 4A-4 设计通过独立复审；第二十二轮 `ACCEPT` 批准 4A-4 方案 B、七个追加诊断码与 §13 步骤 1–5 实现；生产激活仍禁止 |
| 4A-3.4 第七轮（Codex CLI，`3dfdda8`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；2 个 P2 + 1 个 P3） | P2：写入方先持 `$XDG_CONFIG_HOME` `LOCK_EX` 创建 `agyflow/` 后 Runtime 只锁新出现的下层目录可绕过同步（改为固定锁定根 `/`、对路径上全部已存在目录自上而下持 `LOCK_SH`，写入方按父目录 `LOCK_EX` 取锁并覆盖该交错，B39 增补）；`G_now` 有效目录替换直接 `ROUTE_UNAUTHORIZED` 与回滚重试规则冲突（定义有效普通目录结构/内容变化回滚并完整重试，符号链接/错误类型/锁或路径核验失败/持续不稳定才 `ROUTE_UNAUTHORIZED`）。P3：`DEVELOPMENT_STATE` 两行审查历史止于第五轮。代码无改动，已由第八轮复审 |
| 4A-3.4 第六轮（Codex CLI，`d585e03`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；3 个 P2 + 1 个 P3） | P2：授权目录路径本身被替换不在文件锁规则内且非协作 `G_now` 后改动不可检测（增加锚点目录 `LOCK_SH`/`LOCK_EX` 同步目录创建/删除/替换，B38(d) 拆为协作写入方阻塞等待 (d1) 与 `G_now` 前可观察变动回滚重试 (d2)，明确不承诺内核级不可变）；§3 缺失目录空快照与 §9.1.1 打不开即拒绝冲突（规范缺失目录由锚点在锁下取同步空快照，基线正常判定，新增 B39）；P3 选择报告状态更新为待第七轮。代码无改动，已由第七轮复审 |
| 4A-3.4 第五轮（Codex CLI，`6a9884f`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；2 个 P2 + 2 个 P3） | P2：请求 `worktree` 与有效配置绑定工作树不一致缺少独立于候选记录/信封的优先级 2 条件（改为优先级 2 (i)/(ii) 两条件，B11 的 Runtime 映射限定到 B36(f)，新增 B36(g)）；撤销/记录在最终元数据检查后到派发事务提交前存在无同步窗口（补 §9.1.1 授权目录 `LOCK_SH`/`LOCK_EX` 同步规则与快照代贯穿至提交、回滚重试/失败关闭，B38(d) 覆盖该区间撤销）。P3：台账补第四轮记录与测试计数已修。代码无改动，已由第六轮复审 |
| 4A-3.4 第四轮（Codex CLI，`e3a9e3f`/Slurm `3558666`） | `AMEND_REQUIRED`（0 个 P1；2 个 P2 + 1 个 P3） | P2：§6/§9.1 仅 `worktree_id` 不匹配的候选记录在 `contributors` 中消失导致优先级 2 无法命中（改为 `binding_match_core` / `active_candidate` / `contributors_candidate` 先于 `worktree_match` 判定，并在 B38(b) 明确排除）；Runtime v2 步骤 3 二次重读记录摘要可与首次贡献判定跨快照（改为单次不可变 `R_snap` 快照，变动完整重试否则失败关闭，B36/B38 同步）。P3：选择报告测试计数更新为 176。修复为文档-only `6a9884f`，已由第五轮复审 |
| 4A-3.4 第三轮（Codex CLI，`e516657`/Slurm `3558606`） | `AMEND_REQUIRED`（0 个 P1；3 个 P2 + 3 个 P3） | P2：Registry 校验后重读影响解析/列表、优先级 1 指纹掩盖记录/工作树拒绝的 B36(c)–(f) 唯一 reason、Runtime v2 未绑定重算贡献记录的存在性/`id`/`sha256`；P3：前两轮配置/闩锁/断言/词表关闭确认、枚举前删除、中间 `/./` 与文档对齐。修复（`205086c`）与 Clippy 收尾（`7633e3e`）已通过完整 Slurm `3558666`（92 单元 / 47 CLI / 3 退出码 / 34 Python），已由第四轮复审 |
| 4A-3.4 第二轮（Codex CLI，`ca965bf`/Slurm `3558527`） | `AMEND_REQUIRED`（0 个 P1；4 个 P2 + 4 个 P3） | P2：`profiles list` 选中行第二读竞态、自定义 Profile 目录 `./..` 原始字节校验、4A-4 最终绑定 M1–M10 与 Runtime v2 全记录集复核、共享 `worktree_id` 派生与唯一 v2 reason；P3：全局配置兼容/报告措辞、畸形覆盖先报语法未先报闩锁、缺少前任原始 stdout 夹具、B16/B18 删除与 `REVOKED` 区分。修复（`8efb180`）与测试收尾（`c377dd0`/`e516657`）已通过完整 Slurm `e516657`/`3558606`（91 单元 / 47 CLI / 3 退出码 / 34 Python），已由第三轮复审 |
| 4A-3.4 首轮（Codex CLI A1，`2e2fe6e`/Slurm `3558170`） | `AMEND_REQUIRED`（0 个 P1；4 个 P2 + 3 个 P3） | P2：选择 pin 校验后重读、Profile/全局配置跟随符号链接分量、无覆盖输出/覆盖 provenance 回归、4A-4 谓词允许基线短路重叠与多记录贡献；P3：全局配置错误负例覆盖、脱敏/闩锁断言偏窄、若干回归断言偏弱。修复轮（`checked_profile` 缓存、dirfd `NOFOLLOW` 分量、基线 provenance 恢复与原始声明归因、闩锁先于选择 I/O、Clap 脱敏、七码/谓词/全局前置条件）已实现并通过完整 Slurm `ca965bf`/`3558527`，已由第二轮复审 |
| 4A-3.3 第三轮（`5984036`/`fc53efb`） | `ACCEPT_WITH_LIMITATIONS`（0 个 P1/P2） | 第二轮 1 个 P2 + 7 个 P3 关闭；8 项文档/覆盖 P3 记录在案，其中 5 项（矩阵状态、台账索引、路径枚举、`pending`/list 文档、示例笔误）已修，余 3 项随覆盖选项增量 |
| 4A-3.3 第二轮（`c389e9c`） | `ACCEPT_WITH_LIMITATIONS`（0 个 P1；1 个新 P2） | 首轮 2 个 P2 与 9 个 P3 关闭；新 P2：只接受标量使 `required_capabilities`/`fallbacks` 不可解释（`5984036`/`3553349` 改为只拒绝对象） |
| 4A-3.3 首轮（`fd359b8`） | `ACCEPT_WITH_LIMITATIONS`（0 个 P1；2 个 P2 + 11 个 P3） | P2：explain 对未授权 Profile 退出 0；`models list --role` 丢弃 `MODEL_ID_UNSAFE`。修复 `c389e9c`/`3553254` |
| 4A-3.2 第五轮（`b8b0387`） | `ACCEPT_WITH_LIMITATIONS`（**4A-3.2 关闭**；0 个 P1/P2） | 6 个 P3 随 4A-3.3：`DEVELOPMENT_STATE` 轮次摘要、CFG-FB-01/ EFFORT-06/ CAP-04 引用强度、信封顶层摘要说明、`runtime` 不属 `inspect` 证明的注释 |
| 4A-3.2 第四轮（`964fafa`） | `AMEND_REQUIRED`（1 个 P2：`Policy` 决策字段仍为 `pub`，failed → PASS 改写可授权；6 处 §12.1 映射无专属断言） | 决策字段改为私有、`inspect` 成为唯一生产构造器；补齐 E1/EFFORT-06 与引用修正；CLI 信封改为 `effective` = `E`、自指字段留在信封层（`b8b0387`/`3552725`） |
| 第一轮（4A 文档） | `AMEND_REQUIRED`（6 个 P1） | 补齐错误码词表、统一指纹与分帧、冻结授权谓词、改 dirfd 路径原语、拆分 effort 语义、记录 revision 绑定 |
| 第二轮（`edd9404`） | `AMEND_REQUIRED`（0 个 P1；2 个 FAIL-P2 + 4 个 finding-P2） | 谓词 (c) 覆盖 R0/R7/R8 强制 effort；M8 补 `timeout_s` 上限；`E` 排除 `fingerprint_input` 自指；Runtime reason code 与 AgyFlow blocker 分层命名；通配码枚举；全局配置补 dirfd 规则 |
| 第三轮（`b73120c`） | `AMEND_REQUIRED`（0 个 P1；5 个 P2） | 等价断言收窄到授权字段；冻结码优先级（专用码不得被 `POLICY_CONSTRAINT_CONFLICT` 覆盖）；reason code 改名 `WORKTREE_CONFIG_MISMATCH`；全局配置负例改为「补齐前 `BLOCKED`、不得删除」并补追溯；§7.3 补自指字段 |
| 第四轮（`2d87d77`） | `AMEND_REQUIRED`（1 个 FAIL-P2 + 1 个 P2） | 全局配置负例改名到 `$XDG_CONFIG_HOME/agyflow`、根符号链接改判正例；补「同一事实命中多码」裁决 |
| 第五轮（`c11ef7a`） | `ACCEPT_WITH_LIMITATIONS`（**4A-1 PASS**） | 三项文档精度残留（CFG-CFG-07 码列、`MODEL_EXCLUDED` 可达性、负例函数名）已按复核方最小修复落地；可进入 4A-2 |
| 4A-2 增量 1（`9ee2655`） | `ACCEPT_WITH_LIMITATIONS`（0 个 P1） | P2-1 身份谓词、P2-2 排除清单强制已由增量 2 修复；P3-1 角色标签 pinning、P3-2 上限抬高负例、P3-3 指纹公式入 Schema §5、P3-4 未知字段负例扩面一并闭环 |
| 4A-2 增量 2（`58c7a69`） | `ACCEPT_WITH_LIMITATIONS`（0 个 P1；2 个 P2 + 4 个 P3） | P2-A M3 回退 Agent 未冻结、P2-B 空白排除条目、P3-C 闸门测试、P3-D §5 未落地、P3-E 未知 CLI 收紧、P3-F 装饰字段；均由 `b4a4c67` 修复 |
| 4A-2 增量 2 复审修复（`b4a4c67`） | `ACCEPT_WITH_LIMITATIONS`（0 个 P1） | 排除条目仅拒绝纯空白，`"*"`/前导空格/双空格/`"a/*/"` 仍可「解析成功但永不命中」（P2 残留）；`matches_constraints` 缺 reviewer 身份等式（P3）；两处 CLI 排除负例靠重复键在解析阶段失败。均由 `1d73ef0` 处理（job `3551627`），待末轮复审 |
| 4A-2 末轮（`1d73ef0`） | `ACCEPT`（0 个 P1/P2；4 个 P3） | 排除归一化、reviewer 身份等式、CLI 负例证据力均闭合；P3 为措辞与文法对齐，由 `d882056` 处理（job `3551652`） |
| 4A-2 收尾（`d882056`） | `ACCEPT`（0 个 P1/P2；1 个措辞 P3） | 文法对齐与上限、注释、断言防呆闭合；措辞由 `c97b047` 修正（job `3551672`） |

| 4A-4 实现首轮（Codex CLI，`7983010`/`0820eec`/Slurm `3561921`） | `AMEND_REQUIRED`（0 P1；5 P2 + 3 P3） | P2：R8 pinned Reviewer Agent、最终绑定主模型/回退重复、默认 XDG 根单命令解析两次、坏自定义授权目录顶层错误绕过 gate 折叠、reason 凭据/行分隔符及 Python 校验缺失；P3：no-scope 策略测试位置/断言、GV6 未比对实际信封摘要、`Project.worktree_id` 改变无 Profile 输出。修复 `01a314f`/`58ac743` 已由 Slurm `3561980` 验证（105 单元 / 50 CLI / 3 exit-code / 37 Python，binary `0c88fb27…ad68`，manifest `e3f7829b…3cca`），待第二轮独立复审 |

| 4A-4 实现第二轮（Codex CLI，`58ac743`/`3f37590`/Slurm `3561980`） | `AMEND_REQUIRED`（0 P1；4 P2 + 3 P3） | P2：默认 XDG 根重解析、跨角色主绑定重复/GV1 同模型、reason `:` 凭据、最终绑定失败仍 `validation=PASS`；P3：Python oracle 严格类型/独立 M1、explain 错误矛盾信封、Schema §7.2 旧谓词。修复 `33896f2` 已由 Slurm `3562051` 验证（105 单元 / 51 CLI / 3 exit-code / 37 Python，binary `31302103…db0b`，manifest `69ee466d…2540`），待第三轮独立复审 |

| 4A-4 实现第三轮（Codex CLI，`33896f2`/`be0592f`/Slurm `3562051`） | `AMEND_REQUIRED`（0 P1；5 P2 + 3 P3） | P2：显式 Registry provider 排除、全局配置祖先 NOFOLLOW/Project.root 重解析、不同 key 同执行身份/回退别名重复、profiles list 不可用仍 PASS、reason 引号/URL userinfo 凭据；P3：Python 撤销严格 int、GV6 baseline 共享变异夹具、CLI 契约示例同步。修复 `78e671d` 已由 Slurm `3562092` 验证（105 单元 / 51 CLI / 3 exit-code / 38 Python，binary `3c69c026…12fd`，manifest `c24faea7…8c3d`），待第四轮独立复审 |

| 4A-4 实现第四轮（Codex CLI，`78e671d`/`cbf4d30`/Slurm `3562092`） | `AMEND_REQUIRED`（0 P1；2 P2 + 4 P3） | P2：显式 provider 限定排除/非 flash deepseek 守卫、URL 逗号密码与 Rust 引号负例；P3：Python 时间戳非 ASCII 数字、GV6 baseline 单记录增量/初始无信封、CLI §6 退出码文字、Git 原始路径发现。修复 `59218df` 已由 Slurm `3562134` 验证（106 单元 / 51 CLI / 3 exit-code / 38 Python，binary `9ac4e790…d15e`，manifest `e110afd4…33cf`），待第五轮独立复审 |

| 4A-4 实现第五轮（Codex CLI，`59218df`/`ed500df`/Slurm `3562134`） | `AMEND_REQUIRED`（0 P1；2 P2 + 2 P3） | P2：DeepSeek Flash 加主角色 scope 授权为主模型、URL 括号/撇号密码漏检；P3：Python/Rust 非法撤销重复 id 与 year 0000 不一致、CLI §6 退出码表仍矛盾。修复 `839f940` 已由 Slurm `3562180` 验证（107 单元 / 51 CLI / 3 exit-code / 38 Python，binary `751c4a9e…980a`，manifest `f859da29…a66f`），待第六轮独立复审 |

| 4A-4 实现第六轮（Codex CLI，`839f940`/`433b4c7`/Slurm `3562180`） | `AMEND_REQUIRED`（0 P1；3 P2 + 5 P3） | P2：裸排除 provider 前缀、授权目录 NUL、`github_pat_` 凭据；P3：URL query/fragment 误判、重复 id 诊断/GV6 完整码、TOML 1.1 短十六进制转义方言、回退能力缺 FALLBACK_UNAUTHORIZED、CLI 文档措辞。修复 `f713afd` 已由 Slurm `3562255` 验证（110 单元 / 51 CLI / 3 exit-code / 39 Python，binary `9e9941fa…3903`，manifest `ea6a7d08…311b`），待第七轮独立复审 |

| 4A-4 实现第七轮（Codex CLI，`f713afd`/`7554e39`/Slurm `3562255`） | `AMEND_REQUIRED`（0 P1；2 P2 + 4 P3） | P2：Unicode 标点边界隐藏凭据令牌、凭据形态记录 `id` 诊断回显；P3：TOML 1.1 多行/尾逗号 inline table 方言、Python 重复未知角色 companion、回退能力 `CAPABILITY_MISSING` 缺 `FALLBACK_UNAUTHORIZED` 且 CFG-FB-05 重复、CLI §6/§8.1 validation/authorization 与基线记录集前置条件。修复 `3dc4cc9` 已由 Slurm `3562837` 验证（114 单元 / 51 CLI / 3 exit-code / 42 Python，binary `ffb43705…1b2f`，manifest `1dcd7636…c96e`），待第八轮独立复审 |

| 4A-4 实现第八轮（Codex CLI，`3dc4cc9`/`355bc62`/Slurm `3562837`） | `AMEND_REQUIRED`（0 P1；1 P2 + 4 P3） | P2：前导句点遮蔽凭据前缀；P3：TOML 1.1 无秒时间方言、双畸形文件 INVALID 计数、回退禁用候选缺 `FALLBACK_UNAUTHORIZED`、Profile Schema §6 与记录规范 §11 文档不一致。修复 `619b99c` 已由 Slurm `3562843` 验证（115 单元 / 51 CLI / 3 exit-code / 44 Python，binary `9639f6e5…eae8`，manifest `ee473f8e…5ec1`），待第九轮独立复审 |

| 4A-4 实现第九轮（Codex CLI，`619b99c`/`e3f5b3d`/Slurm `3562843`） | `AMEND_REQUIRED`（0 P1；1 P2 + 6 P3） | P2：遗漏 `authorization=` 凭据赋值；P3：TOML 闰秒时间与 inline table 内数组换行诊断差异、Python 不同结构失败路径合并、单回退重复 `FALLBACK_UNAUTHORIZED`、悬空 XDG 根误判缺失、未解析显式 Profile 跳过全局记录集 blocker、Python 测试硬编码 `/tmp/opencode`。修复 `5d336d2` 已由 Slurm `3562851` 验证（118 单元 / 52 CLI / 3 exit-code / 45 Python，binary `1fcc8c0f…dfd5`，manifest `6a98c697…ff24`），待第十轮独立复审 |

| 4A-4 实现第十轮（Codex CLI，`5d336d2`/`2623e1a`/Slurm `3562851`） | `AMEND_REQUIRED`（0 P1；1 P2 + 6 P3） | P2：独立 `Basic` 方案凭据漏检；P3：`..` 悬空 XDG 别名误判缺失、TOML year 0000/大整数值范围顺序差异、Python 坏目录/非 UTF-8 文件名异常、非 UTF-8 工作树根 gate JSON 不完整、策略失败漏记录诊断及列表行、当前树验证行混写历史作业 `3558666`。修复 `8337e75` 已由 Slurm `3562858` 验证（119 单元 / 54 CLI / 3 exit-code / 46 Python，binary `a9a94948…6143`，manifest `543883e0…1ca0`），待第十一轮独立复审 |

| 4A-4 实现第十一轮（Codex CLI，`8337e75`/`43bc012`/Slurm `3562858`） | `AMEND_REQUIRED`（0 P1；1 P2 + 6 P3） | P2：session-cookie 头与独立 JWT 凭据漏检；P3：`basic` 前缀误拒普通文本/ID、策略失败诊断按文件名排序、无 Profile 解析漏畸形授权目录诊断、Python 目录符号链接/读取 PermissionError 与深层点分键 RecursionError、放行条件表引用历史作业。修复 `00bd7af` 已由 Slurm `3562991` 验证（120 单元 / 54 CLI / 3 exit-code / 50 Python，binary `a1da1283…92b7`，manifest `e19b0ec6…2c1a`），待第十二轮独立复审 |

| 4A-4 实现第十二轮（Qwen4 Max 于本对话，应用户指示替代额度耗尽的 GPT-6.2；`00bd7af`/`a7718d6`/Slurm `3562991`） | `ACCEPT`（0 P1；0 P2；0 阻断 P3；1 条非阻断观察） | 第十一轮 1 P2 + 6 P3 逐项核验已修复；核心不变量无回归；证据哈希/台账一致；Python 50 项只读重跑全过。非阻断观察：Python Basic 助手全 Unicode 小写 vs Rust ASCII 小写的理论索引对齐差异（对 ASCII 凭据不可达、不改判定）。4A-4 实现复审闭合；Runtime v2/生产记录/生产激活仍 BLOCKED/禁止 |
