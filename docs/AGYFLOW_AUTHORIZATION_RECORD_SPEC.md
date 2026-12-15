# Profile 授权记录规范（Batch 4A-4，设计冻结候选）

本文件定义 Profile 授权记录的**格式、判定谓词、生命周期与验证矩阵**，供独立复审与批准。本批次**不创建**任何授权记录，**不修改**授权入口，**不新增**二进制或数据库。AgyFlow 只校验记录，不签发记录。

状态：`DESIGNED / PENDING_APPROVAL`。本次修订补齐强制 validation 门、全局重复/歧义前置条件、单记录贡献规则、七码完整词表、优先级与 Runtime 兼容映射；批准前不得实现。

## 1. 问题与范围

当前（4A-3.4）授权谓词是：六个授权槽位的 `model`、回退 key 序列、强制 `effort`、`agent` 必须与 `ROUTING.yaml` 逐项相等。于是**任何**有意偏离 `ROUTING.yaml` 的 Profile 恒为 `NOT_AUTHORIZED`，即使它的绑定全部落在 Registry 已授权范围内。这使 Profile 只能复述策略，无法承载「本项目使用已授权的另一条路由」这类经过复审的偏离。

授权记录解决且只解决这件事：**为某个项目的某个 Profile 文档指纹，显式授权一个槽位集合可以偏离 `ROUTING.yaml` 的主模型等值要求**，同时不放松任何强制约束、不扩大 Registry 授权范围、不改变 Runtime 的所有权。

不在范围内：Runtime 契约变更（本批次）、数据库、签名与密钥管理、自动签发、Profile 迁移工具的实现。

## 2. 形态选择

| 方案 | 内容 | 优点 | 缺点 |
|---|---|---|---|
| A | `ROUTING.yaml` 升版，按槽位声明候选集合 | 单一策略文件 | 需要修改 Runtime 拥有的策略；授权与路由数据耦合；撤销要改策略版本，影响面大 |
| B | 新增独立 `authorizations/*.toml` | AgyFlow 不改策略；授权可独立增删；撤销是追加一行 | 多一个受信输入面，需要严格的目录与绑定规则 |

**建议冻结方案 B**。理由：R0–R1 明确 AgyFlow 不修改 OMA 策略；记录是 AgyFlow 侧的**校验输入**，其生命周期（到期、撤销）不应迫使策略版本升级。方案 B 的额外输入面由 §3–§6 的绑定与失败关闭规则约束。

## 3. 位置、信任边界与读取

| 项 | 规则 |
|---|---|
| 默认目录 | `$XDG_CONFIG_HOME/agyflow/authorizations/`（与 Profiles 同级，不随项目） |
| 覆盖 | 允许 `[authorizations] dir = "<绝对路径>"`（全局 schema 2 的 append-only 新段；默认即上表路径） |
| 自定义目录约束 | 必须是绝对路径，不含 `.`/`..`/前缀；从 `/` 逐分量 `O_DIRECTORY|O_NOFOLLOW` 打开，任何分量为符号链接或非常规目录均失败关闭 |
| 文件 | 目录内所有 `*.toml` 均为授权记录，**唯一例外**是固定名撤销文件 `revoked.toml`（不当作记录解析）；常规文件，≤ 16 KiB，UTF-8，无 BOM |
| 打开 | 默认目录先 `canonicalize($XDG_CONFIG_HOME)`（根可为符号链接），其下 `agyflow/`、`authorizations/` 用 `O_DIRECTORY|O_NOFOLLOW` 逐分量打开；文件用 `O_NOFOLLOW\|NONBLOCK\|CLOEXEC`、dirfd 相对打开；自定义目录从 `/` 逐分量 `O_NOFOLLOW` |
| 项目内记录 | 位于**当前项目工作树内**（规范化后路径落在 `project.root` 下）或配置目录本身位于工作树内的记录**一律不读取、不生效** → `AUTHORIZATION_RECORD_INVALID`；项目不能给自己授权 |
| 枚举内容 | 目录内所有 `*.toml` 都必须结构合法；任一文件结构非法、不可读、为符号链接/FIFO 或超过上限 → 全局 `AUTHORIZATION_RECORD_INVALID`，不是「无记录」 |
| 目录缺失 | 正确根下目录不存在视为「无记录」，不产生违规；根存在但 `agyflow/` 或 `authorizations/` 为错误类型/符号链接则是 `AUTHORIZATION_RECORD_INVALID` |
| 撤销文件 | 同目录 `revoked.toml`；不存在等价于无撤销条目；格式非法或同 `id` 重复撤销 → `AUTHORIZATION_RECORD_INVALID` |
| 写入 | AgyFlow **只读**；记录由维护者在复审后手工编写并提交 |

以下四个概念必须分开，任何文档、信封或审查结论不得混用：

| 概念 | 含义 | 本规范提供什么 |
|---|---|---|
| 指纹一致性 | 三个记录指纹与当前 Profile/策略/约束集指纹逐项相等 | Yes（§6） |
| 记录完整性 | 读取到的记录原始字节与信封回显的 `sha256` 在 TOCTOU 复核时一致 | 仅审计摘要；**没有签名** |
| 受信授权来源 | 记录只来自用户配置目录（或显式受信绝对目录），且不在项目工作树内 | Yes（§3） |
| Runtime 执行权限 | Worker 能否被派发、租约/会话/所有权是否成立 | **否**：`binding` 恒为 `NOT_BOUND`，`launch` 仍 `BLOCKED`，`gate` 仍 `DENY` |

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
| `id` | 是 | `[a-z0-9][a-z0-9-]{7,63}`；全目录唯一，撤销后不可复用 | 语法 → `AUTHORIZATION_RECORD_INVALID`；重复 → `AUTHORIZATION_RECORD_DUPLICATE` |
| `issuer` | 是 | 1–128 字符，`[A-Za-z0-9._:@-]`；仅审计标签 | `AUTHORIZATION_RECORD_INVALID` |
| `review_ref` | 是 | 7–64 位十六进制或 `[A-Za-z0-9._/-]{7,64}` | `AUTHORIZATION_RECORD_INVALID` |
| `issued_at` | 是 | RFC3339 UTC、秒精度、`Z` 结尾 | `AUTHORIZATION_RECORD_INVALID` |
| `not_before` | 是 | 同上；`≥ issued_at` | `AUTHORIZATION_RECORD_INVALID` |
| `expires_at` | 是 | 同上；`> not_before`；`≤ not_before + 90 天` | `AUTHORIZATION_RECORD_INVALID` |
| `project_id` | 是 | 64 位小写十六进制；**不接受通配符** | `AUTHORIZATION_RECORD_INVALID` |
| `worktree_id` | 否 | 1–64 字符，`[A-Za-z0-9._-]`；**缺省与出现语义显式区分**：缺省只在该项目内对所有工作树生效，绝不跨项目；出现时只精确匹配同一 `project_id` 下该 worktree，不匹配其他 worktree，也不产生隐式跨 worktree 授权 | `AUTHORIZATION_RECORD_INVALID` |
| `profile_fingerprint` | 是 | 64 位小写十六进制 | `AUTHORIZATION_RECORD_INVALID` |
| `policy_fingerprint` | 是 | 同上 | `AUTHORIZATION_RECORD_INVALID` |
| `constraints_fingerprint` | 是 | 同上 | `AUTHORIZATION_RECORD_INVALID` |
| `roles` | 是 | 非空数组，每项 ∈ 六个授权槽位；重复项 → `INVALID`；已知未授权槽位（如 `R9_FINAL_AUDITOR`）→ `INVALID` + `ROLE_NOT_AUTHORIZED`；未知槽位 → `INVALID` + `ROLE_UNKNOWN` | 见规则 |
| `reason` | 是 | 1–500 字符；禁止换行与控制字符；**不得含凭据** | `AUTHORIZATION_RECORD_INVALID` |

未知键、`[roles]`/`[profiles]` 等段、嵌套表一律 `AUTHORIZATION_RECORD_INVALID`，不回显原始键名。

**禁止自指**：记录内不得出现 `sha256`、`digest`、`fingerprint`（除三个已声明的语义指纹）、`signature` 等字段。记录的审计身份是**文件原始字节的 SHA-256**，由校验方在信封中回显，永不写回记录。因此不存在「记录包含自身摘要」的循环，也不需要新增指纹域。

## 5. 规范化与摘要

- 不做语义规范化，不做内容指纹。记录身份 = `sha256(原始字节)`，与 `sources[].sha256` 同一规则。
- 语义比较逐字段进行（§6），因此键顺序、注释、空白不影响判定，但改变字节摘要——摘要只用于审计与 TOCTOU 复核。
- 不新增 `agyflow/authorization-record/v1` 域分隔指纹；本批次**不冻结**新指纹域。

## 6. 判定谓词（全局前置条件 + 逐槽位，4A-4 冻结候选）

定义（`t` 为同一次命令读取的 UTC 时间，`R` 为目录内全部结构合法的记录）：

```text
binding_match(r, E) ⇔
    r.profile_fingerprint      == E.profile.fingerprint
  ∧ r.policy_fingerprint       == E.policy.fingerprint
  ∧ r.constraints_fingerprint  == E.constraints.fingerprint
  ∧ r.project_id               == project.id
  ∧ (r.worktree_id 缺省 ∨ r.worktree_id == project.worktree_id)

active(r, E, t) ⇔
    binding_match(r, E)
  ∧ r.id ∉ revocations
  ∧ t ≥ r.not_before − 60s
  ∧ t <  r.expires_at + 60s

cover(r, s, E, t) ⇔ active(r, E, t) ∧ s ∈ r.roles

binding_ok(s, E) ⇔
    keys(E.roles[s].fallbacks) == keys(ROUTING.roles[s].fallbacks)     # M4
  ∧ (s ∉ MANDATED ∨ E.roles[s].effort == MANDATED[s])                  # M2/E3
  ∧ E.roles[s].agent == MODEL_REGISTRY[E.roles[s].model].cli           # M5

record_set_ok(E) ⇔
    [目录枚举与读取成功，目录不在当前项目工作树内]
  ∧ [全部记录与 revoked.toml 结构合法]
  ∧ [全部记录 id 唯一]                                                 # 重复 → DUPLICATE

overlapping(R, E, t) ⇔
    ∃ r1 ≠ r2 ∈ R: active(r1, E, t) ∧ active(r2, E, t)
                    ∧ roles(r1) ∩ roles(r2) ≠ ∅
    # 不因某槽位主模型恰好等于 ROUTING.primary 而短路；重叠恒为 AMBIGUOUS

dev(E) ⇔ { s ∈ SIX_AUTHORIZED_SLOTS | E.roles[s].model ≠ ROUTING.roles[s].primary }

contributors(R, E, t) ⇔
    { r ∈ R | active(r, E, t) ∧ roles(r) ∩ dev(E) ≠ ∅ }

ambiguous(R, E, t) ⇔
    overlapping(R, E, t) ∨ |contributors(R, E, t)| > 1
    # 多记录授权被禁止：至多一条生效记录可以贡献到 AUTHORIZED

record_gate(R, E, t) ⇔ record_set_ok(E) ∧ ¬ambiguous(R, E, t)

slot_authorized(s, E, t) ⇔
    binding_ok(s, E)
  ∧ ( E.roles[s].model == ROUTING.roles[s].primary
      ∨ (∃! r ∈ R: cover(r, s, E, t)) )

E.authorization = AUTHORIZED ⇔
    validation(E) == PASS                # 强制全局门：不得为结构/HAPPY 失败绕过
  ∧ record_gate(R, E, t)                 # 记录集合法、无重复/歧义/多记录授权
  ∧ ∀ s ∈ SIX_AUTHORIZED_SLOTS: slot_authorized(s, E, t)
```

要点：

1. **validation 是全局前置条件**：任何 E1–E5 / M1–M10 / 文档 / 约束失败时，即使记录与指纹逐项匹配也必须 `NOT_AUTHORIZED`；记录不能把 `validation = FAIL` 的结果改写成授权。
2. **记录集是全局前置条件**：目录/文件结构错误、重复 `id`、重叠生效记录、需要多条记录才能覆盖偏离槽位，都在进入逐槽位判断前使整体 `NOT_AUTHORIZED`；不允许「先到先得」，也不允许基线匹配短路重叠歧义。
3. **至多一条生效记录贡献**：`contributors` 至多 1。信封只携带一条 `authorization_record`（`id` 与 `sha256`），因此禁止用两条不重叠记录分别授权不同槽位，否则单摘要无法绑定全部贡献记录。无任何槽位偏离时不产生贡献记录，信封不出现 `authorization_record`。
4. **逐槽位**替换，不是整体替换。记录只覆盖它列出的槽位；未列出的槽位主模型仍必须与 `ROUTING.yaml` 相等。
5. 记录只替换**主模型等值**（`model == ROUTING.primary`）。回退 key 序列（M4）、强制 effort（M2/E3）与 Agent/Registry CLI 等式（M5）在有无记录时都执行。因此记录不能借回退链、effort 或 Agent 偏离获得新路由。
6. 记录覆盖的槽位仍必须通过 E1–E5 与 M1–M10（§7）；主模型必须是 Registry 中 enabled、未被排除、且 `authorization_scope` 覆盖该槽位的 key。
7. 无生效记录、记录不匹配、记录过期、记录未生效或记录撤销 → 该槽位退回「主模型必须等于 `ROUTING.primary`」的基线路径；仍不成立则 `NOT_AUTHORIZED`，门禁折叠为既有 `PROFILE_NOT_AUTHORIZED`。诊断明细按 §11 单码优先级给出。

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
| 到期 | `t ≥ expires_at + 60s` 自动失效；不自动续期 |
| 撤销 | 在 `authorizations/revoked.toml` 追加 `{id, revoked_at, reason}`，或删除记录文件；两者等价 |
| 撤销的不可逆性 | 撤销条目不可删除；`id` 到期/撤销后不得复用，重新授权必须使用新 `id` |
| Profile 变更 | Profile 指纹变化 → 所有相关记录自动失效（必须重新复审并签发） |
| 策略/约束集变更 | 指纹变化 → 所有记录自动失效 |
| 项目迁移 | `project_id` 变化（重新 `init`）→ 记录失效 |
| 工作树 | 记录不含 `worktree_id` 时对该 `project_id` 下所有工作树生效；含则只精确匹配该工作树；不存在隐式跨项目或跨工作树授权 |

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
| 校验后被替换 | 信封回显记录原始字节的 `sha256`；Runtime 在事务内重新计算并比对，不一致即拒绝（契约 v2 要求） |
| 校验后到期 | Runtime 在事务内重新检查 `expires_at` 与 `not_before`（允许 60 s 时钟偏移），不信任 AgyFlow 的布尔结果 |
| 校验后撤销 | Runtime 事务内重新检查撤销列表/记录文件；缺失或新增撤销条目即拒绝 |
| 跨项目重放 | `project_id` + 显式 `worktree_id` 精确绑定；通配符被禁止；不同项目记录被忽略，不参与本项目的覆盖/歧义 |
| 跨策略重放 | `policy_fingerprint` + `constraints_fingerprint` 绑定 |
| 跨 Profile 版本重放 | `profile_fingerprint` 绑定 |
| 记录缓存 | 无进程内缓存；每条命令重新读取 |
| 项目自授权 | 工作树内的记录文件与工作树内的记录目录一律不读取并失败关闭 |
| 记录目录被替换 | 默认根 canonicalize 后其下逐分量 `O_NOFOLLOW`；自定义目录从 `/` 逐分量 `O_NOFOLLOW`；每文件 `O_NOFOLLOW` |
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

- 只在存在**唯一贡献记录**时出现；无记录或恒等 Profile 不对应贡献记录时键缺失（不写 `null`）。因为 §6 禁止多记录贡献，信封永远只绑定一条记录的 `sha256`。
- `binding` 仍恒为 `NOT_BOUND`：记录不创建 Runtime 绑定，`gate` 仍为 `DENY` 并追加 `PROFILE_UNBOUND`。
- `authorization` 是 `E` 的字段（Schema §7.3），因此**记录改变判定就必然改变 `effective_fingerprint`**：同一 Profile、同一策略，有记录时为 `AUTHORIZED`，无记录时为 `NOT_AUTHORIZED`，两者指纹不同。这是正确的绑定方向——指纹必须编码授权结论。
- 记录本身的 `id`/`sha256` **不进入** `E`：因此两条不同的生效记录只要产生相同判定（且都满足单记录贡献），指纹就相同；记录身份由信封 `authorization_record.sha256` 单独绑定，Runtime 必须比对它，不能只看指纹。这样既避免自指，也不会把可撤销文件内容混入配置指纹。
- 授权命令仍拒绝 `--role-model` / `--role-effort`；记录不能替代命令行覆盖禁令。
- 诊断命令的 `--dry-run` 闩锁不变。

## 11. 错误码（提议追加，需批准）

现有 §8.1 词表已冻结。以下**七个**稳定码为 append-only 追加，必须一次性完整加入 Schema §8.1；批准前不得在代码中出现：

| 优先级 | 码 | 触发 |
|---|---|---|
| 1 | `AUTHORIZATION_RECORD_INVALID` | 结构/语法/编码/大小/符号链接/目录枚举/撤销文件错误/记录位于项目工作树内/`roles` 含未授权或不认识槽位（同时附 `ROLE_NOT_AUTHORIZED` 或 `ROLE_UNKNOWN`） |
| 2 | `AUTHORIZATION_RECORD_DUPLICATE` | 两个记录文件声明同一 `id`（全目录重复） |
| 3 | `AUTHORIZATION_RECORD_AMBIGUOUS` | 两条以上生效记录重叠覆盖同一槽位，或需要两条以上生效记录共同覆盖偏离槽位（多记录授权） |
| 4 | `AUTHORIZATION_RECORD_REVOKED` | 与当前 `project_id` 相同的记录中，`id` 在撤销列表（时间与撤销状态优先于指纹/worktree 不匹配判定） |
| 5 | `AUTHORIZATION_RECORD_NOT_YET_VALID` | 与当前 `project_id` 相同的记录中，`t < not_before − 60s` |
| 6 | `AUTHORIZATION_RECORD_EXPIRED` | 与当前 `project_id` 相同的记录中，`t ≥ expires_at + 60s` |
| 7 | `AUTHORIZATION_RECORD_MISMATCH` | 与当前 `project_id` 相同的记录中，`profile_fingerprint`、`policy_fingerprint`、`constraints_fingerprint` 或 `worktree_id` 不匹配 |

判定规则（保证同一记录只有一个主码）：

1. 先执行目录/文件/记录结构校验（`INVALID`），再校验全目录 `id` 唯一（`DUPLICATE`），再执行全局 `overlapping`/`contributors`（`AMBIGUOUS`）。这些全局失败使整体 `NOT_AUTHORIZED`，与槽位是否恰好等于基线无关。
2. 对结构合法且 `project_id` 不匹配当前项目的记录：视为其他项目的记录，**忽略**（不产生 `MISMATCH`、不参与覆盖，也不参与本项目歧义判定）。
3. 对 `project_id` 匹配当前项目的记录，按上表优先级判定单条状态：先看是否撤销、是否未生效、是否过期，再判断 `worktree_id`/三个指纹是否匹配（`MISMATCH`）；绑定全部匹配且生命周期有效的记录才是 `active` 候选。时间和撤销状态优先于 `MISMATCH`，输出稳定。
4. `INVALID`/`DUPLICATE`/`AMBIGUOUS` 使整体 `NOT_AUTHORIZED`；`REVOKED`/`NOT_YET_VALID`/`EXPIRED`/`MISMATCH` 只使该记录不贡献覆盖，槽位退回基线路径，基线本身仍可授权其它未偏离槽位。`MISMATCH` 仅针对 `project_id` 匹配当前项目的记录；不同 `project_id` 的记录既不产生 `MISMATCH`，也不参与本项目覆盖或歧义判定（但结构非法与全目录 `id` 重复仍按全局规则失败关闭）。
5. 违规输出按「优先级 → 记录 `id` → 槽位」稳定排序；同一记录不在不同优先级重复登记。

**Runtime 兼容与映射（已核对，尚未实施）**：

- 七个 `AUTHORIZATION_RECORD_*` 是 **AgyFlow 诊断词表**，不是 Runtime 错误码；向 Runtime 契约 v1 的封闭 `error_codes` **不添加**这些码。批准后它们只追加到 Schema §8.1 AgyFlow 词表。
- AgyFlow 门禁词表仍封闭：被记录拒绝的槽位在 `gate.blockers[]` 中恒折叠为既有 `PROFILE_NOT_AUTHORIZED`；授权通过但 Runtime 未绑定时为 `PROFILE_UNBOUND`；明细只在 `config validate` / `config authorize show` 的 `violations[]` 中出现。
- 契约 v1 不消费 `authorization_record` 回显；Runtime 侧仍以 `RUNTIME_*` 阻断、`launch = BLOCKED`、`binding = NOT_BOUND` 表示。只有在批准的契约 v2 中，Runtime 事务内复核失败才映射到既有 v2 reason code：记录指纹/项目/worktree 不匹配 → `ROUTE_UNAUTHORIZED`；记录缺失/撤销/过期/未生效/歧义/重复/无效 → `ROUTE_UNAUTHORIZED`；回显的 `authorization_record.sha256` 与文件字节不一致或 `effective_config_fingerprint` 不一致 → `EFFECTIVE_CONFIG_MISMATCH`；worktree 绑定不一致 → `WORKTREE_CONFIG_MISMATCH`。对应 AgyFlow 门禁前缀仍为 `RUNTIME_*`，两者不得混用。Runtime v1 的兼容验证结论是：在 v2 生效前，记录码不会泄漏进门禁词表，Runtime 仍拒绝派发。

## 12. 跨语言黄金向量（计划）

实现时必须提供以下固定夹具，Rust 与 Python 校验器对同一输入必须给出**同一** `authorization`、**同一**贡献记录摘要（若有）与**同一**违规码集合（按 §11 优先级）：

| 向量 | 输入 | 期望 |
|---|---|---|
| `AUTH-GV-1` | 记录覆盖 R3/R4，主模型与 ROUTING 不同（回退链不变）且全部在 Registry 授权范围 | `authorization = AUTHORIZED`，`authorization_record.roles = [R3,R4]` |
| `AUTH-GV-2` | 同上记录，但 `expires_at` 已过 | `NOT_AUTHORIZED`，`AUTHORIZATION_RECORD_EXPIRED`，偏离槽位退回基线 |
| `AUTH-GV-3` | 记录覆盖 R0 且 Profile 的 R0 `agent = "opencode"`（且 validation FAIL） | `NOT_AUTHORIZED`，`CONTROLLER_EXCLUSIVITY_VIOLATION`（记录不放宽 M1，且 validation 是全局门） |
| `AUTH-GV-4` | 记录 `roles` 含 `R9_FINAL_AUDITOR` | 整体 `NOT_AUTHORIZED`，`AUTHORIZATION_RECORD_INVALID` + `ROLE_NOT_AUTHORIZED` |
| `AUTH-GV-5` | 两条生效记录重叠覆盖 R3（另一组为两条不重叠记录分别授权 R3/R4） | 两者均 `AUTHORIZATION_RECORD_AMBIGUOUS`，整体 `NOT_AUTHORIZED`，无 `authorization_record` |
| `AUTH-GV-6` | 记录字节在校验后被改动（模拟 TOCTOU） | 信封 `sha256` 与文件不一致，Runtime 侧拒绝（契约 v2 用例，标记 BLOCKED） |

这些向量的 TOML 夹具与期望 JSON 在实现批次加入 `tests/`，并同步 `docs/VALIDATION_EVIDENCE.md`。

## 13. 实施计划（批准后）

| 步骤 | 内容 | 前置 |
|---|---|---|
| 1 | 批准 §11 的七个追加码并更新 Schema §8.1 | 本文件复审通过 |
| 2 | `src/authorization.rs`：目录解析、dirfd 读取、结构/重复校验、撤销列表、诊断优先级 | 步骤 1 |
| 3 | 谓词改造：validation 全局门 + `record_gate` + `slot_authorized`，信封追加唯一贡献记录 `authorization_record` | 步骤 2 |
| 4 | 单元/集成/黄金向量测试（含 Python 校验器） | 步骤 3 |
| 5 | Slurm 完整验证 + 独立复审 `ACCEPT*` | 步骤 4 |
| 6 | 实际记录创建与授权入口变更 | **另行批准**（本批次不做） |
| 7 | Runtime 契约 v2 消费（回显 + 事务内复核） | 4B，需 `allow_oma_patch` 与契约 v2 批准 |

## 14. 已决项与待批准项

### 14.1 已冻结（不再作为未决问题）

1. 记录目录不得位于当前项目工作树内；项目级路径**不允许**，位于工作树内的目录或记录一律 `AUTHORIZATION_RECORD_INVALID`。只保留用户级默认目录与显式受信绝对目录两种形态（实现批次评审其配置细节）。
2. 有效期上限 90 天与 `expires_at > not_before` 规则冻结；是否需要更严格的复审节奏流程约束可在运营层追加，不改变判定谓词。
3. 记录 `roles` 允许是实际偏离槽位的超集；只有实际偏离且被记录覆盖的槽位需要贡献记录，且全局仍受「至多一条生效记录贡献」约束。
4. v1 **不允许**记录替换回退链：M4 要求与 `ROUTING.yaml` 逐项相等；任何放宽需要另行安全论证与规范修订。
5. `revoked.toml` 固定在记录目录内，不随策略目录迁移；策略目录变化通过 `policy_fingerprint` 使旧记录失效。

### 14.2 待批准/实现批次决定

1. 是否实现 `config authorize show --id` 子命令；当前设计只要求信封回显唯一贡献记录，不承诺独立查询命令。
2. 方案 B 与 §11 七个追加错误码的批准；未批准前不得实现或写入代码。
3. 用户级自定义绝对目录 `[authorizations] dir` 是否在首个实现批次启用（默认目录必须实现）。
