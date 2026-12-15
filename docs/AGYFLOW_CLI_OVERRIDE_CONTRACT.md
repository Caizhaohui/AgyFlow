# AgyFlow CLI 覆盖契约

状态：`DESIGN_FROZEN_4A / WIRED_4A_3_4_4A_4`（接口冻结；诊断覆盖、全局 `schema = 2`、项目选择、`doctor --profile` 与 AgyFlow 侧授权记录校验/唯一贡献记录信封已接线；Runtime 绑定与 Runtime v2 事务内复核仍未实现，生产记录未创建、授权入口未变更）。

本文件冻结可配置角色路由的 CLI 表面：命令分类、覆盖语法、优先级、退出码、JSON 形状与审计要求。目标是**增量兼容**现有 CLI；现有 `doctor` / `status` / `policy` / `gate` / `contract` / `start` / `resume` / `init` 的名称、退出码语义与已有 JSON 键不得改变。

配套：[架构](AGYFLOW_ROLE_CONFIGURATION_ARCHITECTURE.md)、[Schema](AGYFLOW_PROFILE_SCHEMA_SPEC.md)、[Runtime 兼容性](AGYFLOW_RUNTIME_CONFIGURATION_COMPATIBILITY.md)、[验证矩阵](AGYFLOW_ROLE_ROUTING_VALIDATION_MATRIX.md)。

## 1. 原则

1. **诊断不等于授权。** 新增命令只能产生解析、校验与解释结果，不能产生派发、租约、会话或进程。
2. **覆盖不能绕过约束。** CLI 覆盖优先级高于项目配置，但永远低于 Mandatory Policy Constraints。
3. **授权命令收紧。** `gate` / `start` / `resume` 不接受模型或 effort 覆盖；`--profile` 只允许复述已解析结果。
4. **一次解析。** 每个命令先构造 Effective Configuration，再执行完整 Policy Conformance Validation，最后才输出。
5. **稳定输出。** JSON 键为契约；新增键必须可选，不得重命名或改变类型。
6. **不回显敏感值。** 未知角色键、未知字段原文、令牌、凭据、模型输出一律不回显。

## 2. 命令分类

| 命令 | 类别 | 读取 Runtime | 改变系统 | 覆盖 |
|---|---|---|---|---|
| `profiles list` | 诊断 | 否 | 否 | 不接受 |
| `roles list` | 诊断 | 否 | 否 | 不接受 |
| `agents list` | 诊断 | 否 | 否 | 不接受 |
| `models list` | 诊断 | 否 | 否 | 不接受（可按角色过滤） |
| `config show` | 诊断 | 否 | 否 | 已接线：`--profile`、`--role-model`、`--role-effort`、`--dry-run` |
| `config validate` | 诊断 | 否 | 否 | 已接线：同上 |
| `config explain` | 诊断 | 否 | 否 | 已接线：同上（加 `--field`） |
| `doctor` | 诊断 | 只读探针 | 否 | 已接线：`--profile`（不覆盖模型/effort） |
| `status` / `policy` / `contract` | 诊断 | 否 | 否 | 不适用（`policy` 仍支持 `--policy-dir`） |
| `gate` | 授权前置 | 只读契约 | 否 | 拒绝模型/effort 覆盖 |
| `start` / `resume` | 授权 | 只读契约 | **是（未来）** | 拒绝模型/effort 覆盖 |
| `init` | 项目元数据 | 否 | 是（本地） | 不接受 |

`gate` 仍是预检，不持有任何凭据。真实 dispatch 必须由 Runtime 在事务内复核策略指纹、有效配置指纹、租约与 revision。

## 3. 授权命令与诊断命令

### 3.1 `gate` / `start` / `resume`

- 拒绝 `--role-model`、`--role-effort`：`OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION`，退出码 2。
- 接受 `--profile <name>` 仅当它等于解析结果（项目选择优先，其次全局默认）。不一致 → `PROFILE_OVERRIDE_NOT_ALLOWED`；无解析结果 → `PROFILE_NOT_RESOLVED`。
- 继续拒绝 `--policy-dir`（现状不变）。
- 当**已解析出 Profile 且授权通过**、但 Effective Configuration 未被 Runtime 绑定时，追加 `PROFILE_UNBOUND` 阻断码。v4.2 契约下这是恒定状态，因此 `gate` 仍为 `DENY`。
- 未选择任何 Profile 时，`blockers` 与现状逐字节相同，**不**追加 `PROFILE_UNBOUND`；唯一例外是授权记录目录结构非法/枚举失败等记录集全局前置失败，仍折叠追加既有的 `PROFILE_NOT_AUTHORIZED`（不含任何 `AUTHORIZATION_RECORD_*` 码）。
- 已选择 Profile 但未通过授权谓词时，追加 `PROFILE_NOT_AUTHORIZED`，不得静默回退到默认绑定。
- `start` / `resume` 继续返回 `BLOCKED`，不构造 launch argv。

### 3.2 诊断命令

- 已接线（4A-3.4）：`--profile`、`--role-model`、`--role-effort`、`--dry-run`。本节余下条目描述其契约。
- 输出必须包含 `binding = "NOT_BOUND"` 与 `authorization` 状态，避免被误读为可派发。
- 使用覆盖时必须显式传入 `--dry-run`，否则 `DRY_RUN_REQUIRED_FOR_OVERRIDE`。理由：覆盖结果不允许被脚本当作稳定配置消费。
- 诊断命令永不接触 Runtime 数据库、租约、任务或会话。

## 4. 选项语法

| 选项 | 取值 | 可重复 | 说明 |
|---|---|---|---|
| `--profile <NAME>` | `[a-z0-9][a-z0-9._-]{0,63}` | 否 | 选择 Profile |
| `--role-model <ROLE>=<KEY>` | 角色别名或槽位名；Registry key | 是 | 覆盖角色模型 |
| `--role-effort <ROLE>=<EFFORT>` | 角色别名；`low`\|`medium`\|`high`\|`xhigh`\|`max`\|`ultra` | 是 | 覆盖 reasoning effort |
| `--dry-run` | 无值 | 否 | 声明无副作用；覆盖时为必需 |
| `--json` | 无值 | 否 | 机器可读输出 |

语法规则：

1. 值必须形如 `A=B`，两侧非空；`ROLE` 先经现有别名表规范化为槽位名。
2. 未知角色 → `ROLE_UNKNOWN`；已知未授权槽位 → `ROLE_NOT_AUTHORIZED`。
3. 同一角色重复覆盖 → `CONFIG_SOURCE_CONFLICT`。
4. 覆盖值为空的 `A=` 或缺少 `=` → `OVERRIDE_SYNTAX_INVALID`。
5. 覆盖不得包含原始 `model_id`、Provider 或 Agent；这些只能由 Profile 与 Registry 决定。尝试覆盖 → `OVERRIDE_FIELD_NOT_ALLOWED`。
6. 覆盖值不得以 `-` 开头，不得包含空白或控制字符。
7. `--role-model` 值必须是 Registry key 语法 `[a-z0-9_]{1,96}`；原始 `model_id`、含 `/` 或大写的值一律 `OVERRIDE_FIELD_NOT_ALLOWED`。覆盖命中 Registry key 时，其 `agent`/`provider` 自动取该 key 的 Registry 属性，不接受调用方指定。
8. `--role-effort` 值必须属于六值词表，否则 `EFFORT_UNSUPPORTED`；若被覆盖角色原本未声明 `effort`，遮蔽链只含 `BUILTIN`（不得虚报 `PROFILE`）。

角色别名沿用现有映射：`controller`、`architect`、`developer` / `complex_developer`、`routine_developer`、`reviewer` / `independent_reviewer`、`scientist` / `scientific_analyst`。输出始终使用规范槽位名。

## 5. 覆盖与优先级

```text
Mandatory Policy Constraints > CLI Overrides > Project Configuration > Profile > Global Defaults > Built-in Defaults
```

- 覆盖逐字段生效，不整文档替换。
- 覆盖违反强制约束 → 该约束的专用码（如 `TIMEOUT_OUT_OF_RANGE`、`FALLBACK_CHAIN_TOO_LONG`、`EFFORT_CONSTRAINT_CONFLICT`）；没有专用码时才用 `POLICY_CONSTRAINT_CONFLICT`。不自动纠正。
- 覆盖不改变 Registry 授权：覆盖目标 key 仍须 enabled、未排除、授权范围覆盖该槽位。
- 覆盖不改变 Profile 指纹；但它改变 `effective_fingerprint`，被覆盖字段的 `provenance` 获胜者为 `CLI_OVERRIDE`，`shadowed` 依据**文件原始声明**与 Registry 派生来源生成：Profile 原本声明该字段时列 `[PROFILE, BUILTIN]`，原本缺失时只列 `[BUILTIN]`。模型覆盖同时改写该角色的 `model` 与 Registry 派生的 `agent`/`provider`，三者 provenance 都为 `CLI_OVERRIDE`；`roles.<slot>.binding_source` 同样为 `CLI_OVERRIDE`（只在被覆盖角色上写入该 provenance 条目）。
- **无覆盖基线不变**：文件解析结果的 `provenance` 不含任何 `roles.<slot>.binding_source` 条目，`effective.roles.<slot>.binding_source` 仍为 `PROFILE`，`config explain` 对 resolver 自有字段（含 `binding_source`）仍回退 `BUILTIN`；`dry_run = true` 且信封与 4A-3.3 逐字节一致。
- 规范化输入包含 `origin = "CLI_OVERRIDE"`（文件解析为 `"FILE"`）。因此即使覆盖值与文件值完全相同，`effective_fingerprint` 也必然不同；覆盖结果不能冒充文件授权。
- `--dry-run` 不参与指纹：它是安全闩锁，不是配置值。有覆盖却缺失闩锁时，命令在解析覆盖值、任何项目选择或 Profile 文件 I/O 之前失败（`DRY_RUN_REQUIRED_FOR_OVERRIDE`），畸形覆盖值也不得先产生语法违规或回显；不产生可消费输出，也不报告选择文件缺陷；该失败信封停在 `stage = STRUCTURE`。

Profile 名称解析优先级（4A-3.4 起）：

```text
--profile > 项目选择（.agyflow/profile.toml）> 全局默认（[profiles].default）> 未解析
```

`--profile` 只替换**名称**，不替换审计：项目选择文件存在但缺陷时，诊断命令仍以该缺陷失败，不会被 `--profile` 掩盖。项目选择只有在它实际提供了名称时才会出现在信封 `sources[]` 中（`kind = "PROJECT"`，`sha256` 为文件原始字节摘要）。

## 6. 退出码

| 码 | 含义 |
|---|---|
| `0` | 结构/绑定校验 PASS，且（config `validate`/`show`/`explain`）`validation = PASS` 且 `authorization = AUTHORIZED`（不要求 `binding`；非阻断记录生命周期诊断如 `AUTHORIZED` 基线下的 `EXPIRED` 不改变退出码）；`profiles`/`roles`/`agents`/`models list` 与 `policy` 按各自成功条件 |
| `2` | 阻断性失败：`validation = FAIL`、`authorization = NOT_AUTHORIZED`、`gate`/`start`/`resume` 阻断、覆盖被拒绝、输出写入失败；`policy` 在 `validation != PASS` 或 `runtime.binding != PASS` 时亦为 2 |

沿用现有约定：`policy` 在 `validation != PASS` 或 `runtime.binding != PASS` 时返回 2。新命令不引入第三个退出码，避免调用方需要新增分支。

`config validate` 的 `0` 只表示「配置自洽 + 约束满足 + 授权记录成立」；它**不**表示可以派发。JSON 中 `binding` 恒为 `NOT_BOUND`（直到 Runtime 契约支持）。4A-4 起偏离 `ROUTING.yaml` 的主模型可由唯一有效且匹配的授权记录覆盖（`validation = PASS`、`authorization = AUTHORIZED`、`binding = NOT_BOUND`）；`config validate` 退出码只由 `validation` 与 `authorization` 决定（`PASS` + `AUTHORIZED` 返回 0，与 `binding = NOT_BOUND` 无关；Runtime 未绑定只影响派发门禁的 `PROFILE_UNBOUND`/`gate DENY`）；等于 `ROUTING.yaml` 基线的 Profile 在记录集全局前置条件成立（目录/文件结构合法、无重复 `id`、无重叠生效记录或多贡献歧义）时无需贡献记录即 `AUTHORIZED`/退出 0（记录集中可存在 `REVOKED`/`EXPIRED`/`MISMATCH` 等非阻断生命周期诊断）；记录集结构非法、重复 `id` 或全局歧义在基线 Profile 上同样使 `authorization = NOT_AUTHORIZED`/退出 2。偏离基线的槽位需要唯一有效记录覆盖，否则或任意 Schema §6 第 1–10 步约束违反返回 `authorization = NOT_AUTHORIZED` 与退出码 2；`profiles list` 仍逐条输出并返回 0（选择/枚举级失败另见 §8.1）。

4A-3.1 的 `STRUCTURE` 阶段尚未求值授权与绑定：此时 `0` 仅表示「Profile 文档结构通过」，`authorization = NOT_AUTHORIZED`、`binding = NOT_BOUND`、`pending = ["RESOLVE","AUTHORIZE","BIND"]`。未提供 `--profile` 时命令**不读取任何 Profile 文件**（全局配置与项目元数据仍照常加载），返回 `PROFILE_NOT_RESOLVED` 与退出码 2，绝不返回 `0`；全局配置本身不可读或版本不符时更早失败关闭。

## 7. JSON 契约

统一信封（所有 `config *` 与 `profiles/roles/agents/models list`）：

```json
{
  "schema": "agyflow.config",
  "version": 1,
  "command": "config.validate",
  "state": "PASS",
  "validation": "FAIL",
  "authorization": "NOT_AUTHORIZED",
  "binding": "NOT_BOUND",
  "dry_run": true,
  "profile": {"name": "scientific-hpc", "fingerprint": "…64…", "path": "/abs/…"},
  "policy": {"version": "4.2", "fingerprint": "…64…", "source": "AUTHORITATIVE"},
  "constraints": {"version": "1", "fingerprint": "…64…"},
  "effective": {
    "schema": "agyflow.effective-config",
    "version": 1,
    "profile": {"name": "scientific-hpc", "fingerprint": "…64…"},
    "policy": {"version": "4.2", "fingerprint": "…64…"},
    "constraints": {"version": "1", "fingerprint": "…64…"},
    "roles": {
      "R3_PRIMARY_DEVELOPER": {
        "agent": "opencode",
        "provider": "zhipuai-coding-plan",
        "model": "opencode_glm_5_4",
        "effort": null,
        "timeout_s": 1800,
        "max_attempts": 4,
        "max_repair_rounds": 3,
        "concurrency": 1,
        "required_capabilities": ["model_call", "worktree_write"],
        "binding_source": "PROFILE",
        "fallbacks": []
      }
    },
    "defaults": {"timeout_s": 1800, "max_attempts": 4, "max_repair_rounds": 3, "concurrency": 1},
    "authorization": "NOT_AUTHORIZED",
    "origin": "FILE"
  },
  "fingerprint": "…64…",
  "fingerprint_input": "<canonical JSON string == E>",
  "sources": [
    {"kind": "GLOBAL", "path": "/home/u/.config/agyflow/config.toml", "sha256": "…"},
    {"kind": "PROFILE", "id": "scientific-hpc", "path": "/abs/…", "sha256": "…"},
    {"kind": "PROJECT", "path": "/work/.agyflow/profile.toml", "sha256": "…"}
  ],
  "provenance": {
    "roles.R3_PRIMARY_DEVELOPER.model": {"winner": "PROFILE", "shadowed": ["GLOBAL", "BUILTIN"]}
  },
  "violations": [
    {"code": "MODEL_NOT_AUTHORIZED_FOR_ROLE", "path": "roles.R3_PRIMARY_DEVELOPER.model"}
  ],
  "next": "Resolve the listed violations before requesting Runtime binding"
}
```

稳定性要求：

- `schema` / `version` 为信封契约；新增键只允许追加。
- `effort` 在未声明且模型不暴露控制时为 `null`（JSON），不得伪造成 `"EFFORT_UNVERIFIED"` 模型值。
- `violations` 恒为 `{code, path}`，码取自 Schema §8 的唯一词表。resolver 层用 `roles.<slot>.<field>` / `defaults.<field>`；文档层用 `document`/`schema`/`version`/`name`/`description`/`defaults`/`roles`/`roles.<slot>`（缺绑定）与 `roles.[REDACTED_ROLE]`（未知槽位）；命令层用其失败对象的符号路径（`profile`、`field`、`role`、`registry`、`constraints`、`policy`、`authorization`、`profiles`、`agents`、`agents.<cli>`）；Registry 视图用 `models.<key>.model_id`。顺序稳定，按流水线阶段、再按角色槽位名、再按字段名、最后按码排序。
- `sources` 只含实际读取的文件；不存在的来源省略。`sources[].sha256` 是**原始文件字节**摘要，用于复现读取内容；Profile 来源带 `id`（Profile 名）。
- `profile.fingerprint` 与信封 `fingerprint` 按 [Schema §7](AGYFLOW_PROFILE_SCHEMA_SPEC.md#7-规范化与指纹) 的规范化公式计算，**不是**原始字节摘要。
- 信封 `fingerprint_input` 输出规范化字符串 `E`；消费方可用域前缀 + 长度前缀 + `E` 独立重算信封 `fingerprint`，无需猜测字段集。
- `effective` 就是规范化 `E` 本身，不含 `fingerprint`/`fingerprint_input`/`provenance` 这三个自指或信封字段；它们与 `sources`、`violations` 同在 `effective` 之外，与 `effective` 平级。Rust resolver 的 `EffectiveConfig` 使用同一布局（`effective`、`provenance`、`fingerprint`、`fingerprint_input` 等为同级字段），4A-3.3 的序列化器按本节键名输出，不再把自指字段嵌进 `effective`。
- `effective.roles[]` 必须包含全部 `RoleBinding` 字段（含 `max_attempts`、`max_repair_rounds`、`concurrency`、`binding_source`）；缺字段视为契约缺陷。
- 不回显原始未知键；错误信息只带 `父路径.[REDACTED_FIELD]`（见 [Schema §6.2](AGYFLOW_PROFILE_SCHEMA_SPEC.md#62-未知字段的路径归一化)）。
- 4A-3.3 起，`config validate`/`show`/`explain` 与四个 `list` 输出本节信封。仅当 Profile 文档层失败时报告停在 `stage = "STRUCTURE"`，此时 `effective`、`provenance`、`explain`、`fingerprint` 缺失；调用方不得把缺键解释为通过。
- 顶层 `profile`/`policy`/`constraints`/`authorization` 是同一命令结果的摘要（`profile` 额外带 `path`，`policy` 带 `source`），必须由同一结果派生；它们不是第二套来源，权威值以 `effective` 与信封 `fingerprint` 为准。

非 JSON 模式沿用现有扁平分栏打印（`key = value`），数组按 JSON 单行输出。

## 8. 命令规格

### 8.1 `profiles list`

列出可见 Profile：名称、路径、指纹、是否在当前项目允许、是否已授权。

```json
{"schema":"agyflow.config","version":1,"command":"profiles.list","profiles":[
  {"name":"standard","path":"/abs/standard.toml","fingerprint":"…","selected":false,
   "allowed_for_project":false,"authorization":"AUTHORIZED","validation":"PASS"}
]}
```

`validation` 与 `authorization` 是两个独立字段：`validation` 只表示 Profile 文档解析与 Schema §6 第 1–10 步最终有效绑定校验是否通过；`authorization` 表示 Schema §7.2 授权谓词与记录集谓词的真实结果，不是占位值。任一 Profile 解析失败或第 1–10 步失败不使整个命令失败；该条目 `validation = "FAIL"`、`authorization = "NOT_AUTHORIZED"` 并带 `violations`。可解析且第 1–10 步通过的条目逐条交给 resolver：若仅授权谓词或记录集（结构非法、重复、重叠/歧义、缺少覆盖、生命周期不匹配等）失败，该行仍为 `validation = "PASS"`、`authorization = "NOT_AUTHORIZED"` 并带对应 `violations`；例如合法基线 Profile 遇到畸形记录集时输出 `validation = "PASS"`、`authorization = "NOT_AUTHORIZED"`。4A-3.4 起 `selected` 来自项目选择或全局默认的解析结果，`allowed_for_project` 来自 `[profiles]` 允许列表；两者都是结构视图，不产生绑定，因此列表不选择 Profile，顶层 `authorization` 恒为 `NOT_AUTHORIZED`。信封的 `sources` 含 `Config::load` 实际读取的 GLOBAL 来源，`policy`/`constraints` 为同一命令读取的摘要。退出码 0，除非 Profile 目录本身不可读或是符号链接、项目选择文件存在缺陷（未初始化/不允许/指纹不匹配/格式非法等），或配置的全局默认/项目选择指向未在枚举集中出现的 Profile 等选择/枚举级失败（2）；单个可枚举 Profile 的解析/绑定失败只在该行输出 `validation = FAIL`，授权/记录集失败只在该行输出 `authorization = NOT_AUTHORIZED`（`validation` 仍可为 `PASS`），两者均带该行 `violations` 且不改变列表命令退出码 0。

### 8.2 `roles list`

列出 Role Registry 槽位、授权状态、最大回退数、是否必需 effort。

### 8.3 `agents list`

列出内置 Agent 注册表：`id`、`cli`、能力及状态、`executable`（来自现有探针）。能力为 `UNVERIFIED` 时必须显式呈现，不得省略。

### 8.4 `models list`

列出 Registry 条目：key、`cli`、`provider`、`model_id`、`enabled`、`fallback_eligible`、`authorization_scope`、`default_effort`、`supported_efforts`。支持 `--role <ROLE>` 过滤为「该槽位可用」。

`model_id` 输出遵循现有 `safe_model_id` 规则；不安全值以 `[REDACTED]` 替代并标注 `MODEL_ID_UNSAFE`。该标注在 `--role` 过滤**之前**求值：被过滤掉的条目仍报告 `MODEL_ID_UNSAFE`，否则过滤会把 Registry 完整性信号隐藏成空列表。

### 8.5 `config show`

打印 Effective Configuration（不含 `provenance` 细节，除非 `--json`）。必须包含 `authorization` 与 `binding`。

### 8.6 `config validate`

执行完整流水线，输出 `validation`、`authorization`、`violations`、信封 `fingerprint`。退出码 0/2。`config show` 与 `config explain` 共用同一信封/覆盖/闩锁/选择语义；`config show` 文本模式打印 `effective` 而不打印 `provenance`，`config explain` 的 `--field` 只回答叶子字段。

4A-3.3 起 `config validate` 执行 STRUCTURE → RESOLVE → AUTHORIZE。`validation` 表示 Schema §6 第 1–10 步（文档/规范化、Registry/约束集、E1–E5 与最终有效绑定 M1–M10）；`authorization` 表示第 11 步授权谓词与记录集（`validation = FAIL` 时恒 `authorization = NOT_AUTHORIZED`；第 1–10 步通过但谓词/记录集失败时 `validation = PASS`、`authorization = NOT_AUTHORIZED`）；`binding` 恒为 `NOT_BOUND`。`dry_run` 在未请求覆盖时恒为 `true`（与 4A-3.3 输出逐字节一致）；请求了 `--role-model`/`--role-effort` 时等于是否声明了 `--dry-run`，因此只在该次运行中表达闩锁状态。授权求值后 `pending = ["BIND"]`；进入 resolver 前为 `["RESOLVE","AUTHORIZE","BIND"]`；`stage = "RESOLVE"` 阶段失败（Registry/约束集/`PolicyRef`/resolver 求值）时为 `["AUTHORIZE","BIND"]`。四个 `list` 不选择 Profile：`stage = "STRUCTURE"`、`pending = []`，顶层 `authorization` 保持 `NOT_AUTHORIZED`。`stage` 在进入 resolver 后为 `"RESOLVE"`，求值后为 `"AUTHORIZE"`；退出码 `0` 仅当 `validation = "PASS"` 且 `authorization = "AUTHORIZED"`。未提供 `--profile`、且项目选择与全局默认都未给出名称时返回 `PROFILE_NOT_RESOLVED`（退出码 2）。

文档层失败时只输出 `schema`、`version`、`command`、`state`、`stage = "STRUCTURE"`、`dry_run`、`sources`、`validation`、`authorization`、`binding`、`pending`、`violations`、`policy`；`profile`（未解析时省略该键，不写 `null`）、`constraints`、`effective`、`fingerprint`、`fingerprint_input`、`provenance`、`explain`、`next` 均缺失。调用方不得把缺键解释为通过。

`--role-model`/`--role-effort`/`--dry-run` 覆盖与 `origin = "CLI_OVERRIDE"` 已在 4A-3.4 接线（CFG-CLI-01…10）。覆盖类失败一律停在 `stage = "STRUCTURE"`，且不产生 `effective`、`fingerprint` 或 `provenance`。

### 8.7 `config explain`

按字段路径解释来源与遮蔽链，支持 `--field <path>`：

```text
$ agyflow config explain --field roles.R3_PRIMARY_DEVELOPER.model
roles.R3_PRIMARY_DEVELOPER.model = opencode_glm_5_4
  winner   PROFILE  scientific-hpc (sha256:…)
  shadowed GLOBAL   config.toml
  shadowed BUILTIN  v4.2-contract
  constraint M5     authorization_scope contains R3_PRIMARY_DEVELOPER: PASS
```

`--field` 只接受叶子字段：标量与数组（如 `roles.R3_PRIMARY_DEVELOPER.required_capabilities`、`roles.R0_CONTROLLER.fallbacks`，后者对禁止回退的槽位是空数组）都可回答；未知路径、越界数组下标与对象/子树（如 `roles`、`roles.R3_PRIMARY_DEVELOPER`、`roles.R3_PRIMARY_DEVELOPER.fallbacks.0`）返回 `CONFIG_FIELD_UNKNOWN`、退出码 2，并把 `state`/`validation` 置 `FAIL`、`authorization` 置 `NOT_AUTHORIZED`。已声明的叶子路径（如 `roles.R3.fallbacks.0.model`）继承最近声明祖先的 provenance，resolver 自有的字段报 `BUILTIN`。退出码与 `validate`/`show` 使用同一授权谓词：Profile 未授权时仍打印该字段的值（已脱敏）但退出 2，避免把逐字段查询误读为整体通过。已授权命令不提供该功能。文本模式按 §7 的扁平分栏输出 `explain.field/value/winner/shadowed`，不引入表格。

### 8.8 `doctor`

`doctor --profile` 已在 4A-3.4 接线，且仅在显式传入 `--profile` 时追加以下键：

```json
{"profile_binding":"DIAGNOSTIC_ONLY","effective_fingerprint":"…","authorization":"AUTHORIZED"}
```

`profile_binding` 取 `DIAGNOSTIC_ONLY`（Profile 解析成功，给出指纹）或 `UNRESOLVED`（请求了 Profile 但未能解析，此时不输出 `effective_fingerprint`）。显式请求 Profile 时，`authorization = NOT_AUTHORIZED` 使 doctor 退出码为 2——诊断结论不把未授权 Profile 当作健康。现有键与语义不变；`launch` 仍为 `BLOCKED`，`authentication` / `model_availability` / `native_plugin` 仍为 `UNVERIFIED`。

### 8.9 `gate` / `start` / `resume`

- 仅新增阻断码，不改变既有阻断码含义。
- 未选择 Profile 时，`blockers` 与现状逐字节相同（记录集结构非法/枚举失败时仅折叠追加 `PROFILE_NOT_AUTHORIZED`）。
- 选择 Profile 后允许新增：`PROFILE_UNBOUND`、`PROFILE_NOT_AUTHORIZED`、`PROFILE_OVERRIDE_NOT_ALLOWED`、`PROFILE_NOT_RESOLVED`、`OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION`。
- `gate --json` 信封保持不变；`effective_config` 作为**可选**对象字段追加（`fingerprint` 与 `authorization`）。

## 9. 审计与脱敏

- 所有新命令输出 `sources[].sha256`（原始字节）与信封 `fingerprint_input`（规范化输入），使生效配置可复现。
- 不输出文件内容、不输出凭据、不输出 Registry 之外的模型字符串。
- 未知角色或非法 Routing 继续不回显原始键（沿用现有策略）。
- 项目选择校验使用的 Profile 字节与后续解析共用同一个已检查对象（`checked_profile`），不会第二次打开文件；显式 `--profile` 与选择结果同名时同样复用缓存，异名时才按新名称读取。无缓存时重新读取的错误仍按 `PROFILE_UNKNOWN` / `PROFILE_PATH_INVALID` / 文档违规映射。
- CLI 覆盖解析失败只输出规范化路径与固定码，不回显原始角色名、原始值或未知键；Clap 文本模式命令行解析失败固定输出 `error: invalid command line`（不回显任何原始参数、路径或控制字节），`--json` 请求时输出 `{"state":"FAIL","error":"invalid command line"}`，两者退出码 2；`--help` / `--version` 保持正常输出与退出码 0。
- 已识别并进入 resolver 的值若违反强制约束（例如 `--role-effort reviewer=low` 的 `low`、越界参数）按既有契约保留在 `effective` 并以专用码上报；这与「不回显被拒绝的原始未知输入」是两条不同规则，不得混为一谈。
- 路径可以输出（运维需要），但不得输出 `HOME` 之外的运行时环境变量。配置解析只接受 `HOME` 与 `XDG_CONFIG_HOME` 两个环境输入；其余变量不参与解析，也不出现在输出中。
- 诊断输出不落盘，不建立审计日志或事件流；需要留证时由调用方重定向 stdout。

## 10. 兼容性

| 项 | 保证 |
|---|---|
| 现有命令名 | 不变 |
| 现有退出码 | 不变 |
| 现有 JSON 键 | 不变；只追加 |
| `--policy-dir` 边界 | 不变：`gate`/`start`/`resume` 拒绝 |
| 未配置 Profile | 解析结果等于当前 `v4.2-contract.toml` 绑定，`gate` 的 `blockers` 逐字节不变（唯一例外：授权记录集结构非法/枚举失败时折叠追加 `PROFILE_NOT_AUTHORIZED`，不含记录码） |
| CLI 覆盖指纹 | 覆盖结果必带 `origin=CLI_OVERRIDE`，指纹与等值文件不同，不能冒充授权配置 |
| 旧二进制（`5984036`）+ `schema = 2` | 退出码 2 的通用 JSON 错误（无 `error_code`），fail closed、不静默忽略 `[profiles]`；当前二进制接受 `schema = 2`，仅对其它整数 schema 报 `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED` |
| 文本输出 | 沿用扁平分栏；不引入表格对齐 |

## 11. 实现顺序与测试

| 步 | 内容 | 必需测试 |
|---|---|---|
| 1 | 约束集嵌入与指纹 | 跨语言向量、修改即变更指纹 |
| 2 | Profile 解析与 provenance | 未知字段、同层冲突、别名规范化 |
| 3 | `config validate` / `config explain` | 全部错误码正负例 |
| 4 | `profiles/roles/agents/models list` | 空目录、坏文件隔离、脱敏 |
| 5 | `doctor --profile` | 现有 doctor 测试不回归 |
| 6 | 授权命令拒绝覆盖 | `gate/start/resume` 三类覆盖拒绝 |
| 7 | 授权记录与 Runtime 绑定 | 已解析 Profile 但未绑定时追加 `PROFILE_UNBOUND`；未选择 Profile 时 blockers 不变（记录集结构非法/枚举失败仅追加折叠的 `PROFILE_NOT_AUTHORIZED`，不含记录码） |

所有测试使用隔离 fixture（临时 HOME、临时 XDG、临时策略目录），不得读取生产配置。4A-3.3 的实际测试位于 `tests/cli.rs`（计划中的 `tests/cli_config.rs` 等为拆分目标，不是当前文件名）。

## 12. 非目标

- 不提供 `config set` / 写配置命令；配置由用户编辑并纳入版本控制。
- 不提供跨主机配置同步。
- 不提供凭据、配额或预算管理命令。
- 不提供 `--model-id` 原始模型覆盖；模型只能用 Registry key。
- 不提供 shell 补全生成之外的隐式行为。
