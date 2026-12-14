# AgyFlow 可配置角色路由架构

状态：`DESIGN_FROZEN_4A`（设计与契约冻结，未实现）。

本文件冻结 Batch 4A 的架构决策。它描述 AgyFlow 如何在不修改 Rust 源码、不重新编译的前提下，为不同项目选择承担各开发角色的 Coding Agent 与模型；同时明确哪些约束不可配置、哪些职责必须留给 OMA Runtime。实现前必须通过 [配置 Schema](AGYFLOW_PROFILE_SCHEMA_SPEC.md)、[CLI 覆盖契约](AGYFLOW_CLI_OVERRIDE_CONTRACT.md)、[Runtime 兼容性](AGYFLOW_RUNTIME_CONFIGURATION_COMPATIBILITY.md) 与 [验证矩阵](AGYFLOW_ROLE_ROUTING_VALIDATION_MATRIX.md)。

本文件不授予 OMA 源码修改、活动策略迁移、生产部署、二进制安装或远程推送权限。冻结期间不修改 `~/.config/ai-collaboration-v4/`，不改变 `gate` / `start` / `resume` 的现有输出与退出码。

## 1. 目标与非目标

目标：

- 角色与 Coding Agent、Provider、Model、reasoning effort 彻底解耦，配置驱动，不改源码。
- 任意数量的命名 Profile，一个项目选择一个 Profile。
- 配置解析结果（Effective Configuration）可确定性重算、可审计、可按指纹绑定。
- 所有配置在成为可执行路由前，先通过完整的 Policy Conformance Validation。
- 与现有 V4.2 角色标识、OMA Runtime 语义、配额与预算归属保持单一权威。

非目标（明确禁止）：

- 不建立第二套调度 Runtime，不复制 dispatch、task state、quota、budget、lease。
- 不建立与 V4.2 角色语义冲突的第二套角色系统。
- 不允许 Profile 或 CLI 覆盖放松不可配置的安全约束。
- 不允许伪造模型 ID、未验证 Agent 参数或未注册 Provider。
- 不允许隐式启动第二个 Controller，或为 Controller 配置回退模型。
- 不允许配置文件携带凭据、令牌或任意环境变量插值。

## 2. 现状审计：哪些部分已经数据驱动

| 层 | 现状 | 位置 | 可配置性 |
|---|---|---|---|
| 全局 CLI 配置 | TOML，`schema = 1`，`deny_unknown_fields` | `src/config.rs` | 仅 policy/runtime 目录、三个 CLI 绝对路径、期望策略指纹 |
| 角色→模型契约 | 编译期 `include_str!` 的 TOML，九个角色条目 | `config/v4.2-contract.toml`、`src/policy.rs:11` | 改角色结构必须改代码并重编译 |
| 角色结构 | Rust 结构体字段固定为 controller/complex_developer/routine_developer/developer_fallbacks/architect/reviewer/reviewer_fallback/scientific_analyst | `src/policy.rs:13-30` | 新增角色必须改代码 |
| 授权角色集合 | `ROUTING.yaml` 必须恰好六个角色、四个复杂度层级 | `src/policy.rs:228-302` | 授权文档固定 |
| 模型数据 | 运行时读取权威 `MODEL_REGISTRY.yaml` | `src/policy.rs:81-91` | 数据驱动 |
| 角色别名 | 硬编码别名表 | `src/gate.rs:61-76` | 改别名必须改代码 |
| Runtime 路由 | Rust 不持有；Runtime 内部为代码常量 | OMA `src/oma/routes.py` | AgyFlow 不可见、不可写 |

结论：

1. 模型、Provider、凭据、配额已经是数据驱动，但**角色结构、别名与回退形状是编译期常量**。
2. `ROUTING.yaml` 目前同时承担「角色授权」与「具体模型绑定」两个职责，这正是需要拆分的边界。
3. 现有 `--policy-dir` 覆盖只服务诊断，不能成为可执行路由来源；Profile 必须延续同一原则。

## 3. 七个配置维度

每个维度只有一个属主。跨维度的值通过稳定标识引用，不复制。

| 维度 | 属主 | 存储 | 可变性 | 校验入口 |
|---|---|---|---|---|
| Role Registry | AgyFlow（内置约束集） | 编译期 `constraints/v4.2-constraints.toml` + 运行时 `ROUTING.yaml` | 增删角色需代码评审 + 策略修订 | `policy` / `roles list` |
| Coding Agent Registry | AgyFlow（内置，只读） | 编译期静态表 + CLI 探针证据 | 新增 Agent 需代码评审 | `agents list` / `doctor` |
| Provider Registry | 派生自 `MODEL_REGISTRY.yaml` + 排除规则 | 权威 Registry | 跟随 Registry | `models list` / `config validate` |
| Model Registry | OMA 权威策略目录 | `MODEL_REGISTRY.yaml` | 跟随活动策略 | `policy` / `models list` |
| Execution Parameters | AgyFlow 定义上限，Runtime 执行 | 内置默认 + Profile + 项目 | Profile/项目在上下限内选择 | `config validate` |
| Project Profile | 项目仓库 | `.agyflow/profile.toml`（仅选择与上限） | 项目维护者 | `config validate` |
| Ordered Fallback Chain | 由 Profile 给出顺序，授权由策略给出 | Profile `fallbacks` 数组 | 顺序与成员受角色类别限制 | `config validate` |

关键边界：

- **AgyFlow 拥有选择权，策略拥有授权权。** Profile 只能在 Registry 中已启用且已获授权的 Registry key 之间选择。
- **AgyFlow 不拥有执行权。** 任何 Profile 都不会被 AgyFlow 直接用于启动进程或派发任务。
- Provider 不是独立可写注册表，避免出现第三份模型/Provider 权威。

## 4. 分层与优先级

优先级从高到低，逐字段合并：

```text
1. Mandatory Policy Constraints   （不可覆盖，违反即失败）
2. CLI Overrides                  （仅诊断命令；授权命令拒绝）
3. Project Configuration          （按全局开关受限）
4. Selected Profile               （项目或全局默认选择）
5. Global Defaults                （$XDG_CONFIG_HOME/agyflow/config.toml）
6. Built-in Defaults              （编译期表）
```

合并规则：

1. **逐字段覆盖，不整文档替换。** 高优先级只覆盖它显式声明的字段，其余字段继续向下解析。
2. **不静默钳制。** 高优先级值若违反 Mandatory Constraint，返回 `*_CONSTRAINT_CONFLICT` 并列出冲突双方，绝不自动改写成合法值。
3. **同层冲突即失败。** 同一字段被同优先级的两个来源声明，返回 `CONFIG_SOURCE_CONFLICT`。
4. **未知字段即失败。** `deny_unknown_fields` 语义扩展至全部配置文档；不接受拼写纠错、大小写折叠或类型强转。
5. **无隐式来源。** 不做环境变量插值、不做通配符、v1 不支持 `include`/`extends`（避免隐式优先级与环）。
6. **确定性。** 文档排序、映射键排序、整数表示、摘要分帧规则见 Schema 规格；同一输入必须得到同一指纹。
7. **来源可追溯。** 每个生效字段记录「获胜来源」与「被遮蔽来源」，`config explain` 必须能逐字段复现。

`CLI Overrides` 位于第 2 层，但**授权命令完全不接受覆盖**：`gate` / `start` / `resume` 拒绝 `--role-model`、`--role-effort`，并且只接受与解析结果一致的 `--profile`。理由见 [CLI 覆盖契约](AGYFLOW_CLI_OVERRIDE_CONTRACT.md#3-授权命令与诊断命令)。

## 5. 配置来源解析

| 来源 | 路径 | 必需性 | 约束 |
|---|---|---|---|
| 全局配置 | `$XDG_CONFIG_HOME/agyflow/config.toml`（回退 `agy-collab/config.toml`） | 可选 | 绝对路径；≤1 MiB；非符号链接；schema 版本受支持 |
| Profile 目录 | `$XDG_CONFIG_HOME/agyflow/profiles/` | 可选 | 目录本身不得为符号链接；文件名为 `<name>.toml` |
| Profile | `.../profiles/<name>.toml` | 选择时必需 | UTF-8、≤64 KiB、无 BOM、非符号链接、名称仅 `[a-z0-9][a-z0-9._-]{0,63}` |
| 项目选择 | `<worktree>/.agyflow/profile.toml` | 可选 | 只能选择已存在的 Profile 并声明期望指纹 |
| 权威策略 | 由 `Config.policy_dir` 决定 | 必需 | 现有四文件语义不变 |

路径与文件安全沿用现有 `config::read_text`（`O_NOFOLLOW`、`O_CLOEXEC`、大小上限、拒绝非常规文件）。项目选择文件位于已初始化的工作树内，读取时不得跟随符号链接，也不得逃逸工作树。

## 6. Effective Configuration

Effective Configuration 是唯一可执行的解析结果，结构固定为：

```text
effective = {
  schema, version,
  profile        : { name, fingerprint } | null,
  policy         : { version, fingerprint },
  constraints    : { version, fingerprint },
  roles          : { <ROLE_SLOT>: RoleBinding },
  defaults       : { timeout_s, max_attempts, max_repair_rounds, concurrency },
  authorization  : AUTHORIZED | NOT_AUTHORIZED | UNVERIFIED,
  provenance     : { <field-path>: { winner, shadowed[] } },
  fingerprint    : <64 hex>
}
```

`RoleBinding` 包含 `agent`、`provider`、`model`（Registry key）、`effort`、`timeout_s`、`max_attempts`、`max_repair_rounds`、`concurrency`、`required_capabilities`、`fallbacks[]`、`binding_source`。

指纹算法（冻结）：

```text
profile_fingerprint  = sha256(file_bytes)
effective_fingerprint = sha256("agyflow/effective-config/v1\0" || canonical_json(effective_without_fingerprint))
```

`canonical_json` 规则：键按字节序升序；无缩进、无多余空白；仅整数（禁止浮点）；UTF-8；缺失值省略而非 `null`；数组保持声明顺序。分帧方式与现有 `policy` 指纹一致，避免长度歧义。

生效指纹必须同时覆盖：Profile 指纹、策略指纹、约束集指纹、最终角色绑定与执行参数。任何一项变化都必须改变 `effective_fingerprint`。

## 7. 授权模型：Profile 不是新的授权来源

这是本架构最重要的安全决定。

```text
ROUTING.yaml（活动策略）           = 角色授权
Profile（项目/全局配置）            = 在授权集合内选择具体绑定
Effective Configuration            = 选择结果 + 来源证明
Runtime                            = 执行与最终裁判
```

因此：

1. Profile 的 `roles.<ROLE>.model` 必须指向 Registry 中已启用、且 `authorization_scope` 覆盖该角色槽位的 key。
2. Profile 的 `agent`、`provider`、`effort` 必须与 Registry 条目及角色约束一致；Profile 不能创造新条目。
3. 当 Profile 的绑定与活动 `ROUTING.yaml` 的默认绑定不一致时，Profile 只有在存在显式 Profile 授权记录时才可进入 `AUTHORIZED`；否则有效配置为 `NOT_AUTHORIZED`。
4. v4.2 尚无 Profile 授权记录格式。因此**当前阶段任何偏离 `ROUTING.yaml` 的 Profile 都必须停在 `NOT_AUTHORIZED`**。该状态是实现期的事实，不是临时缺陷。
5. 授权记录的未来形态（二选一，需在实现前冻结其一）：
   - `ROUTING.yaml` 升版，增加按逻辑槽位声明的候选集合；
   - 新增独立 `PROFILE_AUTHORIZATION.yaml`，绑定 Profile 指纹、策略指纹与允许的角色槽位集合。

两种形态都要求：AgyFlow 只校验，不签发；变更需要独立复审与迁移授权。

## 8. 与 OMA Runtime 的职责边界

| 能力 | AgyFlow | OMA Runtime |
|---|---|---|
| 读取与合并配置 | 是 | 否 |
| Effective Configuration 与指纹 | 是 | 只消费、必须回显 |
| 角色/模型/能力/合规校验 | 是 | 事务内复核（未来） |
| 结构化诊断与审计 | 是 | 记录 dispatch 证据 |
| 任务状态机、dispatch、重试 | 否 | 是 |
| 配额池、冷却、预算 | 否 | 是 |
| 并发与限流 | 仅声明上限 | 最终执行 |
| 租约、fencing、会话绑定 | 否 | 是 |

AgyFlow 不新开数据库、不写 Runtime 状态、不启动 Worker。Profile 只产生**声明**，Runtime 保留**否决权**。

Runtime 消费 Profile 的前置条件（当前全部未满足）：

- 契约 v2 定义 `effective_config_fingerprint` 与逐角色绑定回显；
- Runtime 从 Effective Configuration 构造路由，而不是从 `src/oma/routes.py` 常量；
- `conformance_report` 对每个角色报告 `MATCH` / `DRIFT`；
- 以上变更通过独立复审并获得 `allow_oma_patch` 授权。

在此之前，Profile 只能是诊断对象。`config validate` 的 `PASS` 不等于派发授权。

## 9. 不可配置的安全约束（Mandatory Constraints）

以下约束由内置约束集强制，任何 Profile、项目配置或 CLI 覆盖都无法放松。

| ID | 约束 | 失败码 | 依据 |
|---|---|---|---|
| M1 | 唯一 Controller：`R0_CONTROLLER` 的 Agent 必须为 `agy`，恰好一个，无回退 | `CONTROLLER_EXCLUSIVITY_VIOLATION` | V4.2 §1 |
| M2 | Architect 必须显式 `effort = high` | `EFFORT_CONSTRAINT_CONFLICT` | V4.2 §2 |
| M3 | Reviewer 必须与 Developer 主绑定在 Agent 或模型家族上分离；回退必须为非 GPT 家族 | `REVIEWER_NOT_INDEPENDENT`、`REVIEWER_FALLBACK_MUST_BE_NON_GPT` | V4.2 §4 |
| M4 | Developer 回退链最多两级，顺序为 primary → quota_fallback → secondary_quota_fallback；次级回退仅允许 `deepseek/deepseek-flash`，其预算由策略记录（Profile 不能声明货币预算） | `FALLBACK_CHAIN_TOO_LONG`、`FALLBACK_UNAUTHORIZED` | V4.2 §2 |
| M5 | 模型必须 enabled、未被排除、ID 安全、`authorization_scope` 覆盖角色槽位 | `MODEL_DISABLED`、`MODEL_EXCLUDED`、`MODEL_ID_UNSAFE`、`MODEL_NOT_AUTHORIZED_FOR_ROLE` | V4.2 §3 |
| M6 | 排除 Provider 不得出现：cursor、`*-free`、opencode-go、omo、pi、非 flash DeepSeek | `PROVIDER_EXCLUDED` | V4.2 §5 |
| M7 | Controller 无回退；Scientific Analyst 无升级路径 | `CONTROLLER_FALLBACK_FORBIDDEN`、`ESCALATION_FORBIDDEN` | V4.2 §1、§2 |
| M8 | attempt/repair/并发上限只能收紧不能放宽 | `BUDGET_EXCEEDS_CEILING`、`CONCURRENCY_EXCEEDS_CEILING` | Runtime 执行策略 |
| M9 | 角色最低能力必须为 `VERIFIED`，未验证能力不能满足下限 | `CAPABILITY_UNVERIFIED`、`CAPABILITY_MISSING` | 本架构 §10 |
| M10 | 授权命令不接受覆盖；Effective Configuration 必须绑定策略与约束集指纹 | `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION`、`PROFILE_UNBOUND` | R2-B 门禁 |

约束集本身是版本化数据（`constraints/v4.2-constraints.toml`），编译期嵌入并计算指纹；修改约束集等同策略变更，必须独立复审。

## 10. 能力检查

角色声明最低能力，Agent 声明已验证能力，模型声明可提供的执行参数。三者取交集。

| 能力 | 含义 | 证据来源 |
|---|---|---|
| `model_call` | 能接受模型 ID 并返回结构化结果 | CLI 版本探针 + 已记录 smoke |
| `read_only` | 可只读执行 | 现有路由 `permissions` |
| `worktree_write` | 可在工作树写 | 现有路由 `permissions` |
| `effort_control` | 暴露 reasoning effort 控制 | Codex 已验证；OpenCode/GLM 为 `UNVERIFIED` |
| `session_ref` | 能提供可绑定的原生会话引用 | 未验证 |
| `tool_permissions` | 权限链可强制 | 未验证 |

规则：

- `effort_control` 未验证时，Profile 不得为该角色声明显式 effort；声明即 `EFFORT_UNSUPPORTED`。
- `session_ref` / `tool_permissions` 当前为 `UNVERIFIED`，依赖它们的角色只能保持 `BLOCKED`。
- 能力状态只有 `VERIFIED` / `DECLARED` / `UNVERIFIED` 三态；`DECLARED` 不能满足最低能力下限。

## 11. 失败语义

| 情形 | 结果 |
|---|---|
| Profile 不存在或 schema 非法 | `FAIL`，退出码 2 |
| 未知角色/字段/Agent/Provider/模型 | `FAIL`，退出码 2，不回显原始未知键 |
| 覆盖与约束冲突 | `FAIL`，退出码 2，列出冲突字段与双方来源 |
| 所有回退候选不可用 | `DENY` 或暂停，**不得**切换到未授权付费模型 |
| Runtime 未绑定 Effective Configuration | `NOT_BOUND`，`gate` 保持 `DENY` |
| 诊断命令 PASS | 仅表示结构合规，不表示可派发 |

结构化错误只包含：稳定错误码、字段路径、角色槽位、来源种类、摘要后的值（如需）。原始未知键、令牌、凭据、完整模型输出一律不回显。

## 12. 向后兼容

- `config.toml` 的 `schema = 1` 行为不变；新增能力通过 `schema = 2` 的可选段引入，未知字段仍然拒绝。
- 不重命名现有命令与 JSON 键；新命令为纯增量。
- 未选择 Profile 时，解析结果必须与当前 `config/v4.2-contract.toml` 的绑定完全一致，`gate` 输出不得变化。
- `ROUTING.yaml`、`MODEL_REGISTRY.yaml`、`POLICY_V4.md`、`RUNTIME_BINDING.yaml` 四文件指纹语义不变。
- 现有 `--policy-dir` 诊断覆盖继续被授权命令拒绝；Profile 覆盖遵循同一规则。

## 13. 实施阶段与验收

| 阶段 | 内容 | 前置 | 验收 |
|---|---|---|---|
| 4A-1（本阶段） | 架构、Schema、CLI、兼容性、验证矩阵冻结 | 无 | 五份文档通过只读复审；无代码/配置改动 |
| 4A-2 | 约束集与 Registry 解析器外置；`constraints` 指纹 | 4A-1 复审 | 单元测试覆盖全部 M1–M10；现有 CLI 输出不变 |
| 4A-3 | Profile 解析、合并、provenance、`config validate/explain` | 4A-2 | 负例矩阵 100% 覆盖；无 Runtime 调用 |
| 4A-4 | Profile 授权记录格式冻结（二选一）与迁移工具 | 4A-3 | 授权记录与策略指纹双向绑定测试 |
| 4B | Runtime 契约 v2 与配置消费纵切片 | `allow_oma_patch` 或维护方分支 | 真实只读 `conformance_report` 回显指纹；`gate` 仍因缺少租约/会话 `DENY` |
| 4C | 原子 ownership/session 与 `start`/`resume` | 4B 通过 | 端到端隔离测试 + 独立复审 |

每阶段都必须经 Slurm 完整验证（fmt、Clippy、单元/CLI/Python 测试、release、smoke），并更新 [验证记录](VALIDATION_EVIDENCE.md)。

## 14. 未决问题

1. Profile 授权记录采用 `ROUTING.yaml` 升版还是独立文件，需要一次专门决策；两者都改变活动策略语义。
2. 项目级模型选择是否默认开启。当前设计默认关闭（项目只能选择全局允许的 Profile）。
3. Runtime 是否接受「按任务传入 Effective Configuration」还是「启动时加载一次」；后者需要重启语义与租约交接。
4. Reviewer 独立性的任务级判定仍归 Runtime `verify.py`；Profile 只能保证角色级分离。
5. OpenCode 是否暴露 effort 控制尚无证据；在获得证据前不得为其声明显式 effort。

以上问题未解决前，实现不得跨过 4A-3。
