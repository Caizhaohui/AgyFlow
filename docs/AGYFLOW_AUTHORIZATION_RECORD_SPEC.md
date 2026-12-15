# Profile 授权记录规范（Batch 4A-4，设计冻结候选）

本文件定义 Profile 授权记录的**格式、判定谓词、生命周期与验证矩阵**，供独立复审与批准。本批次**不创建**任何授权记录，**不修改**授权入口，**不新增**二进制或数据库。AgyFlow 只校验记录，不签发记录。

状态：`DESIGNED / PENDING_APPROVAL`。

## 1. 问题与范围

当前（4A-3.4）授权谓词是：六个授权槽位的 `model`、回退 key 序列、强制 `effort`、`agent` 必须与 `ROUTING.yaml` 逐项相等。于是**任何**有意偏离 `ROUTING.yaml` 的 Profile 恒为 `NOT_AUTHORIZED`，即使它的绑定全部落在 Registry 已授权范围内。这使 Profile 只能复述策略，无法承载「本项目使用已授权的另一条路由」这类经过复审的偏离。

授权记录解决且只解决这件事：**为某个项目的某个 Profile 文档指纹，显式授权一组槽位可以偏离 `ROUTING.yaml` 的等值要求**，同时不放松任何强制约束、不扩大 Registry 授权范围、不改变 Runtime 的所有权。

不在范围内：Runtime 契约变更、数据库、签名与密钥管理、自动签发、Profile 迁移工具的实现。

## 2. 形态选择

| 方案 | 内容 | 优点 | 缺点 |
|---|---|---|---|
| A | `ROUTING.yaml` 升版，按槽位声明候选集合 | 单一策略文件 | 需要修改 Runtime 拥有的策略；授权与路由数据耦合；撤销要改策略版本，影响面大 |
| B | 新增独立 `authorizations/*.toml` | AgyFlow 不改策略；授权可独立增删；撤销是追加一行 | 多一个受信输入面，需要严格的目录与绑定规则 |

**建议冻结方案 B**。理由：R0–R1 明确 AgyFlow 不修改 OMA 策略；记录是 AgyFlow 侧的**校验输入**，其生命周期（到期、撤销）不应迫使策略版本升级。方案 B 的额外输入面由 §3–§6 的绑定与失败关闭规则约束。

## 3. 位置、信任边界与读取

| 项 | 规则 |
|---|---|
| 目录 | `$XDG_CONFIG_HOME/agyflow/authorizations/`（与 Profiles 同级，不随项目） |
| 覆盖 | 允许 `[profiles]` 之外的新段 `[authorizations] dir = "<绝对路径>"`（schema 2，追加式；默认即上表路径） |
| 文件 | `*.toml`，常规文件，≤ 16 KiB，UTF-8，无 BOM |
| 打开 | 目录 `O_NOFOLLOW`，文件 `O_NOFOLLOW\|NONBLOCK\|CLOEXEC`，dirfd 相对打开 |
| 项目内记录 | 位于项目工作树内的记录**一律不生效**（项目不能给自己授权） |
| 枚举失败 | 目录不可读或含符号链接 → `AUTHORIZATION_RECORD_INVALID`，不是「无记录」 |
| 目录缺失 | 视为「无记录」，不产生违规 |
| 写入 | AgyFlow **只读**；记录由维护者在复审后手工编写并提交 |

信任边界（必须写明）：记录**没有**密码学签名。对用户配置目录有写权限的主体等价于拥有授权能力；记录提供的价值是**显式、可复审、可撤销、有期限**，不是防篡改。密钥与签名超出 R0–R1 范围。

## 4. 记录格式

```toml
schema = "agyflow.profile-authorization"
version = 1

id = "auth-2026-12-standard-r3r4"
issuer = "maintainer:caizhh"
review_ref = "3f2b1c9"                 # 独立复审提交；只作审计标签
issued_at = "2026-12-15T00:00:00Z"
not_before = "2026-12-15T00:00:00Z"
expires_at = "2027-03-15T00:00:00Z"    # 必填，≤ 90 天
project_id = "65adb1be5ed473321d199f8608c3460d6935cb247f0d7ee5084e9c5d2a2700d0"
worktree_id = "wt-01"                  # 可选；缺省表示该项目所有工作树
profile_fingerprint = "<64 hex>"       # Profile 文档指纹
policy_fingerprint = "16b73f3e…"       # 活动 V4.2 策略指纹
constraints_fingerprint = "948fcf23…"  # 约束集指纹
roles = ["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"]
reason = "本项目需使用已授权的 GLM 主路由，保持评审独立性不变"
```

### 4.1 字段规则

| 字段 | 必填 | 规则 | 失败码 |
|---|---|---|---|
| `schema` | 是 | 恒为 `agyflow.profile-authorization` | `AUTHORIZATION_RECORD_INVALID` |
| `version` | 是 | 恒为 `1`（未知版本不忽略） | `AUTHORIZATION_RECORD_INVALID` |
| `id` | 是 | `[a-z0-9][a-z0-9-]{7,63}`；全目录唯一 | 语法 → `INVALID`；重复 → `DUPLICATE` |
| `issuer` | 是 | 1–128 字符，`[A-Za-z0-9._:@-]`；仅审计标签 | `INVALID` |
| `review_ref` | 是 | 7–64 位十六进制或 `[A-Za-z0-9._/-]{7,64}` | `INVALID` |
| `issued_at` | 是 | RFC3339 UTC、秒精度、`Z` 结尾 | `INVALID` |
| `not_before` | 是 | 同上；`≥ issued_at` | `INVALID` |
| `expires_at` | 是 | 同上；`> not_before`；`≤ not_before + 90 天` | `INVALID` |
| `project_id` | 是 | 64 位小写十六进制；**不接受通配符** | `INVALID` |
| `worktree_id` | 否 | 1–64 字符，`[A-Za-z0-9._-]` | `INVALID` |
| `profile_fingerprint` | 是 | 64 位小写十六进制 | `INVALID` |
| `policy_fingerprint` | 是 | 同上 | `INVALID` |
| `constraints_fingerprint` | 是 | 同上 | `INVALID` |
| `roles` | 是 | 非空数组，每项 ∈ 六个授权槽位；重复项 → `INVALID` | `INVALID` / `ROLE_NOT_AUTHORIZED` |
| `reason` | 是 | 1–500 字符；禁止换行与控制字符；**不得含凭据** | `INVALID` |

未知键、`[roles]`/`[profiles]` 等段、嵌套表一律 `AUTHORIZATION_RECORD_INVALID`，不回显原始键名。

**禁止自指**：记录内不得出现 `sha256`、`digest`、`fingerprint`（除三个已声明的语义指纹）、`signature` 等字段。记录的审计身份是**文件原始字节的 SHA-256**，由校验方在信封中回显，永不写回记录。因此不存在「记录包含自身摘要」的循环，也不需要新增指纹域。

## 5. 规范化与摘要

- 不做语义规范化，不做内容指纹。记录身份 = `sha256(原始字节)`，与 `sources[].sha256` 同一规则。
- 语义比较逐字段进行（§6），因此键顺序、注释、空白不影响判定，但改变字节摘要——摘要只用于审计与 TOCTOU 复核。
- 不新增 `agyflow/authorization-record/v1` 域分隔指纹；本批次**不冻结**新指纹域。

## 6. 判定谓词（逐槽位，4A-4 冻结候选）

```text
covered(r, s, E) ⇔
    r.profile_fingerprint      == E.profile.fingerprint
  ∧ r.policy_fingerprint       == E.policy.fingerprint
  ∧ r.constraints_fingerprint  == E.constraints.fingerprint
  ∧ r.project_id               == project.id
  ∧ (r.worktree_id 缺省 ∨ r.worktree_id == project.worktree_id)
  ∧ s ∈ r.roles

valid(r, t) ⇔
    t ≥ r.not_before − 60s
  ∧ t <  r.expires_at + 60s
  ∧ r.id ∉ revocations

binding_ok(s, E) ⇔
    keys(E.roles[s].fallbacks) == keys(ROUTING.roles[s].fallbacks)     # M4
  ∧ (s ∉ MANDATED ∨ E.roles[s].effort == MANDATED[s])                  # M2/E3
  ∧ E.roles[s].agent == MODEL_REGISTRY[E.roles[s].model].cli           # M5

slot_authorized(s, E) ⇔ binding_ok(s, E)
                     ∧ ( E.roles[s].model == ROUTING.roles[s].primary
                         ∨ (∃! r ∈ records: covered(r, s, E) ∧ valid(r, now)) )

E.authorization = AUTHORIZED ⇔ ∀ s ∈ SIX_AUTHORIZED_SLOTS: slot_authorized(s, E)
```

要点：

1. **逐槽位**替换，不是整体替换。记录只覆盖它列出的槽位；其余槽位的主模型仍必须与 `ROUTING.yaml` 相等。
2. 记录只替换**主模型等值**（`model == ROUTING.primary`）。回退 key 序列（M4）、强制 effort（M2/E3）与 Agent/Registry CLI 等式（M5）在有无记录时都执行。因此记录不能借回退链、effort 或 Agent 偏离获得新路由。
3. 记录覆盖的槽位仍必须通过 E1–E5 与 M1–M10（§7）；主模型必须是 Registry 中 enabled、未被排除、且 `authorization_scope` 覆盖该槽位的 key。
3. 多个记录同时覆盖同一槽位（同 project/profile/policy/constraints 且都 `valid`）→ `AUTHORIZATION_RECORD_AMBIGUOUS`，整体 `NOT_AUTHORIZED`。不做「先到先得」。
4. 无记录、记录不匹配、记录过期、记录撤销 → 该槽位退回 `route_ok`；仍不成立则 `NOT_AUTHORIZED`（既有 `PROFILE_NOT_AUTHORIZED`）。

## 7. 记录不可放宽的约束

| 约束 | 是否可被记录放宽 | 说明 |
|---|---|---|
| M1 Controller 唯一且为 `agy`、无回退 | 否 | 记录覆盖 R0 时 `agent` 仍必须是 `agy`，回退仍必须为空 |
| M2 Architect 强制 `effort = high` | 否 | 与 `EFFORT_CONSTRAINT_CONFLICT` 一致 |
| M3 Reviewer/Developer 独立性、回退非 GPT | 否 | 逐槽位重新求值 |
| M4 Developer 回退链形态 | 否 | 回退 key 序列仍必须与 ROUTING 逐项相等；记录只替换主模型等值 |
| M5 enabled / 未排除 / ID 安全 / scope 覆盖 | 否 | 记录不能把未授权 key 变成已授权 |
| M6 排除 Provider | 否 | 唯一来源仍是 Registry |
| M7 Controller 无回退、Scientist 无升级 | 否 | — |
| M8 执行参数上限 | 否 | 参数本就不参与授权等值 |
| M9 能力下限 | 否 | — |
| M10 授权命令不接受覆盖 | 否 | 记录不能替代 `--role-*` 禁令 |

一句话：记录只替换 **主模型的 `ROUTING` 等值**，不替换回退/effort/Agent 等值，也不替换 Registry 授权层与强制约束层。

## 8. 生命周期与撤销

| 事件 | 语义 |
|---|---|
| 新增 | 提交新记录文件，需独立复审（`review_ref` 指向复审提交） |
| 到期 | `expires_at` 之后自动失效；不自动续期 |
| 撤销 | 在 `authorizations/revoked.toml` 追加 `{id, revoked_at, reason}`，或删除记录文件；两者等价 |
| 撤销的不可逆性 | 撤销条目不可删除；重新授权必须使用新 `id` |
| Profile 变更 | Profile 指纹变化 → 所有相关记录自动失效（必须重新复审并签发） |
| 策略/约束集变更 | 指纹变化 → 所有记录自动失效 |
| 项目迁移 | `project_id` 变化（重新 `init`）→ 记录失效 |
| 工作树 | 记录不含 `worktree_id` 时对该项目所有工作树生效；含则精确匹配 |

`revoked.toml` 的格式：

```toml
schema = "agyflow.authorization-revocations"
version = 1

[[revoked]]
id = "auth-2026-12-standard-r3r4"
revoked_at = "2027-01-10T00:00:00Z"
reason = "复审发现绑定与预期不符"
```

同一 `id` 出现多次撤销条目 → `AUTHORIZATION_RECORD_INVALID`（不接受冲突记录）。

## 9. TOCTOU 与重放

| 风险 | 缓解 |
|---|---|
| 校验后被替换 | 信封回显记录的 `sha256`；Runtime 在事务内重新计算并比对，不一致即拒绝（契约 v2 要求） |
| 校验后到期 | Runtime 在事务内重新检查 `expires_at`（允许 60 s 时钟偏移），不信任 AgyFlow 的布尔结果 |
| 跨项目重放 | `project_id` + 可选 `worktree_id` 精确绑定；通配符被禁止 |
| 跨策略重放 | `policy_fingerprint` + `constraints_fingerprint` 绑定 |
| 跨 Profile 版本重放 | `profile_fingerprint` 绑定 |
| 记录缓存 | 无进程内缓存；每条命令重新读取 |
| 项目自授权 | 工作树内的记录文件一律不生效 |
| 记录目录被替换 | 目录 `O_NOFOLLOW` + 每文件 `O_NOFOLLOW` |
| 记录内容泄漏 | 信封只回显 `id`、`sha256`、`expires_at`、`roles`；`issuer`/`review_ref`/`reason` 只在 `config authorize show` 中回显，且 `reason` 做敏感词过滤 |

跨机器重放（同一策略、同一 Profile、同一 `project_id`）在设计上**无法**阻止，因为记录没有签名；这属于 §3 已声明的信任边界，不是实现缺陷。

## 10. 信封与命令面（计划，未实现）

```json
{
  "authorization": "AUTHORIZED",
  "authorization_record": {
    "id": "auth-2026-12-standard-r3r4",
    "sha256": "…",
    "expires_at": "2027-03-15T00:00:00Z",
    "roles": ["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"]
  }
}
```

- 只在存在生效记录时出现；无记录时键缺失（不写 `null`）。
- `binding` 仍恒为 `NOT_BOUND`：记录不创建 Runtime 绑定，`gate` 仍为 `DENY` 并追加 `PROFILE_UNBOUND`。
- `authorization` 是 `E` 的字段（Schema §7.3），因此**记录改变判定就必然改变 `effective_fingerprint`**：同一 Profile、同一策略，有记录时为 `AUTHORIZED`，无记录时为 `NOT_AUTHORIZED`，两者指纹不同。这是正确的绑定方向——指纹必须编码授权结论。
- 记录本身的 `id`/`sha256` **不进入** `E`：因此两条不同的生效记录只要产生相同判定，指纹就相同；记录身份由信封 `authorization_record.sha256` 单独绑定，Runtime 必须比对它，不能只看指纹。这样既避免自指，也不会把可撤销文件内容混入配置指纹。
- 授权命令仍拒绝 `--role-model` / `--role-effort`；记录不能替代命令行覆盖禁令。
- 诊断命令的 `--dry-run` 闩锁不变。

## 11. 错误码（提议追加，需批准）

现有 §8.1 词表已冻结。以下六个码为**追加**（append-only），在批准前不得实现：

| 码 | 触发 |
|---|---|
| `AUTHORIZATION_RECORD_INVALID` | 结构/语法/大小/符号链接/目录错误/工作树内记录 |
| `AUTHORIZATION_RECORD_EXPIRED` | `expires_at` 已过 |
| `AUTHORIZATION_RECORD_NOT_YET_VALID` | `not_before` 未到 |
| `AUTHORIZATION_RECORD_MISMATCH` | 任一指纹、`project_id` 或 `worktree_id` 不匹配 |
| `AUTHORIZATION_RECORD_REVOKED` | `id` 在撤销列表中 |
| `AUTHORIZATION_RECORD_DUPLICATE` / `AUTHORIZATION_RECORD_AMBIGUOUS` | 重复 `id` / 多记录覆盖同一槽位 |

被记录拒绝的槽位在 `gate` 中仍折叠为既有 `PROFILE_NOT_AUTHORIZED`（门禁词表封闭），明细只在 `config validate` 的 `violations[]` 中出现。

## 12. 跨语言黄金向量（计划）

实现时必须提供以下固定夹具，Rust 与 Python 校验器对同一输入必须给出**同一** `authorization` 与**同一**违规码集合：

| 向量 | 输入 | 期望 |
|---|---|---|
| `AUTH-GV-1` | 记录覆盖 R3/R4，主模型与 ROUTING 不同（回退链不变）且全部在 Registry 授权范围 | `authorization = AUTHORIZED`，`authorization_record.roles = [R3,R4]` |
| `AUTH-GV-2` | 同上记录，但 `expires_at` 已过 | `NOT_AUTHORIZED`，`AUTHORIZATION_RECORD_EXPIRED`，槽位退回 `route_ok` |
| `AUTH-GV-3` | 记录覆盖 R0 且 Profile 的 R0 `agent = "opencode"` | `NOT_AUTHORIZED`，`CONTROLLER_EXCLUSIVITY_VIOLATION`（记录不放宽 M1） |
| `AUTH-GV-4` | 记录 `roles` 含 `R9_FINAL_AUDITOR` | 记录无效，`AUTHORIZATION_RECORD_INVALID` + `ROLE_NOT_AUTHORIZED` |
| `AUTH-GV-5` | 同一槽位两条生效记录 | `AUTHORIZATION_RECORD_AMBIGUOUS`，整体 `NOT_AUTHORIZED` |
| `AUTH-GV-6` | 记录字节在校验后被改动（模拟 TOCTOU） | 信封 `sha256` 与文件不一致，Runtime 侧拒绝（契约 v2 用例） |

这些向量的 TOML 夹具与期望 JSON 在实现批次加入 `tests/`，并同步 `docs/VALIDATION_EVIDENCE.md`。

## 13. 实施计划（批准后）

| 步骤 | 内容 | 前置 |
|---|---|---|
| 1 | 批准 §11 的六个追加码并更新 Schema §8.1 | 本文件复审通过 |
| 2 | `src/authorization.rs`：目录解析、dirfd 读取、结构校验、撤销列表 | 步骤 1 |
| 3 | 谓词改造：`route_ok` + `slot_authorized`，信封追加 `authorization_record` | 步骤 2 |
| 4 | 单元/集成/黄金向量测试 | 步骤 3 |
| 5 | Slurm 完整验证 + 独立复审 `ACCEPT*` | 步骤 4 |
| 6 | 实际记录创建与授权入口变更 | **另行批准**（本批次不做） |
| 7 | Runtime 契约 v2 消费（回显 + 事务内复核） | 4B，需 `allow_oma_patch` |

## 14. 未决问题

1. `[authorizations] dir` 是否应允许项目级路径（当前设计：项目内记录一律不生效）。
2. 90 天上限是否合适；是否需要「有效期与复审节奏」的强制关联。
3. 记录覆盖的槽位是否应要求与 Profile 实际偏离的槽位**恰好**相等（当前允许超集）。
6. v1 是否应允许记录替换回退链（当前**不允许**：M4 要求与 ROUTING 逐项相等）。允许会扩大可利用面，需要单独的安全论证。
4. 是否需要 `config authorize show --id` 子命令；当前只计划信封回显。
5. `revoked.toml` 是否应随策略目录迁移，还是保持在用户配置目录。
