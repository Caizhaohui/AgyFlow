# AgyFlow Profile Schema 规格

状态：`DESIGN_FROZEN_4A`（v1 草案冻结，未实现）。

本规格定义三类配置文档的机器可读 Schema：全局配置扩展、Profile 文档、项目 Profile 选择。约束集与 Agent 注册表为内置只读数据，不属于用户可写 Schema，但在此列出结构以便审计。

配套文档：[架构](AGYFLOW_ROLE_CONFIGURATION_ARCHITECTURE.md)、[CLI 覆盖契约](AGYFLOW_CLI_OVERRIDE_CONTRACT.md)、[Runtime 兼容性](AGYFLOW_RUNTIME_CONFIGURATION_COMPATIBILITY.md)、[验证矩阵](AGYFLOW_ROLE_ROUTING_VALIDATION_MATRIX.md)。

实现约束：所有文档使用 TOML，`deny_unknown_fields` 语义，UTF-8，无 BOM，禁止类型强转，禁止环境变量插值。

## 1. 文档类型总览

| 文档 | 路径 | schema | version | 可写 | 作用 |
|---|---|---|---|---|---|
| 全局配置 | `$XDG_CONFIG_HOME/agyflow/config.toml` | `1` 或 `2`（整数） | n/a | 用户 | CLI 路径、策略目录、Profile 默认与允许列表 |
| Profile | `$XDG_CONFIG_HOME/agyflow/profiles/<name>.toml` | `"agyflow.profile"` | `1` | 用户 | 角色绑定与执行参数 |
| 项目选择 | `<worktree>/.agyflow/profile.toml` | `"agyflow.project-profile"` | `1` | 项目 | 选择 Profile 并可选固定指纹 |
| 约束集（内置） | `constraints/v4.2-constraints.toml` | `"agyflow.constraints"` | `1` | 否 | M1–M10 的机器可读形式 |
| Agent 注册表（内置） | 编译期表 | `"agyflow.agents"` | `1` | 否 | Agent 标识、CLI、能力状态 |
| 模型注册表（权威） | 活动策略 `MODEL_REGISTRY.yaml` | `v4.model-registry` | `2` | 否 | 模型、Provider、排除、授权范围 |

## 2. 全局配置

### 2.1 schema 1（现状，保持不变）

```toml
schema = 1
# policy_dir = "/absolute/path"
# runtime_dir = "/absolute/path"
# expected_policy_fingerprint = "<64 lowercase hex>"

[cli]
# agy = "/absolute/path/to/agy"
# opencode = "/absolute/path/to/opencode"
# codex = "/absolute/path/to/codex"
```

### 2.2 schema 2（新增，全部可选）

```toml
schema = 2

[cli]
agy = "/absolute/path/to/agy"

[profiles]
# Profile 目录；省略时为 $XDG_CONFIG_HOME/agyflow/profiles
dir = "/absolute/path/to/profiles"
# 未在项目中声明选择时使用
default = "standard"
# DENY：项目不得选择 Profile；ALLOWLIST：只能选择 allowed 中的名称
project_selection = "ALLOWLIST"
allowed = ["standard", "scientific-hpc"]
# 项目选择必须在 .agyflow/profile.toml 中固定指纹（默认 true）
require_project_fingerprint = true
```

| 字段 | 类型 | 必需 | 默认 | 约束 |
|---|---|---|---|---|
| `schema` | 整数 | 是 | 1 | `1` 或 `2` |
| `profiles.dir` | 字符串 | 否 | XDG 路径 | 绝对路径；存在时为目录；拒绝符号链接 |
| `profiles.default` | 字符串 | 否 | 无 | 合法 Profile 名 |
| `profiles.project_selection` | 字符串 | 否 | `DENY` | `DENY` \| `ALLOWLIST` |
| `profiles.allowed` | 字符串数组 | 否 | `[]` | 合法 Profile 名；去重；`ALLOWLIST` 时非空 |
| `profiles.require_project_fingerprint` | 布尔 | 否 | `true` | 仅允许 `true`（v1） |

`project_selection = "ALLOWLIST"` 且 `allowed` 为空属于 `PROFILE_CONFIG_INVALID`。`schema = 2` 但出现未知段或未知键一律 `PROFILE_UNKNOWN_FIELD`。

## 3. Profile 文档

### 3.1 完整示例

```toml
schema = "agyflow.profile"
version = 1
name = "scientific-hpc"
description = "HPC 科学计算项目：复杂开发用 GLM-5.4，评审用 Codex Sol"

[defaults]
timeout_s = 1800
max_attempts = 4
max_repair_rounds = 3
concurrency = 1

[roles.R0_CONTROLLER]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_hydrogen_medium"
effort = "medium"
required_capabilities = ["model_call", "read_only"]

[roles.R2_ARCHITECT]
agent = "codex"
provider = "chatgpt-plus"
model = "codex_gpt_6_2_astra"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[roles.R3_PRIMARY_DEVELOPER]
agent = "opencode"
provider = "zhipuai-coding-plan"
model = "opencode_glm_5_4"
timeout_s = 3600
required_capabilities = ["model_call", "worktree_write"]

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "google"
model = "opencode_gemini_4_hydrogen"
required_capabilities = ["model_call", "worktree_write"]

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "deepseek"
model = "opencode_deepseek_flash"
required_capabilities = ["model_call", "worktree_write"]

[roles.R7_SCIENTIFIC_ANALYST]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_neon_high"
effort = "high"
required_capabilities = ["model_call", "read_only"]

[roles.R8_INDEPENDENT_REVIEWER]
agent = "codex"
provider = "chatgpt-plus"
model = "codex_gpt_6_2_sol"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_neon_high"
effort = "high"
required_capabilities = ["model_call", "read_only"]
```

### 3.2 头部字段

| 字段 | 类型 | 必需 | 约束 | 失败码 |
|---|---|---|---|---|
| `schema` | 字符串 | 是 | 必须等于 `"agyflow.profile"` | `PROFILE_SCHEMA_INVALID` |
| `version` | 整数 | 是 | 必须等于 `1` | `PROFILE_SCHEMA_INVALID` |
| `name` | 字符串 | 是 | `[a-z0-9][a-z0-9._-]{0,63}`；必须等于文件名 | `PROFILE_NAME_INVALID` |
| `description` | 字符串 | 否 | ≤ 256 字节；不得含控制字符 | `PROFILE_SCHEMA_INVALID` |

### 3.3 `defaults` 与执行参数

| 字段 | 类型 | 必需 | 默认 | 范围 | 失败码 |
|---|---|---|---|---|---|
| `timeout_s` | 整数 | 否 | 1800 | 60–3600；Controller ≤ 1800 | `TIMEOUT_OUT_OF_RANGE` |
| `max_attempts` | 整数 | 否 | 4 | 1–4 | `BUDGET_EXCEEDS_CEILING` |
| `max_repair_rounds` | 整数 | 否 | 3 | 0–3 | `BUDGET_EXCEEDS_CEILING` |
| `concurrency` | 整数 | 否 | 1 | 1–全局 `max_concurrent`；Controller 恒为 1 | `CONCURRENCY_EXCEEDS_CEILING` |

上限来源：`timeout_s` 上限与现有 Runtime 路由表最大值一致；`max_attempts`/`max_repair_rounds` 对应 Runtime `EXECUTION_POLICY.md` §3 的有界修复；`concurrency` 上限对应 `oma_runtime.py --max-concurrent` 默认值。Profile 只能收紧。

Profile **不得**声明：货币预算、配额豁免、凭据、API key、Provider 账户、Worker 并发池大小、Slurm 资源。出现即为 `PROFILE_UNKNOWN_FIELD`。

### 3.4 角色绑定字段

`roles` 是映射；键必须是 Role Registry 中的槽位名。未知槽位 `ROLE_UNKNOWN`，已知但未授权槽位 `ROLE_NOT_AUTHORIZED`。

| 字段 | 类型 | 必需 | 约束 | 失败码 |
|---|---|---|---|---|
| `agent` | 字符串 | 是 | Agent 注册表中的 id | `AGENT_UNREGISTERED` |
| `provider` | 字符串 | 是 | 必须等于 Registry 条目的 `provider` | `PROVIDER_MISMATCH` |
| `model` | 字符串 | 是 | Registry key，非原始 `model_id` | `MODEL_UNKNOWN` |
| `effort` | 字符串 | 角色相关 | 见 §3.5 | `EFFORT_UNSUPPORTED` |
| `timeout_s` | 整数 | 否 | 覆盖 `defaults`，范围同上 | `TIMEOUT_OUT_OF_RANGE` |
| `max_attempts` | 整数 | 否 | 覆盖 `defaults` | `BUDGET_EXCEEDS_CEILING` |
| `max_repair_rounds` | 整数 | 否 | 覆盖 `defaults` | `BUDGET_EXCEEDS_CEILING` |
| `concurrency` | 整数 | 否 | 覆盖 `defaults` | `CONCURRENCY_EXCEEDS_CEILING` |
| `required_capabilities` | 字符串数组 | 否 | 固定词汇表；去重；不得为空数组 | `CAPABILITY_MISSING` |
| `fallbacks` | 表数组 | 否 | 数量与成员受限，见 §3.6 | `FALLBACK_CHAIN_TOO_LONG` |
| `model_id` | — | 禁止 | 原始模型 ID 不得出现 | `PROFILE_UNKNOWN_FIELD` |

`required_capabilities` 词汇表：`model_call`、`read_only`、`worktree_write`、`effort_control`、`session_ref`、`tool_permissions`。

默认能力下限（未声明时）：Controller/Architect/Scientist/Reviewer = `["model_call", "read_only"]`；Developer = `["model_call", "worktree_write"]`。

### 3.5 effort 规则

| 角色槽位 | effort | 说明 |
|---|---|---|
| `R0_CONTROLLER` | 必须 `medium` | 与 V4.2 Controller 绑定一致；不得省略 |
| `R2_ARCHITECT` | 必须 `high` | M2；省略或其它值 → `EFFORT_CONSTRAINT_CONFLICT` |
| `R3_PRIMARY_DEVELOPER` | 省略或模型支持值 | OpenCode 模型 `supported_efforts` 为空时不得声明 |
| `R4_SECONDARY_DEVELOPER` | 省略或模型支持值 | 同上 |
| `R7_SCIENTIFIC_ANALYST` | 必须 `high` | 与 V4.2 §2 一致 |
| `R8_INDEPENDENT_REVIEWER` | 必须 `high` | routine 与 critical 均为 high |
| 回退候选 | 各自独立校验 | 不得借用主绑定的 effort |

通用规则：

- `effort` 必须在 Registry 条目的 `supported_efforts` 内，否则 `EFFORT_UNSUPPORTED`。
- 条目 `default_effort = "EFFORT_UNVERIFIED"` 时，省略 `effort` 为合法，显式声明为 `EFFORT_UNVERIFIED` 之外的值即 `EFFORT_UNSUPPORTED`。
- 角色要求 `effort_control` 能力时，Agent 必须为 `VERIFIED` 具备该能力。

### 3.6 回退链

| 角色槽位 | 最大回退数 | 成员限制 |
|---|---|---|
| `R0_CONTROLLER` | 0 | 任何回退 → `CONTROLLER_FALLBACK_FORBIDDEN` |
| `R2_ARCHITECT` | 0 | 策略未授权 Architect 回退 |
| `R3_PRIMARY_DEVELOPER` | 2 | 第 1 个必须为 `google` Provider；第 2 个必须为 `deepseek/deepseek-flash` |
| `R4_SECONDARY_DEVELOPER` | 2 | 同上 |
| `R7_SCIENTIFIC_ANALYST` | 0 | 任何升级 → `ESCALATION_FORBIDDEN` |
| `R8_INDEPENDENT_REVIEWER` | 1 | 必须非 `chatgpt-plus` 家族 → 否则 `REVIEWER_FALLBACK_MUST_BE_NON_GPT` |

回退候选同样必须满足：enabled、未排除、ID 安全、`authorization_scope` 覆盖对应回退槽位、`fallback_eligible = true`、能力下限满足。任一候选不满足 → `FALLBACK_UNAUTHORIZED`，而不是跳过该候选继续。

顺序即优先级；不允许空候选占位，不允许重复 key，不允许与主绑定相同。

### 3.7 Role Registry 槽位

| 槽位 | 状态 | 说明 |
|---|---|---|
| `R0_CONTROLLER` | AUTHORIZED | 唯一 Controller |
| `R2_ARCHITECT` | AUTHORIZED | effort high |
| `R3_PRIMARY_DEVELOPER` | AUTHORIZED | 两级回退 |
| `R4_SECONDARY_DEVELOPER` | AUTHORIZED | 两级回退 |
| `R7_SCIENTIFIC_ANALYST` | AUTHORIZED | 无升级 |
| `R8_INDEPENDENT_REVIEWER` | AUTHORIZED | 非 GPT 回退 |
| `R1_SENIOR_PLANNER` | KNOWN_NOT_AUTHORIZED | Runtime 表存在，V4.2 未授权 |
| `R5_UTILITY_WORKER` | KNOWN_NOT_AUTHORIZED | 同上 |
| `R6_ADVANCED_DEVELOPER` | KNOWN_NOT_AUTHORIZED | 同上；含条件回退 |
| `R9_FINAL_AUDITOR` | KNOWN_NOT_AUTHORIZED | 同上 |
| `R10_VALIDATOR` | NON_MODEL_ROLE | 确定性工具，不是模型角色 |

授权状态新增需要策略修订与独立复审；Profile 不能把 `KNOWN_NOT_AUTHORIZED` 变为可用。

### 3.8 Coding Agent 注册表（内置）

| id | CLI | 能力（状态） |
|---|---|---|
| `agy` | `agy` | `model_call` VERIFIED、`read_only` VERIFIED、`worktree_write` VERIFIED、`effort_control` VERIFIED、`session_ref` UNVERIFIED、`tool_permissions` UNVERIFIED |
| `opencode` | `opencode` | `model_call` VERIFIED、`read_only` VERIFIED、`worktree_write` VERIFIED、`effort_control` UNVERIFIED、`session_ref` UNVERIFIED、`tool_permissions` UNVERIFIED |
| `codex` | `codex` | `model_call` VERIFIED、`read_only` VERIFIED、`worktree_write` VERIFIED、`effort_control` VERIFIED（`low`…`ultra`）、`session_ref` UNVERIFIED、`tool_permissions` UNVERIFIED |

`agent` 必须与 Registry 条目的 `cli` 字段一致，否则 `AGENT_CLI_MISMATCH`。注册表不可由配置扩展；新增 Agent 必须代码评审。

## 4. 项目选择文档

```toml
schema = "agyflow.project-profile"
version = 1
profile = "scientific-hpc"
expected_profile_fingerprint = "<64 lowercase hex>"
```

| 字段 | 类型 | 必需 | 约束 | 失败码 |
|---|---|---|---|---|
| `schema` | 字符串 | 是 | `"agyflow.project-profile"` | `PROFILE_SCHEMA_INVALID` |
| `version` | 整数 | 是 | `1` | `PROFILE_SCHEMA_INVALID` |
| `profile` | 字符串 | 是 | 合法名称 | `PROFILE_UNKNOWN` |
| `expected_profile_fingerprint` | 字符串 | 条件 | 全局 `require_project_fingerprint = true` 时必需；64 位小写十六进制 | `PROFILE_FINGERPRINT_MISMATCH` |

项目文档**不得**包含 `roles`、`defaults`、`cli`、`policy_dir`。出现即 `PROFILE_UNKNOWN_FIELD`。项目不能改变角色绑定，只能选择已授权 Profile。

全局 `project_selection = "DENY"` 时出现本文件 → `PROJECT_PROFILE_NOT_ALLOWED`；`ALLOWLIST` 且名称不在 `allowed` → `PROFILE_NOT_ALLOWED_FOR_PROJECT`。

该文件位于 `.agyflow/` 目录，读取必须拒绝符号链接并校验其位于工作树内。它不修改 `.agyflow/project.toml` 的项目身份语义。

## 5. 约束集（内置，只读）

```toml
schema = "agyflow.constraints"
version = 1
policy_document_version = "4.2"

[controller]
role = "R0_CONTROLLER"
agent = "agy"
max_fallbacks = 0
effort = "medium"

[architect]
role = "R2_ARCHITECT"
effort = "high"
max_fallbacks = 0

[developer]
roles = ["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"]
max_fallbacks = 2
secondary_fallback_model = "deepseek/deepseek-flash"

[reviewer]
role = "R8_INDEPENDENT_REVIEWER"
effort = "high"
max_fallbacks = 1
fallback_provider_excludes = ["chatgpt-plus"]

[scientist]
role = "R7_SCIENTIFIC_ANALYST"
effort = "high"
max_fallbacks = 0

[limits]
timeout_s = [60, 3600]
controller_timeout_s = [60, 1800]
max_attempts = [1, 4]
max_repair_rounds = [0, 3]
concurrency = [1, 4]

[excluded_providers]
entries = ["cursor-pro", "cursor-acp", "opencode/*-free", "opencode-go", "omo", "pi"]
```

约束集编译期嵌入并计算 SHA-256。指纹进入 Effective Configuration，因此修改约束集必然改变绑定。约束集不可被任何用户文档覆盖或追加；出现同名文件不生效。

## 6. 校验流水线

顺序固定；**收集全部违规**后一次性返回，不因首个失败短路（除解析失败）。

1. 文件读取：大小、编码、非常规文件、符号链接、路径逃逸。
2. TOML 解析：语法、重复键、未知字段、类型。
3. 头部版本：`schema`、`version`、`name`。
4. 解析来源与优先级；检测同层冲突与不可覆盖项。
5. 加载权威策略：版本、指纹、Registry 可用性。
6. 角色槽位：存在性、授权状态、必需角色齐全。
7. 绑定：Agent、Provider、模型、enabled、排除、ID 安全、授权范围。
8. effort 与能力下限。
9. 回退链：长度、顺序、成员、独立性。
10. 执行参数：范围与上限（只能收紧）。
11. 授权：与 `ROUTING.yaml` 一致，或存在显式 Profile 授权记录。
12. 生成规范化 Effective Configuration 与指纹。

任一步失败 → `validation = FAIL`，命令退出码 2；第 11 步失败时结构可为 `NOT_AUTHORIZED`，仍退出 2。

## 7. 规范化与指纹

```text
profile_fingerprint   = sha256(raw file bytes)
effective_fingerprint = sha256("agyflow/effective-config/v1\0" ||
                               u64be(len(canonical_json)) || canonical_json)
```

`canonical_json`：

- 对象键按 UTF-8 字节序升序；
- 无缩进、无空格、无尾随换行；
- 只允许整数（禁止浮点）；
- 缺失字段省略，不写 `null`；
- 数组保持声明顺序；
- 字符串最小转义（`"`、`\`、控制字符）。

参与指纹的内容：`schema`、`version`、Profile 名与指纹、策略指纹、约束集指纹、全部角色绑定与回退、`defaults`、`authorization`。不参与：`provenance`、`description`、文件路径、时间戳。

同一输入在任何主机、任何语言实现下必须产生同一指纹；实现需提供跨语言测试向量。

## 8. 错误码

| 错误码 | 触发 |
|---|---|
| `PROFILE_SCHEMA_INVALID` | schema/version/类型错误、解析失败 |
| `PROFILE_UNKNOWN_FIELD` | 未知段或键、禁止字段 |
| `PROFILE_NAME_INVALID` | 名称不合规或与文件名不一致 |
| `PROFILE_UNKNOWN` | 选择的 Profile 不存在 |
| `PROFILE_NOT_ALLOWED_FOR_PROJECT` | 不在全局允许列表 |
| `PROJECT_PROFILE_NOT_ALLOWED` | 全局禁止项目选择 |
| `PROFILE_FINGERPRINT_MISMATCH` | 固定指纹与文件不一致 |
| `PROFILE_CONFIG_INVALID` | 全局配置自相矛盾 |
| `CONFIG_SOURCE_CONFLICT` | 同优先级重复声明 |
| `ROLE_UNKNOWN` / `ROLE_NOT_AUTHORIZED` | 槽位未知 / 已知未授权 |
| `ROLE_BINDING_MISSING` | 必需槽位未绑定 |
| `AGENT_UNREGISTERED` / `AGENT_CLI_MISMATCH` | Agent 未注册 / 与 Registry CLI 不符 |
| `PROVIDER_MISMATCH` / `PROVIDER_EXCLUDED` | Provider 不符 / 已排除 |
| `MODEL_UNKNOWN` / `MODEL_DISABLED` / `MODEL_EXCLUDED` / `MODEL_ID_UNSAFE` | 模型不可用 |
| `MODEL_DUPLICATE_BINDING` | 同一 Profile 内主绑定重复 |
| `MODEL_NOT_AUTHORIZED_FOR_ROLE` | 授权范围不含该槽位 |
| `EFFORT_UNSUPPORTED` / `EFFORT_CONSTRAINT_CONFLICT` | effort 不可用 / 违反强制约束 |
| `CAPABILITY_MISSING` / `CAPABILITY_UNVERIFIED` | 能力不足 / 未验证 |
| `FALLBACK_CHAIN_TOO_LONG` / `FALLBACK_UNAUTHORIZED` | 回退超限 / 成员不合法 |
| `CONTROLLER_FALLBACK_FORBIDDEN` / `CONTROLLER_EXCLUSIVITY_VIOLATION` | Controller 回退 / 非 agy |
| `ESCALATION_FORBIDDEN` | Scientist 升级 |
| `REVIEWER_NOT_INDEPENDENT` / `REVIEWER_FALLBACK_MUST_BE_NON_GPT` | 评审独立性 |
| `BUDGET_EXCEEDS_CEILING` / `CONCURRENCY_EXCEEDS_CEILING` / `TIMEOUT_OUT_OF_RANGE` | 参数越界 |
| `PROFILE_NOT_AUTHORIZED` / `PROFILE_UNBOUND` | 无授权记录 / Runtime 未绑定 |

错误响应只包含字段路径与稳定码，不回显未知键原文。

## 9. 版本与兼容

- Profile `version = 1` 为本规格。新增可选字段需要 `version` 升版；删除或收紧语义同样升版。
- 未知 `version` → `PROFILE_SCHEMA_INVALID`，不得按最新版猜测解析。
- 全局配置 `schema = 1` 永远按当前行为解析；`schema = 2` 才启用 `[profiles]`。
- 旧二进制读取 `schema = 2` 必须结构化拒绝，而不是忽略 `[profiles]` 后继续。
- 本文档冻结后，任何字段命名变更都需要一次独立复审并更新 [验证矩阵](AGYFLOW_ROLE_ROUTING_VALIDATION_MATRIX.md)。
