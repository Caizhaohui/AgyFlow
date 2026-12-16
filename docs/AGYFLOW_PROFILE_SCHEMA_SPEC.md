# AgyFlow Profile Schema 规格

状态：`IMPLEMENTED_4A_3_4_4A_4`（v1 授权记录、信封与七个追加诊断码已实现并由 Slurm `3562991`/`00bd7af` 验证；首轮至第十一轮复审发现（5+4+5+2+2+3+2+1+1+1+1 P2 与 3+3+3+4+2+5+4+4+6+6+6 P3）均已修复；第十二轮复审 ACCEPT（应用户指示由 Qwen4 Max 于本对话执行、替代额度耗尽的 GPT-6.2，0 P1/0 P2/0 阻断 P3，代码无改动），4A-4 实现复审闭合；Runtime 绑定与 Runtime v2 事务内复核仍未实现，生产授权记录未创建、授权入口未变更）。

本规格定义全局配置扩展、Profile 文档、项目 Profile 选择、授权记录与撤销列表的机器可读 Schema。约束集与 Agent 注册表为内置只读数据，不属于用户可写 Schema，但在此列出结构以便审计。

配套文档：[架构](AGYFLOW_ROLE_CONFIGURATION_ARCHITECTURE.md)、[CLI 覆盖契约](AGYFLOW_CLI_OVERRIDE_CONTRACT.md)、[Runtime 兼容性](AGYFLOW_RUNTIME_CONFIGURATION_COMPATIBILITY.md)、[验证矩阵](AGYFLOW_ROLE_ROUTING_VALIDATION_MATRIX.md)。

实现约束：所有文档使用 TOML 1.0 方言（不接受 TOML 1.1 的短十六进制字符串转义 `\xHH` 等扩展），`deny_unknown_fields` 语义，UTF-8，无 BOM，禁止类型强转，禁止环境变量插值。配置**位置**只由 `HOME` 与 `XDG_CONFIG_HOME` 两个环境变量决定；其余环境变量不参与解析。

**错误码唯一权威**：本文件 §8 是全部 AgyFlow 错误码与 Runtime reason code 的唯一词表。其他文档引用错误码时必须与 §8 一致；新增码需要一次独立复审。

## 1. 文档类型总览

| 文档 | 路径 | schema | version | 可写 | 作用 |
|---|---|---|---|---|---|
| 全局配置 | `$XDG_CONFIG_HOME/agyflow/config.toml` | `1` 或 `2`（整数） | n/a | 用户 | CLI 路径、策略目录、Profile 默认与允许列表 |
| Profile | `$XDG_CONFIG_HOME/agyflow/profiles/<name>.toml` | `"agyflow.profile"` | `1` | 用户 | 角色绑定与执行参数 |
| 项目选择 | `<worktree>/.agyflow/profile.toml` | `"agyflow.project-profile"` | `1` | 项目 | 选择 Profile 并固定指纹 |
| 约束集（内置） | `constraints/v4.2-constraints.toml` | `"agyflow.constraints"` | `1` | 否 | M1–M10 的机器可读形式 |
| Agent 注册表（内置） | 编译期表 | `"agyflow.agents"` | `1` | 否 | Agent 标识、CLI、能力状态 |
| 模型注册表（权威） | 活动策略 `MODEL_REGISTRY.yaml` | `v4.model-registry` | `2` | 否 | 模型、Provider、排除、授权范围 |
| 授权记录 | 默认 `$XDG_CONFIG_HOME/agyflow/authorizations/<file>.toml` 或 `[authorizations] dir` 下 `*.toml`（不含 `revoked.toml`） | `"agyflow.profile-authorization"` | `1` | 用户（AgyFlow 只读校验） | 为指定项目/Profile/策略/约束集显式授权主模型偏离 |
| 撤销列表 | 同授权目录 `revoked.toml` | `"agyflow.authorization-revocations"` | `1` | 用户（AgyFlow 只读校验） | 按 `id` 撤销现有记录 |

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
# 项目选择必须在 .agyflow/profile.toml 中固定指纹（v1 仅允许 true）
require_project_fingerprint = true

[authorizations]
# 授权记录目录；省略时为 $XDG_CONFIG_HOME/agyflow/authorizations
dir = "/absolute/path/to/authorizations"
```

| 字段 | 类型 | 必需 | 默认 | 约束 |
|---|---|---|---|---|
| `schema` | 整数 | 是 | 无 | `1` 或 `2`；缺失/类型错误/其它值有明确错误码（见下表） |
| `profiles.dir` | 字符串 | 否 | XDG 路径 | 绝对路径，按原始路径字节在任何文件系统 I/O 前拒绝 `.`/`..` 分量（含中间/尾部 `.` 与缺失分量后的 `..`）；默认 XDG 路径与自定义目录均按 §6.1 逐分量 `O_NOFOLLOW` 读取并拒绝符号链接；目录可以不存在（表示没有 Profile） |
| `profiles.default` | 字符串 | 否 | 无 | 合法 Profile 名 |
| `profiles.project_selection` | 字符串 | 否 | `DENY` | `DENY` \| `ALLOWLIST` |
| `profiles.allowed` | 字符串数组 | 否 | `[]` | 合法 Profile 名；重复项即 `CONFIG_SOURCE_CONFLICT`；`ALLOWLIST` 时非空 |
| `profiles.require_project_fingerprint` | 布尔 | 否 | `true` | 仅允许 `true`（v1） |
| `authorizations.dir` | 字符串 | 否 | `$XDG_CONFIG_HOME/agyflow/authorizations` | schema 2 新增可选段；必须绝对路径，按原始路径字节在任何文件系统 I/O 前拒绝 `.`/`..` 分量；默认与自定义目录均按 §6.1 逐分量 `O_NOFOLLOW` 读取；目录不存在视为空记录集（已存在符号链接/错误类型分量失败关闭） |

全局配置错误映射（实际实现，退出码均为 2，顶层结构化 `error_code`，不回显原始键/值）：

| 条件 | 错误码 |
|---|---|
| `schema` 缺失、非整数类型（字符串/布尔/浮点/表等）、文件非 UTF-8 等结构/文档错误 | `PROFILE_SCHEMA_INVALID` |
| `schema` 是整数但不是 `1`/`2`（含 `schema = 3`、负数如 `schema = -1`） | `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED` |
| schema 1 出现 `[profiles]` 或 `[authorizations]`；顶层、`[profiles]`、`[authorizations]` 或 `[cli]` 出现未知键/段 | `PROFILE_UNKNOWN_FIELD` |
| TOML 重复键；`profiles.allowed` 重复项 | `CONFIG_SOURCE_CONFLICT` |
| 相对 `profiles.dir`、未知 `project_selection` 值、类型错误、路径/指纹格式非法 | `PROFILE_SCHEMA_INVALID` |
| 相对 `authorizations.dir` 或原始路径字节含 `.`/`..` 分量（在打开该目录前拒绝，不视为无记录） | `AUTHORIZATION_RECORD_INVALID`（作为 `config validate`/`show`/`explain` 的 `violations[]` 记录集诊断；`gate`/`start`/`resume` 折叠为 `PROFILE_NOT_AUTHORIZED`，不成为顶层配置错误） |
| `ALLOWLIST` 但 `allowed` 为空；`require_project_fingerprint = false` | `PROFILE_CONFIG_INVALID` |
| `profiles.default` 或 `profiles.allowed` 名称不合法 | `PROFILE_NAME_INVALID` |
| 配置路径含符号链接/中间分量被链接、非常规文件、不可读或超限等路径读取失败 | `PROFILE_CONFIG_INVALID`（全局根 `$XDG_CONFIG_HOME` 自身可以是符号链接，按其 canonicalize 结果作为受信根） |

`project_selection = "ALLOWLIST"` 且 `allowed` 为空属于 `PROFILE_CONFIG_INVALID`。受支持 schema 内出现未知段/未知键一律 `PROFILE_UNKNOWN_FIELD`（包括 schema 1 的 `[profiles]` 与 schema 1/2 的未知 `[cli]` 键）。同一 TOML 文档内重复键不是静默覆盖，而是 `CONFIG_SOURCE_CONFLICT`。

`schema = 1` 行为保持不变；当前二进制同时接受 `schema = 1` 与 `schema = 2`。旧二进制（`5984036`）读取 `schema = 2` 时以退出码 2 返回通用 JSON 错误 `{"error":"global configuration has an invalid schema or path","state":"FAIL"}`（无 `error_code`），仍 fail closed、不忽略 `[profiles]` 后继续；当前二进制对不支持的整数 schema 返回 `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED`。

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
timeout_s = 1800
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

[roles.R4_SECONDARY_DEVELOPER]
agent = "opencode"
provider = "zhipuai-coding-plan"
model = "opencode_glm_5_3_flash"
required_capabilities = ["model_call", "worktree_write"]

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "google"
model = "opencode_gemini_4_hydrogen"
required_capabilities = ["model_call", "worktree_write"]

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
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
| `description` | 字符串 | 否 | ≤ 256 字节；不得含控制字符；不参与指纹 | `PROFILE_SCHEMA_INVALID` |

### 3.3 `defaults` 与执行参数

| 字段 | 类型 | 必需 | 默认 | 范围（v1） | 失败码 |
|---|---|---|---|---|---|
| `timeout_s` | 整数 | 否 | 1800 | 60–1800；Controller ≤ 1800 | `TIMEOUT_OUT_OF_RANGE` |
| `max_attempts` | 整数 | 否 | 4 | 1–4 | `BUDGET_EXCEEDS_CEILING` |
| `max_repair_rounds` | 整数 | 否 | 3 | 0–3 | `BUDGET_EXCEEDS_CEILING` |
| `concurrency` | 整数 | 否 | 1 | v1 仅 1；Controller 恒为 1 | `CONCURRENCY_EXCEEDS_CEILING` |

上限来源与效力：

- 这些值是 **声明上限**（declared ceiling），不是 Runtime 的授权值。Runtime 保留更低上限与否决权；Active Runtime 的 `--max-concurrent` 默认值未被审计取证，因此 v1 把 `concurrency` 收紧为 1。放宽需要先补证据并复审。
- `max_attempts` / `max_repair_rounds` 的有界修复语义来自 Runtime 执行策略，但本仓库未持有 `EXECUTION_POLICY.md` 副本；v1 采用更紧的 `[1,4]` / `[0,3]`，标注为 `DECLARED` 而非引自该文件。
- 参数不参与 §7 的授权谓词（见 §7.2）。改变参数不授予任何路由权限，只改变 Effective Configuration 指纹。

Profile **不得**声明：货币预算、配额豁免、凭据、API key、Provider 账户、Worker 并发池大小、Slurm 资源。出现即为 `PROFILE_UNKNOWN_FIELD`。

### 3.4 角色绑定字段

`roles` 是映射；键必须是 Role Registry 中的槽位名。未知槽位 `ROLE_UNKNOWN`，已知但未授权槽位 `ROLE_NOT_AUTHORIZED`。

| 字段 | 类型 | 必需 | 约束 | 失败码 |
|---|---|---|---|---|
| `agent` | 字符串 | 是 | Agent 注册表中的 id | `AGENT_UNREGISTERED` |
| `provider` | 字符串 | 是 | 必须等于 Registry 条目的 `provider`（冗余断言，不是新权威） | `PROVIDER_MISMATCH` |
| `model` | 字符串 | 是 | Registry key，非原始 `model_id` | `MODEL_UNKNOWN` |
| `effort` | 字符串 | 角色相关 | 见 §3.5 | `EFFORT_UNSUPPORTED` |
| `timeout_s` | 整数 | 否 | 覆盖 `defaults`，范围同上 | `TIMEOUT_OUT_OF_RANGE` |
| `max_attempts` | 整数 | 否 | 覆盖 `defaults` | `BUDGET_EXCEEDS_CEILING` |
| `max_repair_rounds` | 整数 | 否 | 覆盖 `defaults` | `BUDGET_EXCEEDS_CEILING` |
| `concurrency` | 整数 | 否 | 覆盖 `defaults` | `CONCURRENCY_EXCEEDS_CEILING` |
| `required_capabilities` | 字符串数组 | 否 | 固定词汇表；去重；不得为空数组 | `CAPABILITY_MISSING` |
| `fallbacks` | 表数组 | 条件 | 数量与成员必须复现 `ROUTING.yaml`，见 §3.6 | `FALLBACK_CHAIN_TOO_LONG` |
| `model_id` | — | 禁止 | 原始模型 ID 不得出现 | `PROFILE_UNKNOWN_FIELD` |

`required_capabilities` 词汇表：`model_call`、`read_only`、`worktree_write`、`effort_control`、`session_ref`、`tool_permissions`。

默认能力下限（未声明时）：Controller/Architect/Scientist/Reviewer = `["model_call", "read_only"]`；Developer = `["model_call", "worktree_write"]`。

### 3.5 effort 规则

模型属性与 Agent 能力必须分开判定：

- **模型属性** `default_effort` / `supported_efforts` 来自 `MODEL_REGISTRY.yaml`。
- **Agent 能力** `effort_control` 来自内置 Agent 注册表，三态为 `VERIFIED` / `DECLARED` / `UNVERIFIED`。

| 规则 | 内容 | 失败码 |
|---|---|---|
| E1 | 声明的 `effort` 必须在 `supported_efforts` 内 | `EFFORT_UNSUPPORTED` |
| E2 | 声明值不等于模型 `default_effort` 时，Agent 的 `effort_control` 必须为 `VERIFIED`，且该值必须可由 Agent CLI 显式传递 | `EFFORT_UNSUPPORTED` |
| E3 | 角色强制 effort 必须显式声明：`R0_CONTROLLER` = `medium`；`R2_ARCHITECT` = `high`；`R7_SCIENTIFIC_ANALYST` = `high`；`R8_INDEPENDENT_REVIEWER` = `high`（routine 与 critical 均为 `high`） | `EFFORT_CONSTRAINT_CONFLICT` |
| E4 | 回退候选独立校验，不得继承主绑定的 effort | `EFFORT_UNSUPPORTED` |
| E5 | 角色要求 `effort_control` 能力时，Agent 必须为 `VERIFIED` | `CAPABILITY_UNVERIFIED` |

当前 Agent 能力事实：

| Agent | `effort_control` | 依据 |
|---|---|---|
| `agy` | `DECLARED` | V4.2 路由使用 effort 参数，但无独立探针记录显式传递；因此只能靠 E1+E2 的「等于 `default_effort`」路径 |
| `opencode` | `UNVERIFIED` | 无 effort 控制证据；不得声明显式 effort |
| `codex` | `VERIFIED` | 现有路由显式传 `--effort` / `low`…`ultra` |

因此 `R0` / `R7` / 评审回退可以使用 `agy`，但 `effort` 必须等于模型 `default_effort`；不满足 E2 的声明一律拒绝，不因 Agent 是 `agy` 而放行。

### 3.6 回退链

回退数量**必须与 `ROUTING.yaml` 完全一致**：不允许更少，也不允许更多。文档中「最多 N」是硬上限，不是可选择的数量。

| 角色槽位 | 必需数量 | 成员限制 |
|---|---|---|
| `R0_CONTROLLER` | 0 | 任何回退 → `CONTROLLER_FALLBACK_FORBIDDEN` |
| `R2_ARCHITECT` | 0 | 策略未授权 Architect 回退；出现即 `FALLBACK_UNAUTHORIZED` |
| `R3_PRIMARY_DEVELOPER` | 2 | 第 1 个为 `opencode_gemini_4_hydrogen`（`google` / opencode）；第 2 个为 `opencode_deepseek_flash`（`deepseek`） |
| `R4_SECONDARY_DEVELOPER` | 2 | 同上 |
| `R7_SCIENTIFIC_ANALYST` | 0 | 任何升级 → `ESCALATION_FORBIDDEN` |
| `R8_INDEPENDENT_REVIEWER` | 1 | 必须为 `agy_gemini_neon_high`；Agent 不得为 `codex`（非 GPT 家族） → 否则 `REVIEWER_FALLBACK_MUST_BE_NON_GPT` |

#### 3.6.1 `authorization_scope` 与回退伪槽位

`MODEL_REGISTRY.yaml` 的 `authorization_scope` 使用以下伪槽位。Profile 回退绑定必须按其位置映射到对应伪槽位：

| 绑定位置 | 伪槽位 |
|---|---|
| `roles.<ROLE>`（主绑定） | `<ROLE>` |
| `roles.R3_PRIMARY_DEVELOPER.fallbacks[0]` | `R3_QUOTA_FALLBACK` |
| `roles.R3_PRIMARY_DEVELOPER.fallbacks[1]` | `R3_SECONDARY_QUOTA_FALLBACK` |
| `roles.R4_SECONDARY_DEVELOPER.fallbacks[0]` | `R4_QUOTA_FALLBACK` |
| `roles.R4_SECONDARY_DEVELOPER.fallbacks[1]` | `R4_SECONDARY_QUOTA_FALLBACK` |
| `roles.R8_INDEPENDENT_REVIEWER.fallbacks[0]` | `R8_INDEPENDENT_REVIEWER_FALLBACK` |

映射表是封闭集合；新增伪槽位需要策略修订与独立复审。

回退候选同样必须满足：enabled、未排除、ID 安全、`authorization_scope` 覆盖上表伪槽位、`fallback_eligible = true`、能力下限满足。任一候选不满足 → `FALLBACK_UNAUTHORIZED`，而不是跳过该候选继续；能力下限失败同时保留具体 `CAPABILITY_UNVERIFIED`/`CAPABILITY_MISSING` 诊断码。

顺序即优先级；不允许空候选占位、重复 key、与主绑定相同。冲突分别返回 `FALLBACK_DUPLICATE`（重复/占位）与 `FALLBACK_UNAUTHORIZED`（成员不合法）。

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

Registry 可额外声明 `enabled` 模型，但策略校验只在它们通过 ID 安全、Provider 排除与内置 Agent 校验，且 `authorization_scope` 非空并只含上述六个授权槽位与五个回退伪槽位时接受；附加模型不进入 `ROUTING.yaml` 基线，只能由有效授权记录逐槽位替换主模型等值，且仍须通过最终有效绑定上的 M1–M10（§7.2 / 授权记录规范 §6）。无 scope 的额外 `enabled` 模型仍使 `policy.validation = FAIL`。

### 3.8 Coding Agent 注册表（内置）

| id | CLI | 能力（状态） |
|---|---|---|
| `agy` | `agy` | `model_call` VERIFIED、`read_only` VERIFIED、`worktree_write` VERIFIED（历史路由）、`effort_control` DECLARED、`session_ref` UNVERIFIED、`tool_permissions` UNVERIFIED |
| `opencode` | `opencode` | `model_call` VERIFIED、`read_only` VERIFIED、`worktree_write` VERIFIED、`effort_control` UNVERIFIED、`session_ref` UNVERIFIED、`tool_permissions` UNVERIFIED |
| `codex` | `codex` | `model_call` VERIFIED、`read_only` VERIFIED、`worktree_write` VERIFIED（历史路由）、`effort_control` VERIFIED（`low`…`ultra`）、`session_ref` UNVERIFIED、`tool_permissions` UNVERIFIED |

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
| `expected_profile_fingerprint` | 字符串 | 是（v1） | 64 位小写十六进制；与 §7 的 `profile_fingerprint` 相等 | `PROFILE_FINGERPRINT_MISMATCH` |

`expected_profile_fingerprint` 缺失或格式非法属于 `PROFILE_SCHEMA_INVALID`；只有格式合法但与实际指纹不等才是 `PROFILE_FINGERPRINT_MISMATCH`。

项目文档**不得**包含 `roles`、`defaults`、`cli`、`policy_dir`。出现即 `PROFILE_UNKNOWN_FIELD`。项目不能改变角色绑定，只能选择已授权 Profile。

前置条件：项目必须已初始化（`.agyflow/project.toml` 存在且通过现有校验）。未初始化时出现本文件 → `PROJECT_NOT_INITIALIZED`，不静默忽略。这与 `gate` 的现有 `PROJECT_NOT_INITIALIZED` 语义一致。

全局 `project_selection = "DENY"` 时出现本文件 → `PROJECT_PROFILE_NOT_ALLOWED`；`ALLOWLIST` 且名称不在 `allowed` → `PROFILE_NOT_ALLOWED_FOR_PROJECT`。

该文件位于 `.agyflow/` 目录，读取必须按 §6 的 dirfd 规则拒绝符号链接并校验其位于工作树内。它不修改 `.agyflow/project.toml` 的项目身份语义。

## 5. 约束集（内置，只读）

```toml
schema = "agyflow.constraints"
version = 1
policy_document_version = "4.2"

[controller]
role = "R0_CONTROLLER"
agent = "agy"
fallbacks = 0
effort = "medium"

[architect]
role = "R2_ARCHITECT"
effort = "high"
fallbacks = 0

[developer]
roles = ["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"]
fallbacks = 2
fallback_models = [
  "opencode_gemini_4_hydrogen",
  "opencode_deepseek_flash",
]

[reviewer]
role = "R8_INDEPENDENT_REVIEWER"
agent = "codex"
fallback_agent = "agy"
effort = "high"
fallbacks = 1
fallback_model = "agy_gemini_neon_high"

[scientist]
role = "R7_SCIENTIFIC_ANALYST"
effort = "high"
fallbacks = 0

[limits]
timeout_s = [60, 1800]
max_attempts = [1, 4]
max_repair_rounds = [0, 3]
concurrency = [1, 1]

[excluded_providers]
source = "MODEL_REGISTRY.excluded_providers"
require_non_empty = true
forbid_additional = true
```

约束集说明：

- **排除清单不在约束集复制。** 唯一权威是 `MODEL_REGISTRY.yaml` 的 `excluded_providers`；约束集只声明「必须消费该清单、必须非空、不得再有第二份清单」。约束集声明的 `source` 必须逐字等于 `MODEL_REGISTRY.excluded_providers`；权威 Registry 缺少清单、清单为空，或任一条目无法构成匹配器可寻址的形状（内置 Agent 名、安全模型标识符、`<provider>/*<suffix>`）时校验失败（M6）。形如合法标识符但拼写错误、或当前未被任何模型使用的 Provider 名无法在解析期判定，因此**校验器**只保证清单存在且可寻址；`cursor`、`*-free`、opencode-go、omo、pi 与非 flash DeepSeek 的**内容覆盖**由清单数据本身与审查保证，M6 的要求不因此缩减。CLI 测试在隔离 fixture 中把原排除项替换为 `fixture/*`，断言 `registry = PASS` 而 `validation = FAIL`，证明清单被真实消费而非解析失败。
- 约束集在编译期嵌入（`include_str!("../constraints/v4.2-constraints.toml")`），字节即上方代码块（含末尾换行）。其摘要为 `sha256("agyflow/constraints/v1\0" || u64be(len(DOC)) || DOC)`，冻结值 `948fcf23937a1dfd0bc006e9c7d087076be06b38f4d8ffa572c6ce3976d5ea13`；域前缀 `agyflow/constraints/v1` 与 `agyflow/profile/v1`、`agyflow/effective-config/v1` 及既有 `agy-collab/policy/v1` 互不相同，长度帧消除拼接歧义。修改约束集必须同变更更新摘要并经独立复审，否则 `ConstraintError::DigestMismatch` 使 `policy.validation = FAIL`。
- `policy` 的 `fingerprint` 仍只覆盖 `POLICY_V4.md`、`ROUTING.yaml`、`MODEL_REGISTRY.yaml`、`RUNTIME_BINDING.yaml` 四份文档，不包含约束集摘要。Effective Configuration 已在其 `constraints` 字段与规范化输入 `E` 中绑定约束集版本与指纹（M10），用户文档不能修改或覆盖该值。
- 约束集不可被任何用户文档覆盖或追加；出现同名用户文件不生效。

## 6. 校验流水线

顺序固定；**收集全部违规**后一次性返回，不因首个失败短路（除解析失败）。每一步使用的字节必须来自同一次读取（见 §7.3）。

1. 文件读取：大小（Profile ≤ 64 KiB；全局配置 ≤ 1 MiB）、编码、非常规文件、符号链接、路径逃逸。
2. TOML 解析：语法、重复键、未知字段、类型。
3. 头部版本：`schema`、`version`、`name`。
4. 解析来源与优先级；检测同层冲突与不可覆盖项。
5. 加载权威策略：版本、指纹、Registry 可用性。
6. 角色槽位：存在性、授权状态、必需角色齐全。
7. 绑定：Agent、Provider、模型、enabled、排除、ID 安全、授权范围。
8. effort 与能力下限。
9. 回退链：数量、顺序、成员、独立性、伪槽位映射。
10. 执行参数：范围与声明上限（只能收紧）。
11. 授权：按 §7.2 谓词判定。
12. 生成规范化 Effective Configuration 与指纹。

第 1–10 步任一失败 → `validation = FAIL`，`config validate/show/explain` 退出码 2；第 11 步授权谓词/记录集失败（第 1–10 步通过时）→ `validation = PASS`、`authorization = NOT_AUTHORIZED`，`config validate/show/explain` 退出码 2，但 `profiles list` 逐条输出该行并退出 0。`config validate/show/explain` 与 `profiles list` 行的 `validation` 字段反映同一 Schema §6 步骤 1–10 结果（`validation(E)` 含最终有效绑定的 E1–E5/M1–M10；记录集/授权判定为独立 `authorization` 结果）。

### 6.1 路径读取原语（冻结）

禁止沿用「整路径 `open + O_NOFOLLOW`」作为项目文件的唯一保护：`O_NOFOLLOW` 只作用于最后一个分量，`.agyflow` 本身被替换为符号链接时仍会逃逸工作树。

必须使用仓库已有的 dirfd 模式（参照 `src/project_metadata.rs` 的 `DIR_FLAGS`、`openat`）：

```text
root  = open(canonical(worktree), RDONLY|DIRECTORY|NOFOLLOW|CLOEXEC)
dir   = openat(root, ".agyflow", RDONLY|DIRECTORY|NOFOLLOW|CLOEXEC)   ; ELOOP/ENOTDIR → PROFILE_PATH_INVALID
file  = openat(dir, "profile.toml", RDONLY|NOFOLLOW|NONBLOCK|CLOEXEC)
bytes = read_file(file, limit = 64 KiB)
```

- Profile 目录与 Profile 文件采用同样的逐分量规则：目录用 `DIRECTORY|NOFOLLOW` 打开，文件用 `NOFOLLOW` 打开。
- 任何 `ELOOP`、`ENOTDIR`、非常规文件、超过上限 → `PROFILE_PATH_INVALID`（Profile/项目文件）或 `PROFILE_CONFIG_INVALID`（全局配置）。
- 工作树根本身可以是符号链接入口（例如用户给出的路径），因此先 `canonicalize`，再以 `NOFOLLOW` 打开其中的元数据目录。
- 全局配置已实现同一规则：先 `canonicalize($XDG_CONFIG_HOME)` 作为根（根**确实不存在**时按默认无配置处理；根自身是符号链接时按其 canonicalize 结果**接受**；根路径为悬空符号链接/目标不存在的别名不是“缺失”，按原始路径保留给 NOFOLLOW 分量遍历并失败关闭，授权目录折叠为 `gate` 的 `PROFILE_NOT_AUTHORIZED`，Profile 路径报 `PROFILE_PATH_INVALID`），再以 `DIRECTORY|NOFOLLOW` 打开 `agyflow/`（不存在时按顺序回退到只读旧目录 `agy-collab/`），以 `NOFOLLOW|NONBLOCK|CLOEXEC` 打开 `config.toml`。其下分量（`agyflow/`、`agy-collab/`、`config.toml`）为符号链接、错误类型或不可读时返回 `PROFILE_CONFIG_INVALID`，不当作「无配置」。
- Profile 目录：默认 `$XDG_CONFIG_HOME/agyflow/profiles` 与全局配置相同，先 canonicalize 受信 XDG 根，再以 `O_DIRECTORY|O_NOFOLLOW` 依次打开 `agyflow/`、`profiles/`，文件用 `O_NOFOLLOW|NONBLOCK|CLOEXEC` 打开；显式 `profiles.dir` 必须是绝对路径，先按原始路径字节在任何 I/O 前拒绝任何位置的 `.`/`..` 分量（`Path::components` 会静默丢弃中间/尾部 `.`，因此不得用它代替原始字节检查；缺失分量之后出现的 `..` 也必须在打开前判为路径错误），再从 `/` 逐分量 `O_DIRECTORY|O_NOFOLLOW` 走过并拒绝任何符号链接分量。目录不存在返回 `PROFILE_UNKNOWN`（Profile）或空列表（`profiles list`）；其它路径错误返回 `PROFILE_PATH_INVALID`。
- 授权目录：默认 `$XDG_CONFIG_HOME/agyflow/authorizations` 先 canonicalize `$XDG_CONFIG_HOME`（根自身可为符号链接），再以 `O_DIRECTORY|O_NOFOLLOW` 打开 `agyflow/`、`authorizations/`；显式 `[authorizations] dir` 必须绝对且按原始字节拒绝 `.`/`..`，从 `/` 逐分量 `O_DIRECTORY|O_NOFOLLOW` 走过。目录内所有 `*.toml`（唯一例外固定名 `revoked.toml` 不当记录解析）用 dirfd 相对 `O_NOFOLLOW|NONBLOCK|CLOEXEC` 打开，常规文件、≤ 16 KiB、UTF-8、无 BOM；任一文件不可读、符号链接/FIFO/错误类型、超限、非 UTF-8、带 BOM 或结构非法均全局 `AUTHORIZATION_RECORD_INVALID`（不是空记录集）。目录不存在视为无记录（不产生违规）；已存在分量是符号链接或错误类型失败关闭 `AUTHORIZATION_RECORD_INVALID`；记录或配置目录落在当前项目工作树内同为 `AUTHORIZATION_RECORD_INVALID`。目录枚举 all-or-nothing，失败不解释为「没有记录」。
- 目录读取与列表共用上述打开原语；`profiles list` 枚举失败不解释为「没有 Profile」，而是 `PROFILE_PATH_INVALID`、退出码 2。

### 6.2 未知字段的路径归一化

错误响应只给出父路径 + 固定占位 `[REDACTED_FIELD]`，不回显未知键文本。顶层键没有父路径，占位单独出现；整个文档级的解析/编码错误使用固定路径 `document`。例如：

```text
roles.R3_PRIMARY_DEVELOPER.[REDACTED_FIELD]  PROFILE_UNKNOWN_FIELD
```

未知**角色名**不回显，响应为 `roles.[REDACTED_ROLE]`；未知顶层段同理。这样「把敏感串粘进键名」不会通过错误信息泄露。

文档级固定路径：`document`（解析、编码、BOM、规范化失败）与 `constraints`（内嵌约束集自相矛盾，属二进制缺陷，不是用户字段）。两者都不来自用户输入。

## 7. 规范化与指纹

### 7.1 定义

```text
P = canonical_json(profile_without_description)     ; 语义内容
E = canonical_json(effective − {fingerprint, fingerprint_input, provenance})   ; 含 origin

profile_fingerprint   = sha256("agyflow/profile/v1\0"          || u64be(len(P)) || P)
effective_fingerprint = sha256("agyflow/effective-config/v1\0" || u64be(len(E)) || E)
```

`u64be` 为 8 字节大端无符号整数。域前缀 + 长度分帧三者缺一不可；本规格与[架构](AGYFLOW_ROLE_CONFIGURATION_ARCHITECTURE.md)使用同一公式，任何实现不得省略长度前缀。

`canonical_json`：

- 对象键按 UTF-8 字节序升序；
- 无缩进、无空格、无尾随换行；
- 只允许整数（禁止浮点）；
- 结构体字段缺失时省略该键，不写 `null`；唯一可空字段是 `roles[].effort` 与 `fallbacks[].effort`，未声明时写 `null`（`E` 物化缺省值，但可空字段仍保持 `null`，不得改成省略）；
- 数组保持声明顺序；
- 字符串最小转义（`"`、`\`、控制字符）。

`profile_without_description` 的投影固定为**解析后的 TOML 文档本身**：仅在顶层移除 `description`，其余表、键与数组按声明保留（TOML 表映射为 JSON 对象、数组映射为 JSON 数组、整数映射为 JSON 整数）。`roles` 的主绑定与回退全部按文档参与，缺省值**不**物化进 `P`：`P` 是「文件声明了什么」的内容指纹，缺省补齐与合并结果属于 `E`。因此键序与空白被规范化消除，但「省略 `timeout_s`」与「显式写出 `timeout_s = 1800`」得到不同 `P`——这是有意的：项目固定的 `expected_profile_fingerprint` 只对同一份声明成立，语义等价由 `E` 表达。第三方可仅凭文件字节复现 `P`，无需知道实现的类型结构。

### 7.2 授权谓词（冻结）

```text
binding_ok(slot) ⇔
    (a) roles[slot].fallbacks 的 key 序列与 ROUTING 的回退序列逐项相等（数量、顺序、key 全部相等）
    (b) slot ∈ MANDATED 时 roles[slot].effort == MANDATED[slot]；R3/R4 无强制值
        MANDATED = {R0: medium, R2: high, R7: high, R8: high}
        （R2 取自 ROUTING `effort`；R8 取自 ROUTING `routine_effort`/`critical_effort`；
          R0/R7 由 v4.2-contract 与 E3 强制，ROUTING 不声明这两槽位 effort）
    (c) roles[slot].agent == MODEL_REGISTRY[roles[slot].model].cli

slot_authorized(slot) ⇔
    binding_ok(slot)
  ∧ ( roles[slot].model == ROUTING.roles[slot].primary
      ∨ ∃! r ∈ R: cover(r, slot, E, t) )

AUTHORIZED(E) ⇔
    validation(E) == PASS
  ∧ record_gate(R, E, t)
  ∧ ∀ slot ∈ {R0_CONTROLLER, R2_ARCHITECT, R3_PRIMARY_DEVELOPER,
               R4_SECONDARY_DEVELOPER, R7_SCIENTIFIC_ANALYST,
               R8_INDEPENDENT_REVIEWER}: slot_authorized(slot)
```

- 谓词是**唯一**授权判定；不存在「只比较模型就放行」的实现空间。最终有效绑定上的完整授权谓词（`validation(E)` 全局门 = 文档/schema/Registry/约束集/E1–E5/M1–M10 全部在最终 `E.roles` 上通过；`record_gate` = 记录集结构合法、全目录 `id` 唯一、无重叠/多贡献歧义；`slot_authorized` = `binding_ok` 且主模型等值或恰被唯一生效记录覆盖）以 [授权记录规范 §6](AGYFLOW_AUTHORIZATION_RECORD_SPEC.md#6-判定谓词全局前置条件--逐槽位4a-4-冻结候选) 为准；记录只能替换逐槽位主模型 `ROUTING.primary` 等值，不得放宽 `binding_ok`、M1–M10 或 Registry 授权，且记录集是全局前置条件（即使所有槽位等于基线也检查重复/歧义）。
- `timeout_s`、`max_attempts`、`max_repair_rounds`、`concurrency` **不是**授权值：它们受 §3.3 上限钳制，参与 `effective_fingerprint`，但不参与 `AUTHORIZED` 判定。因此改小或改大这些参数既不能获得新路由，也不会把未授权路由「洗白」。
- 谓词成立 → `AUTHORIZED`。谓词不成立 → `NOT_AUTHORIZED`；偏离槽位仅在存在有效且唯一的授权记录覆盖时可按记录授权，否则退回主模型必须等于 `ROUTING.primary` 的基线路径。方案 B 独立 `authorizations/*.toml`、撤销列表、生命周期与诊断优先级见 [授权记录规范](AGYFLOW_AUTHORIZATION_RECORD_SPEC.md)；七个追加码在 §8.1，记录信封 `authorization_record` 在 §7.3。
- 无记录覆盖的主模型必须等于 `ROUTING.primary`，其余授权相关字段（`effort`、`fallbacks` key 序列、`agent`）始终与 §3.5/§3.6 的强制值和 Registry 等式一致；唯一记录覆盖的槽位只允许 `roles[slot].model` 偏离基线到 Registry 已授权的同一槽位模型（`binding_ok` 其余项不变）。执行参数（`timeout_s`、`max_attempts`、`max_repair_rounds`、`concurrency`）、`required_capabilities`、`binding_source` **不受**授权谓词约束（仅受 §3.3/§3.5 与 M8/M9 约束），因此合法的收紧型 Profile 仍然 `AUTHORIZED`。这是**授权判定**的语义，不是 `gate` 输出的等价：此类 Profile 仍会因 Runtime 未绑定而追加 `PROFILE_UNBOUND`（[CLI §3.1](AGYFLOW_CLI_OVERRIDE_CONTRACT.md#31-gate--start--resume)）。

### 7.3 参与与不参与指纹的内容

| 参与 | 不参与 |
|---|---|
| `schema`、`version`、`name` | `description` |
| `defaults` 与全部角色绑定（含回退、capabilities）；`P` **按声明，不物化缺省**，`E` 物化（见下文） | `provenance` |
| 策略版本与指纹、约束集版本与指纹 | 文件路径、时间戳 |
| `authorization` | `authorization_record`（唯一贡献记录的 `id`/`sha256`/`expires_at`/`roles`，仅信封字段） |
| — | `dry_run`（安全闩锁，不是配置） |
| `origin`（`FILE` \| `CLI_OVERRIDE`） | `sources[].sha256`（原始字节摘要，单独展示） |
| — | `fingerprint`、`fingerprint_input`（自指字段，永不进入 `E`） |

- `profile_fingerprint` 对规范化内容求值，因此键序不同、`description` 不同的等价 Profile 得到相同指纹；原始文件字节摘要另由 `sources[].sha256` 提供。
- `origin` 参与 `E`，因此 CLI 覆盖结果与「数值相同的 Profile 文件」得到**不同**的 `effective_fingerprint`；覆盖永远不会产出与文件授权相同的绑定。
- 单次读取：解析与指纹必须使用同一份字节。实现不得先读文件解析、再重新读文件求哈希。
- 信封字段 `authorization_record`（与 `effective` 平级、不进入 `E`/指纹）只在存在唯一贡献记录时出现：`{id, sha256, expires_at, roles}`；`sha256` 是记录文件原始字节摘要，用于审计/TOCTOU 回显，不写回记录。无贡献记录时键缺失（不写 `null`）；记录 `id`/`sha256` 不进入 `E`，只有 `authorization` 判定进入 `E` 与 `effective_fingerprint`。

`E` 的字段集固定为：`schema` = `"agyflow.effective-config"`、`version` = `1`、`profile`（`{name, fingerprint}`；未选择 Profile 时省略该键）、`policy`（`{version, fingerprint}`）、`constraints`（`{version, fingerprint}`）、`roles`（对象，键为六个槽位名）、`defaults`（`{timeout_s, max_attempts, max_repair_rounds, concurrency}`）、`authorization`（`AUTHORIZED` | `NOT_AUTHORIZED`）、`origin`（`FILE` | `CLI_OVERRIDE`）。每个 `roles[slot]` 含 `agent`、`provider`、`model`、`effort`（可空）、四个参数整数、`required_capabilities`、`fallbacks[]`、`binding_source`；每个回退含 `agent`、`provider`、`model`、`effort`（可空）、`required_capabilities`。

`E` 与 `P` 相反：**物化**缺省值与继承值（`defaults` 与每角色四个参数一律为整数；未声明的 `effort` 为 `null`）。第三方可直接使用输出的 `fingerprint_input` 复算指纹，无需重走解析；若自行构造，必须同时知道本字段表与 Schema §3.3 的参数默认值。

信封字段 `fingerprint_input`（与 `effective` 平级，不进入 `E`）可选输出规范化字符串 `E`。它**不参与** `E` 自身，也不参与 `fingerprint`；消费方以 `domain || u64be(len(E)) || E` 重算指纹。

## 8. 错误码

### 8.1 AgyFlow 校验与 CLI（唯一词表）

| 错误码 | 触发 | 强制点 |
|---|---|---|
| `PROFILE_SCHEMA_INVALID` | Profile/选择文件：schema/version/类型错误、解析失败、必需字段缺失、非 UTF-8 或带 BOM；全局配置：结构/数值/缺 `schema`/非 UTF-8/相对路径错误 | A |
| `PROFILE_UNKNOWN_FIELD` | Profile/选择文件未知段或键、禁止字段；全局配置未知顶层/`[profiles]`/`[cli]` 键 | A |
| `PROFILE_NAME_INVALID` | 名称不合规（含路径分隔、`..`、大写、超长）或与文件名不一致；名称在构造任何路径之前即被拒绝 | A |
| `PROFILE_PATH_INVALID` | Profile/项目文件符号链接、非常规文件、目录逃逸、超过大小上限 | A |
| `PROFILE_UNKNOWN` | 选择的 Profile 不存在 | A |
| `PROFILE_NOT_ALLOWED_FOR_PROJECT` | 不在全局允许列表 | A |
| `PROJECT_PROFILE_NOT_ALLOWED` | 全局禁止项目选择 | A |
| `PROJECT_NOT_INITIALIZED` | 项目选择文件存在但项目未初始化 | A |
| `PROFILE_FINGERPRINT_MISMATCH` | 固定指纹与规范化内容指纹不一致 | A |
| `PROFILE_CONFIG_INVALID` | 全局配置自相矛盾（含 `ALLOWLIST` 为空、`require_project_fingerprint = false`），或全局配置路径中断言、符号链接分量、不可读/超限（不含非 UTF-8） | A |
| `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED` | 全局配置整数 `schema` 不是 1/2（含负数与 `schema = 3`；当前二进制接受 1/2；旧二进制 `5984036` 读取 `schema = 2` 为退出 2 的通用 JSON 错误，无 `error_code`，仍 fail closed） | A |
| `CONFIG_SOURCE_CONFLICT` | 同优先级重复声明、TOML 重复键、`profiles.allowed` 重复项、覆盖同槽位同字段重复 | A |
| `CONFIG_FIELD_UNKNOWN` | `config explain --field` 路径不存在、为对象/子树，或数组下标越界（4A-3.3 起） | A |
| `ROLE_UNKNOWN` / `ROLE_NOT_AUTHORIZED` | 槽位未知 / 已知未授权 | A |
| `ROLE_BINDING_MISSING` | 必需槽位未绑定 | A |
| `AGENT_UNREGISTERED` / `AGENT_CLI_MISMATCH` | Agent 未注册 / 与 Registry CLI 不符 | A |
| `PROVIDER_MISMATCH` / `PROVIDER_EXCLUDED` | Provider 不符 / 已排除 | A |
| `MODEL_UNKNOWN` / `MODEL_DISABLED` / `MODEL_EXCLUDED` / `MODEL_ID_UNSAFE` | 模型不可用 | A |
| `MODEL_DUPLICATE_BINDING` | 同一 Profile 内主绑定重复 | A |
| `MODEL_NOT_AUTHORIZED_FOR_ROLE` | 授权范围不含该槽位或回退伪槽位 | A |
| `EFFORT_UNSUPPORTED` / `EFFORT_CONSTRAINT_CONFLICT` | effort 不可用 / 违反强制约束 | A |
| `POLICY_CONSTRAINT_CONFLICT` | **没有专用码**的强制约束冲突（见本节末「码优先级」） | A |
| `CAPABILITY_MISSING` / `CAPABILITY_UNVERIFIED` | 能力不足 / 未验证 | A |
| `FALLBACK_CHAIN_TOO_LONG` | 回退数量超过角色上限 | A |
| `FALLBACK_UNAUTHORIZED` | 回退成员不合法或数量与策略不一致 | A |
| `FALLBACK_DUPLICATE` | 回退重复、占位或与主绑定相同 | A |
| `CONTROLLER_FALLBACK_FORBIDDEN` / `CONTROLLER_EXCLUSIVITY_VIOLATION` | Controller 回退 / 非 agy 或重复 | A |
| `ESCALATION_FORBIDDEN` | Scientist 升级 | A |
| `REVIEWER_NOT_INDEPENDENT` / `REVIEWER_FALLBACK_MUST_BE_NON_GPT` | 评审独立性 / 回退为 GPT 家族 | A |
| `BUDGET_EXCEEDS_CEILING` / `CONCURRENCY_EXCEEDS_CEILING` / `TIMEOUT_OUT_OF_RANGE` | 参数越界 | A |
| `PROFILE_NOT_AUTHORIZED` / `PROFILE_UNBOUND` | 无有效授权（未满足 §7.2/授权记录规范 §6 谓词；记录诊断明细按下一组码输出）/ Runtime 未绑定有效配置 | A |
| `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION` | 授权命令收到模型/effort 覆盖 | A |
| `PROFILE_OVERRIDE_NOT_ALLOWED` / `PROFILE_NOT_RESOLVED` | `--profile` 与解析不一致 / 无解析结果 | A |
| `DRY_RUN_REQUIRED_FOR_OVERRIDE` | 诊断命令使用覆盖但未带 `--dry-run` | A |
| `OVERRIDE_SYNTAX_INVALID` / `OVERRIDE_FIELD_NOT_ALLOWED` | 覆盖语法非法 / 覆盖 Agent、Provider 或原始模型 | A |
| `FALLBACK_EXHAUSTED` | 全部回退候选在调度期不可用 | **R** |
| `AUTHORIZATION_RECORD_INVALID` | 授权记录目录/文件/撤销列表结构、编码、大小、符号链接/错误类型、枚举或项目内路径错误；记录 `roles` 含已知未授权槽位（附 `ROLE_NOT_AUTHORIZED`）或未知槽位（附 `ROLE_UNKNOWN`） | A |
| `AUTHORIZATION_RECORD_DUPLICATE` | 两个结构合法记录文件声明同一 `id`（全目录唯一性，全局前置条件；**优先级 2**） | A |
| `AUTHORIZATION_RECORD_AMBIGUOUS` | 两条以上生效记录重叠覆盖同一槽位，或需两条以上生效记录共同覆盖偏离槽位（多记录授权；**优先级 3**） | A |
| `AUTHORIZATION_RECORD_REVOKED` | 与当前 `project_id` 相同的现有记录被 `revoked.toml` 撤销（撤销优先于未生效/过期/不匹配；**优先级 4**） | A |
| `AUTHORIZATION_RECORD_NOT_YET_VALID` | 与当前 `project_id` 相同的记录满足 `t < not_before − 60s`（**优先级 5**） | A |
| `AUTHORIZATION_RECORD_EXPIRED` | 与当前 `project_id` 相同的记录满足 `t ≥ expires_at + 60s`（**优先级 6**） | A |
| `AUTHORIZATION_RECORD_MISMATCH` | 与当前 `project_id` 相同的记录 `profile_fingerprint`/`policy_fingerprint`/`constraints_fingerprint`/`worktree_id` 不匹配（**优先级 7**） | A |

授权记录诊断码规则（append-only 追加，一次性完整加入）：七码按固定优先级 `INVALID > DUPLICATE > AMBIGUOUS > REVOKED > NOT_YET_VALID > EXPIRED > MISMATCH`；目录/文件/记录结构非法先于全局 `id` 重复再先于全局重叠/多贡献歧义。结构合法且 `project_id` 不匹配当前项目的记录被忽略（不产生 `MISMATCH`、不参与覆盖/歧义），但结构非法与全目录 `id` 重复仍为全局失败。同一记录只登记一个主码（优先级最高者），违规输出按「优先级 → 记录 `id` → 槽位」稳定排序；`INVALID`/`DUPLICATE`/`AMBIGUOUS` 使整体 `NOT_AUTHORIZED`，`REVOKED`/`NOT_YET_VALID`/`EXPIRED`/`MISMATCH` 仅使该记录不贡献覆盖、槽位退回基线。七码是 AgyFlow 诊断词表，**不加入** Runtime 契约 v1 封闭 `error_codes`；门禁 `blockers[]` 折叠为既有 `PROFILE_NOT_AUTHORIZED`/`PROFILE_UNBOUND`，记录码不泄漏到 `gate`/`start`/`resume`/Runtime v1 输出。生命周期窗口为 `t ≥ not_before − 60s` 且 `t < expires_at + 60s`；到期自动失效、撤销不可复用、删除记录文件不产生 `REVOKED`（`revoked.toml` 中指向不存在记录的条目惰性保留）。

码优先级（冻结）：`同一个违规`定义为**同一条规则被违反**；每条规则只产生**一个**码。约束有专用码时用专用码——`CONTROLLER_EXCLUSIVITY_VIOLATION`、`CONTROLLER_FALLBACK_FORBIDDEN`、`FALLBACK_CHAIN_TOO_LONG`、`FALLBACK_UNAUTHORIZED`、`PROVIDER_EXCLUDED`、`MODEL_*`、`EFFORT_*`、`CAPABILITY_*`、`TIMEOUT_OUT_OF_RANGE`、`BUDGET_EXCEEDS_CEILING`、`CONCURRENCY_EXCEEDS_CEILING`、`REVIEWER_*`、`ESCALATION_FORBIDDEN`。**同一事实命中多个专用码时取字段级最具体者**：模型属于被排除 Provider 时恒为 `PROVIDER_EXCLUDED`，不再追加 `MODEL_EXCLUDED`。v1 无模型级排除清单，`MODEL_EXCLUDED` 保留但当前不可达，排除一律经 `PROVIDER_EXCLUDED`。`POLICY_CONSTRAINT_CONFLICT` 只用于**尚无专用码**的强制约束冲突；不得用它覆盖专用码。

### 8.2 Runtime 契约 v2 新增码（4B）

以下标识符只在 Runtime 契约 v2 生效后使用。当前契约 v1 的 `error_codes` 是封闭列表，七个 `AUTHORIZATION_RECORD_*` **不是** Runtime 码、不加入 v1 `error_codes`；Runtime v1 仍以 `RUNTIME_*` 阻断、`launch = BLOCKED`、`binding = NOT_BOUND`。v2 必须显式追加并同步 [Runtime 接口契约](R2_RUNTIME_INTERFACE_CONTRACT.md#71-契约-v2-计划追加未生效)；v2 事务内按授权记录规范 §9.1 对单一一致快照复核完整记录集与重算唯一贡献记录，失败只输出固定优先级的一个 reason（摘要/归一化指纹不一致 `EFFECTIVE_CONFIG_MISMATCH`；仅工作树不匹配候选或请求/绑定工作树不一致 `WORKTREE_CONFIG_MISMATCH`；其余记录集/绑定/路由失败 `ROUTE_UNAUTHORIZED`）。**Runtime reason code 无前缀；AgyFlow 门禁阻断码有 `RUNTIME_` 前缀**，两者不得混用。

Runtime reason code（`conformance_report.reason_code`）：

| 码 | 触发 |
|---|---|
| `EFFECTIVE_CONFIG_MISMATCH` | 回显的 `effective_config_fingerprint` 与 AgyFlow 解析结果不一致 |
| `WORKTREE_CONFIG_MISMATCH` | 同一 `project_id` 下 worktree 与有效配置绑定不一致 |
| `ROUTE_UNAUTHORIZED` | 收到未授权角色、模型或回退 |

AgyFlow 门禁阻断码（`gate.blockers[]`）：

| 码 | 触发 | 强制点 |
|---|---|---|
| `RUNTIME_EFFECTIVE_CONFIG_MISMATCH` | 消费到 `EFFECTIVE_CONFIG_MISMATCH` | A+R |
| `RUNTIME_WORKTREE_CONFIG_MISMATCH` | 消费到 `WORKTREE_CONFIG_MISMATCH` | A+R |
| `RUNTIME_ROUTE_UNAUTHORIZED` | Runtime 侧 fail closed 的最终裁判 | R |

### 8.3 既有 R2-B 门禁阻断码（不新增、不改名）

以下码已存在于 `src/gate.rs` 与 [R2 策略执行](R2_POLICY_ENFORCEMENT.md)，本规格不重新定义，只声明它们仍是有效阻断码，Profile 实现不得删除或改写：

| 码 | 说明 |
|---|---|
| `RUNTIME_PROJECT_UNVERIFIED` | 项目状态不可验证 |
| `RUNTIME_CONFORMANCE_DRIFT` | 执行层与策略漂移 |
| `RUNTIME_CONFORMANCE_ISSUES_REPORTED` | `CONFORMANT` 却携带 issues |
| `RUNTIME_BINDING_FAILED` | Runtime binding 未通过 |
| `RUNTIME_COMPATIBILITY_UNVERIFIED` | 兼容性未验证 |
| `RUNTIME_CONTRACT_UNIMPLEMENTED` | 契约 v1 未实现 |

完整集合以 `src/gate.rs` 为准；新增或重命名任何码都需要一次独立复审。

### 8.4 响应规则

错误响应只包含：稳定错误码、归一化字段路径（§6.2）、角色槽位、来源种类、必要时摘要后的值。原始未知键、令牌、凭据、完整模型输出一律不回显。

## 9. 版本与兼容

- Profile `version = 1` 为本规格。新增可选字段需要 `version` 升版；删除或收紧语义同样升版。
- 未知 `version` → `PROFILE_SCHEMA_INVALID`，不得按最新版猜测解析。
- 全局配置 `schema = 1` 永远按当前行为解析；`schema = 2` 才启用 `[profiles]` 与 `[authorizations]`。
- 当前二进制解析全局配置时先按 schema 选择已知键集：`schema` 不是 1/2 的整数返回 `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED`（退出码 2）；未知段/键返回 `PROFILE_UNKNOWN_FIELD`；重复 TOML 键与重复 `allowed` 返回 `CONFIG_SOURCE_CONFLICT`；类型/相对路径/缺 `schema`/非 UTF-8 等结构或文档错误返回 `PROFILE_SCHEMA_INVALID`（只有路径/符号链接/不可读/超限映射 `PROFILE_CONFIG_INVALID`）；`[authorizations] dir` 相对路径或原始字节含 `.`/`..` 在授权记录加载阶段返回 `AUTHORIZATION_RECORD_INVALID` 记录集诊断（在打开授权目录前拒绝；`gate` 折叠为 `PROFILE_NOT_AUTHORIZED`，不视为顶层配置错误）。这些分支均有 `tests/cli.rs::global_schema_two_is_structured_and_fail_closed` 与路径用例覆盖。
- 没有 `config.toml` 文件时使用内置默认设置（schema 1 等价）；已存在的文件省略 `schema` 不是默认 schema 1，而是 `PROFILE_SCHEMA_INVALID`。
- 旧二进制（`5984036`）读取 `schema = 2` 时不认识 `[profiles]`/`[authorizations]`，以退出码 2 返回通用 JSON 错误 `{"error":"global configuration has an invalid schema or path","state":"FAIL"}`（无 `error_code`），fail closed、不忽略新段继续；这是回滚兼容边界。
- 回滚需要同时降级二进制与配置文件；只降级二进制的旧二进制会拒绝 `schema = 2`（fail closed）。操作步骤见 `docs/INSTALLATION_AND_ROLLBACK.md`。
- 本文档冻结后，任何字段命名或错误码变更都需要一次独立复审并更新 [验证矩阵](AGYFLOW_ROLE_ROUTING_VALIDATION_MATRIX.md)。
