# Profile 授权记录规范（Batch 4A-4，设计冻结候选）

本文件定义 Profile 授权记录的**格式、判定谓词、生命周期与验证矩阵**，供独立复审与批准。本批次**不创建**任何授权记录，**不修改**授权入口，**不新增**二进制或数据库。AgyFlow 只校验记录，不签发记录。

状态：`APPROVED / IMPLEMENTED_AgyFlow_SIDE`（AgyFlow 侧 §13 步骤 1–5 已实现，首轮至第十一轮复审发现均已修复，最终由 Slurm `3562991`/`00bd7af` 验证；第十二轮复审 ACCEPT（应用户指示由 Qwen4 Max 于本对话执行、替代额度耗尽的 GPT-6.2，非独立 Codex CLI；0 P1/0 P2/0 阻断 P3，代码无改动），4A-4 实现复审闭合；Runtime v2 消费、生产记录创建与授权入口变更仍 BLOCKED/禁止。原批准记录：第二十二轮独立 Codex CLI 复审（`6c61003`/`7633e3e`/Slurm `3558666`）判 `ACCEPT`：0 个 P1、0 个 P2、0 个开放 P3，第二十一轮 P3 闭合；批准方案 B、§11 七个追加诊断码与 §13 步骤 1–5 实现，生产激活与记录创建仍禁止；第三至第二十一轮独立复审均为 `AMEND_REQUIRED` 后已修订；第十七轮复审（`225f727`）判 `AMEND_REQUIRED`（0 个 P1、2 个 P2 + 0 个 P3：第十六轮 P2(1) 与 P3 闭合，P2(2)/P2(3) 部分闭合），修订提交 `61d9e2f`；第十八轮复审（`61d9e2f`）判 `AMEND_REQUIRED`（0 个 P1、1 个 P2 + 1 个 P3：第十七轮 P2(2) 闭合，P2(1) 部分闭合），修订提交 `80d4cd3`；第十九轮复审（`80d4cd3`）判 `AMEND_REQUIRED`（0 个 P1、1 个 P2 + 1 个 P3：第十八轮 P2/P3 部分闭合），修订提交 `9d5bb1f`；第二十轮复审（`9d5bb1f`）判 `AMEND_REQUIRED`（0 个 P1、0 个 P2 + 1 个 P3：第十九轮 P2 与剩余第十八轮 P2 闭合，第十九轮 P3 部分闭合——两处台账仍称第十九轮待审），修订提交 `fe2bdfc`；第二十一轮复审（`fe2bdfc`）判 `AMEND_REQUIRED`（0 个 P1、0 个 P2 + 1 个 P3：上述两处指正已落地，但 role-routing 第十九轮裁决行仍称待第二十轮复审、第二十轮修复摘要仍称第十九轮修订待第二十轮复审、roadmap 缺前轮闭合状态，本轮统一改记第二十轮复审完成并在 roadmap 补闭合状态与矩阵链接）；逐轮计数、发现与修复记录见 [绑定验证矩阵](AGYFLOW_AUTHORIZATION_BINDING_VALIDATION_MATRIX.md) 与 [验证证据](VALIDATION_EVIDENCE.md)）。本规范已补齐最终有效绑定上的 M1–M10 强制 validation 门、全局重复/歧义前置条件、单记录贡献规则、共享 `worktree_id` 派生、七码完整词表、单码优先级、Runtime v2 单次一致快照与全记录集复核、派发目录同步锁/快照代贯穿至提交、唯一 reason 映射、归一化指纹 `F(E_rec, A_req)` 的优先级 1 防掩盖规则、仅工作树不匹配的优先级 2 候选定义与请求/绑定工作树不一致的独立优先级 2 条件，以及唯一贡献记录的存在性/`id`/`sha256` 绑定、强制共享密封挂载域（递归私有传播属性校验）、单路径 inode 文件系统拓扑与 bind-mount/跨挂载视图/取锁后挂载注入/域外传播注入反转锁序失败关闭；已批准实现（§13 步骤 1–5），不创建生产记录、不改授权入口。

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
| 自定义目录约束 | 必须是绝对路径，按原始路径字节在任何文件系统 I/O 前拒绝 `.`/`..` 分量（包括中间/尾部 `.` 与缺失分量之后才出现的 `..`）；从 `/` 逐分量 `O_DIRECTORY|O_NOFOLLOW` 打开，任何分量为符号链接或非常规目录均失败关闭 |
| 文件 | 目录内所有 `*.toml` 均为授权记录，**唯一例外**是固定名撤销文件 `revoked.toml`（不当作记录解析）；常规文件，≤ 16 KiB，UTF-8，无 BOM |
| 打开 | 默认目录先 `canonicalize($XDG_CONFIG_HOME)`（根可为符号链接）得到规范目标；该规范目标在单次命令/派发事务内**固定（pinned）**，之后不再重新解析 `$XDG_CONFIG_HOME` 别名（见 §9.1.1）；`$XDG_CONFIG_HOME` 别名符号链接本体及其解析路径中**不在固定规范目标路径上**的父目录/符号链接不额外纳入锁/复核链（若某别名父目录同时是固定规范路径的祖先，则已作为规范路径祖先被锁与复核），此固定语义不声称检测别名重指向（见 B40）；其下 `agyflow/`、`authorizations/` 用 `O_DIRECTORY|O_NOFOLLOW` 逐分量打开；文件用 `O_NOFOLLOW\|NONBLOCK\|CLOEXEC`、dirfd 相对打开；自定义目录从 `/` 逐分量 `O_NOFOLLOW` |
| 拓扑与挂载域约束 | 参与锁协议的目录路径必须同时满足：(1) 所有参与者（Runtime 与全部协作写入方）运行在同一**强制共享挂载域**中：同一挂载命名空间身份（`/proc/self/ns/mnt` 的 nsfs `(st_dev,st_ino)` 或等效内核身份）与同一有效根（打开的 `/` 的 `(st_dev,st_ino,mount_id)`，无 chroot/`pivot_root` 差异）；该域由可信部署/启动上下文固定并在进程创建时提供域描述符，不得来自授权记录、Profile、项目文件或工作树；所有参与者不得在事务中进入其他挂载/用户命名空间或改变根；(2) 该挂载域必须专用、**递归私有**且密封：可信启动/部署上下文在接纳任何参与者之前必须将整个挂载树递归设为 private（如 `mount_setattr(..., AT_RECURSIVE)` 清除全部 shared/slave 传播；挂载表不得存在任何 `shared:`/`master:`/`propagate_from:` 传播关系，仅允许 private 或 unbindable），参与者及其后代在域生命周期内无 `CAP_SYS_ADMIN`/`CAP_SYS_CHROOT`、启用 `no_new_privs`，由 seccomp/LSM/能力丢弃与命名空间限制禁止 `mount`/`umount2`/`move_mount`/`open_tree`/`fsmount`/`mount_setattr`/`pivot_root`/`chroot`/`setns` 及带 `CLONE_NEWNS`/`CLONE_NEWUSER` 的命名空间创建，域内不得有未受同一密封约束的进程；参与者须在首次阻塞取锁前、每次重试/最终复核核对自身挂载命名空间身份、有效根身份、整棵挂载树递归私有传播元数据（`/proc/self/mountinfo` 的 `shared:`/`master:`/`propagate_from:` 或 `statmount` 等效字段）及密封限制与可信域描述符一致（描述符不可用、传播元数据不可读或存在任意传播关系、密封校验失败或不一致即失败关闭，不得凭本地 `mountinfo` 看似一致推断共享视图或递归私有）；需要创建缺失路径分量的写入方必须在创建/发布任何新路径分量之前完成并成功通过该最终复核，不得先创建目录再复核，因此挂载拓扑从域创建到全部锁释放保持不变；(3) 在该强制共享挂载域内满足**单路径 inode 拓扑**：每个被锁目录 inode 只由一个规范绝对路径可达，禁止目录 bind mount、同一超级块重复挂载或子树挂载造成别名；Runtime 与写入方首次阻塞取锁前及每次重试/最终复核用 `statx` mount ID 与 `/proc/self/mountinfo` 校验沿路径每个已存在目录挂载项 `root == /`、任何超级块 `major:minor` 不得多个挂载项、同一次计划/路径不得重复 `(st_dev,st_ino,mount_id)`。任一校验失败、不可读或与 `G_snap`/域描述符不一致失败关闭（Runtime `ROUTE_UNAUTHORIZED`，写入方不执行变更）。该目录拓扑校验只证明被锁目录 inode 的单一路径与锁序，不宣称普通文件无硬链接别名或底层 backing path 无别名；含 overlay/union 多 backing、FUSE 或远程等无法经 `mountinfo`/`statx` 证明稳定单一路径与挂载身份的锁路径挂载一律失败关闭，不得降级为仅路径检查（见 §9.1.1 与 B38(d3)） |
| 崩溃原子发布前置条件 | 缺失目标路径分量的隐藏暂存树发布及记录落盘所在文件系统/挂载必须由受信部署描述符声明并可验证满足：(a) 单次原子不覆盖目录 `renameat2` 具有崩溃原子性——进程崩溃、重启或掉电后目标目录项只能为发布前完整旧状态或发布后完整新树（整套缺失目录链、本轮记录/撤销文件及其全部父目录项一起可见），绝无部分目录、部分文件或旧新混合状态；(b) 暂存树各文件/目录先 `fsync` 且发布后 `fsync(P)` 具备所需持久化/目录项顺序语义，已确认完成 `fsync(P)` 持久化的发布在重启后必须保持完整新树；发布 rename 已生效但 `fsync(P)` 未完成或未持久化前崩溃时，重启后允许为完整旧状态或完整新树，不得部分目标路径；未完成的发布重启后仍只能为完整旧状态或完整新树；(c) 不依赖可能分裂/延迟部分可见的用户态、网络、overlay/union 或不可证明后端。该语义只能来自受信部署描述符/受信存储能力确认，不得从记录、Profile、项目文件或工作树推导；无法建立或验证该前置条件（包括不支持原子不覆盖 rename、无法证明崩溃原子性/fsync 顺序、挂载/后端类型不可证明）时一律提前失败关闭，不创建暂存或目标目录、不发布、不隐式 ALLOW（Runtime 为 `ROUTE_UNAUTHORIZED`）。该完整性是受信存储前置条件与崩溃夹具的**受信预期状态断言**：夹具持有发布前完整旧状态与预期的完整新树/记录集并核对崩溃重启后的实际存储，目标绝不为部分树；Runtime 没有可信预期状态，不得仅凭尾目录缺失（如存活 `agyflow/` 而 `authorizations/` 缺失，外观与合法单级缺失相同）推断部分/混合发布状态，其失败关闭仅针对可观察违规（I/O 错误、前置条件无法证明或明确报告被违反、类型/符号链接/域/密封/拓扑/不可读/非法记录等，见 B39）。 |
| 项目内记录 | 位于**当前项目工作树内**（规范化后路径落在 `project.root` 下）或配置目录本身位于工作树内的记录**一律不读取、不生效** → `AUTHORIZATION_RECORD_INVALID`；项目不能给自己授权 |
| 枚举内容 | 目录内所有 `*.toml` 都必须结构合法；任一文件结构非法、不可读、为符号链接/FIFO 或超过上限 → 全局 `AUTHORIZATION_RECORD_INVALID`，不是「无记录」 |
| 目录缺失 | 正确根下目录不存在视为「无记录」，不产生违规，并按 §9.1.1 从固定锁定根 `/` 到授权目录路径上全部已存在目录持有共享锁并取同步空快照；缺失的中间目录（如默认 `$XDG_CONFIG_HOME/agyflow/`）同理；已存在分量是错误类型/符号链接则失败关闭（AgyFlow 校验 `AUTHORIZATION_RECORD_INVALID`，Runtime 按优先级 3 `ROUTE_UNAUTHORIZED`） |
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
worktree_id = "4c1b0e6a4c1b0e6a4c1b0e6a4c1b0e6a4c1b0e6a4c1b0e6a4c1b0e6a4c1b0e6a"  # 可选；按 §4.2 派生；缺省表示该项目所有工作树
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
| `id` | 是 | `[a-z0-9][a-z0-9-]{7,63}`；不得呈凭据形态（复用 §4.1 令牌前缀检测）；全目录唯一，撤销后不可复用；非法或凭据形态 `id` 的诊断路径一律 `authorization_record.[REDACTED_ID]` | 语法 → `AUTHORIZATION_RECORD_INVALID`；重复 → `AUTHORIZATION_RECORD_DUPLICATE` |
| `issuer` | 是 | 1–128 字符，`[A-Za-z0-9._:@-]`；仅审计标签 | `AUTHORIZATION_RECORD_INVALID` |
| `review_ref` | 是 | 7–64 位十六进制或 `[A-Za-z0-9._/-]{7,64}` | `AUTHORIZATION_RECORD_INVALID` |
| `issued_at` | 是 | RFC3339 UTC、秒精度、`Z` 结尾 | `AUTHORIZATION_RECORD_INVALID` |
| `not_before` | 是 | 同上；`≥ issued_at` | `AUTHORIZATION_RECORD_INVALID` |
| `expires_at` | 是 | 同上；`> not_before`；`≤ not_before + 90 天` | `AUTHORIZATION_RECORD_INVALID` |
| `project_id` | 是 | 64 位小写十六进制；**不接受通配符** | `AUTHORIZATION_RECORD_INVALID` |
| `worktree_id` | 否 | 64 位小写十六进制，值为 §4.2 的共享派生值；**缺省与出现语义显式区分**：缺省只在该项目内对所有工作树生效，绝不跨项目；出现时只精确匹配同一 `project_id` 下该 worktree，不匹配其他 worktree，也不产生隐式跨 worktree 授权；语法不符或不是派生形态 → `INVALID`，语法合法但与当前工作树派生值不同 → `MISMATCH` | `AUTHORIZATION_RECORD_INVALID` / `AUTHORIZATION_RECORD_MISMATCH` |
| `profile_fingerprint` | 是 | 64 位小写十六进制 | `AUTHORIZATION_RECORD_INVALID` |
| `policy_fingerprint` | 是 | 同上 | `AUTHORIZATION_RECORD_INVALID` |
| `constraints_fingerprint` | 是 | 同上 | `AUTHORIZATION_RECORD_INVALID` |
| `roles` | 是 | 非空数组，每项 ∈ 六个授权槽位；重复项 → `INVALID`；已知未授权槽位（如 `R9_FINAL_AUDITOR`）→ `INVALID` + `ROLE_NOT_AUTHORIZED`；未知槽位 → `INVALID` + `ROLE_UNKNOWN` | 见规则 |
| `reason` | 是 | 1–500 字符；禁止换行与控制字符；**不得含凭据** | `AUTHORIZATION_RECORD_INVALID` |

未知键、`[roles]`/`[profiles]` 等段、嵌套表一律 `AUTHORIZATION_RECORD_INVALID`，不回显原始键名。

**禁止自指**：记录内不得出现 `sha256`、`digest`、`fingerprint`（除三个已声明的语义指纹）、`signature` 等字段。记录的审计身份是**文件原始字节的 SHA-256**，由校验方在信封中回显，永不写回记录。因此不存在「记录包含自身摘要」的循环，也不需要新增指纹域。

### 4.2 `worktree_id` 的共享派生（AgyFlow 与 Runtime v2 必须逐字节一致）

`worktree_id` 不是任意标签，而是由规范工作树根目录派生的项目内工作树身份：

```text
worktree_id = lowercase_hex(
    SHA-256(
        "agy-collab/worktree/v1\0"
        || raw_bytes(canonical_worktree_root)
    )
)
```

- `canonical_worktree_root` 是工作树顶层根目录的规范绝对路径（realpath、解析符号链接、无尾部 `/`，根目录 `/` 本身保留为单字节 `/`）；路径字节按宿主文件系统字节序列编码（Unix 上为 `OsStr` 原始字节，不添加 NUL 或换行）。
- AgyFlow 侧：`Project.root` 已经是 `git rev-parse --show-toplevel` 后的 canonical 路径（非 Git 目录使用 canonical 目录），直接对其字节做上述域分隔哈希；同一工作树的任意子目录得到同一 `worktree_id`，同一 `project_id` 下的 linked worktree 因根路径不同得到不同 `worktree_id`。
- Runtime v2 侧：在派发事务内对请求的 `worktree` 先执行等价 realpath 规范化，再对同一域分隔字节串做 SHA-256；不得用目录 basename、`git-common-dir` 或未经解析的请求字符串代替。`worktree` 不可规范化、缺失或不是绝对路径时失败关闭，不推导猜测值。
- 该值仅是工作树身份标签，不是记录内容指纹，也不改变 §5 的摘要规则。

## 5. 规范化与摘要

- 不做语义规范化，不做内容指纹。记录身份 = `sha256(原始字节)`，与 `sources[].sha256` 同一规则。
- 语义比较逐字段进行（§6），因此键顺序、注释、空白不影响判定，但改变字节摘要——摘要只用于审计与 TOCTOU 复核。
- 不新增 `agyflow/authorization-record/v1` 域分隔指纹；本批次**不冻结**新指纹域。

## 6. 判定谓词（全局前置条件 + 逐槽位，4A-4 冻结候选）

定义（`t` 为同一次命令读取的 UTC 时间，`R` 为目录内全部结构合法的记录）：

```text
validation(E) = PASS ⇔
    [文档/schema/Registry/约束集检查全部通过]
  ∧ [E1–E5 在最终 E.roles 上全部通过]
  ∧ [M1–M10 在最终 E.roles 上全部通过（含记录覆盖后的主模型绑定）]
    # 特别注意：M3 的 Reviewer/Developer 独立性、M1 Controller 独占、
    # M2 强制 effort、M4 回退链、M5 Registry 授权、M6 Provider 排除等
    # 都针对最终有效 E 重新求值，绝不沿用 ROUTING 原始路由的旧结论。

binding_match_core(r, E) ⇔
    r.profile_fingerprint      == E.profile.fingerprint
  ∧ r.policy_fingerprint       == E.policy.fingerprint
  ∧ r.constraints_fingerprint  == E.constraints.fingerprint
  ∧ r.project_id               == project.id
    # 不含 worktree_id 谓词；用于 §9.1 优先级 2 识别「仅工作树不匹配」

worktree_match(r, E) ⇔
    (r.worktree_id 缺省 ∨ r.worktree_id == project.worktree_id)

binding_match(r, E) ⇔ binding_match_core(r, E) ∧ worktree_match(r, E)

active(r, E, t) ⇔
    binding_match(r, E)
  ∧ r.id ∉ revocations
  ∧ t ≥ r.not_before − 60s
  ∧ t <  r.expires_at + 60s

active_candidate(r, E, t) ⇔
    binding_match_core(r, E)
  ∧ r.id ∉ revocations
  ∧ t ≥ r.not_before − 60s
  ∧ t <  r.expires_at + 60s
    # 仅用于 §9.1 优先级 2 分类：先识别候选贡献，再应用 worktree 谓词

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

contributors_candidate(R, E, t) ⇔
    { r ∈ R | active_candidate(r, E, t) ∧ roles(r) ∩ dev(E) ≠ ∅ }
    # 仅用于 §9.1 优先级 2；正常 gate 仍使用 contributors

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

1. **validation 是最终有效绑定上的全局前置条件**：判定前先把 Profile/覆盖解析为最终候选 `E`，对其 `E.roles` 完整执行文档、E1–E5 与 M1–M10；任何失败时，即使记录与指纹逐项匹配也必须 `NOT_AUTHORIZED`。记录只替换主模型等值要求，不能把 `validation = FAIL` 改写成授权；若最终绑定违反独立性、Controller 独占、effort、回退链、Registry 授权或 Provider 排除，记录无权修复。
2. **记录集是全局前置条件**：目录/文件结构错误、重复 `id`、重叠生效记录、需要多条记录才能覆盖偏离槽位，都在进入逐槽位判断前使整体 `NOT_AUTHORIZED`；不允许「先到先得」，也不允许基线匹配短路重叠歧义。`record_gate` 与 `validation(E)` 在逐槽位判断之前求值，即使全部槽位都等于 `ROUTING.primary` 也必须执行。
3. **至多一条生效记录贡献**：`contributors` 至多 1。信封只携带一条 `authorization_record`（`id` 与 `sha256`），因此禁止用两条不重叠记录分别授权不同槽位，否则单摘要无法绑定全部贡献记录。无任何槽位偏离时不产生贡献记录，信封不出现 `authorization_record`；但 Runtime v2 仍必须复核完整记录集（见 §9.1），不能因信封无摘要而跳过全局结构/重复/歧义检查。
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
| 撤销 | 在 `authorizations/revoked.toml` 追加 `{id, revoked_at, reason}`；记录文件仍存在且 `project_id` 匹配时诊断 `AUTHORIZATION_RECORD_REVOKED`，槽位退回基线 |
| 删除 | 删除记录文件后该记录不再属于 `R`：覆盖丢失、槽位退回基线，但因没有可识别记录，**不产生** `AUTHORIZATION_RECORD_REVOKED`（授权效果与撤销相同，诊断不同） |
| 撤销的不可逆性 | 撤销条目不可删除；`id` 到期/撤销后不得复用，重新授权必须使用新 `id`。`revoked.toml` 中指向不存在记录文件的条目保持惰性审计/禁复用作用，不产生记录违规码 |
| Profile 变更 | Profile 指纹变化 → 所有相关记录自动失效（必须重新复审并签发） |
| 策略/约束集变更 | 指纹变化 → 所有记录自动失效 |
| 项目迁移 | `project_id` 变化（重新 `init`）→ 记录失效 |
| 工作树 | 记录不含 `worktree_id` 时对该 `project_id` 下所有工作树生效；含则只精确匹配 §4.2 派生的同一工作树；不存在隐式跨项目或跨工作树授权 |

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
| 校验后撤销 | Runtime 在派发事务内对从固定锁定根 `/` 到授权目录路径上全部已存在目录持有共享锁及快照代直到提交（§9.1.1）；写入方以目录 inode 独占锁原子变更文件，以目标目录项当前存在父目录 inode 独占锁同步目录本身的创建/替换/删除（自 `/` 向下按序取锁）；在快照代复核 `G_now` 前可观察到的撤销/记录/目录有效结构或字节变动即回滚并完整重试，符号链接/错误类型/锁或路径核验失败、持续不稳定则 `ROUTE_UNAUTHORIZED`；绕过协作锁的写入属于 §3 信任边界内的等价授权能力，不作内核级不可变承诺 |
| 跨项目重放 | `project_id` + 显式 `worktree_id` 精确绑定；通配符被禁止；不同项目记录被忽略，不参与本项目的覆盖/歧义 |
| 跨策略重放 | `policy_fingerprint` + `constraints_fingerprint` 绑定 |
| 跨 Profile 版本重放 | `profile_fingerprint` 绑定 |
| 记录缓存 | 无进程内缓存；每条命令重新读取 |
| 项目自授权 | 工作树内的记录文件与工作树内的记录目录一律不读取并失败关闭 |
| 记录目录被替换 | 默认根 canonicalize 后其下逐分量 `O_NOFOLLOW`；自定义目录从 `/` 逐分量 `O_NOFOLLOW`；每文件 `O_NOFOLLOW`；Runtime 从固定锁定根 `/` 向下对路径上全部已存在目录持有 `LOCK_SH` 直到提交，写入方替换/删除任一目录分量必须在将变更目录项的当前存在父目录 inode 上取得 `LOCK_EX`（同步规则使该父目录必在 Runtime 已锁祖先中）；`G_now` 在锁内从 `/` 重新逐分量核对路径 inode/缺失标志；有效普通目录替换触发回滚重试，符号链接/错误类型/不可核验失败关闭 |
| 记录内容泄漏 | 信封只回显 `id`、`sha256`、`expires_at`、`roles`；`issuer`/`review_ref`/`reason` 只在 `config authorize show` 中回显，且 `reason` 做敏感词过滤 |

### 9.1 Runtime v2 派发事务内完整复核与唯一 reason 映射

#### 9.1.1 目录同步与快照代（从首次读取贯穿派发事务提交）

- **强制共享挂载域与单路径 inode 拓扑（防跨挂载视图、挂载注入与 bind-mount 别名反转锁序）**：Runtime 与所有写入方参与锁协议的任何目录路径必须同时满足以下三层约束。**第一，强制共享挂载域**：所有参与者必须在同一个由可信部署/启动上下文预先建立并固定的挂载域中运行，域描述符包含固定挂载命名空间身份（`stat`/`statx` `/proc/self/ns/mnt` 的 nsfs `(st_dev,st_ino)` 或等效内核身份）、固定有效根身份（打开的 `/` 的 `(st_dev,st_ino,mount_id)`，禁止参与者之间或事务期间 chroot/`pivot_root` 改变根）以及启用密封约束的受信标记；域描述符只能来自受信启动上下文/部署绑定，不得从授权记录、Profile、项目文件或工作树推导。Runtime 与写入方在首次阻塞取锁前、每次重试取锁前及最终复核/提交前必须核对自身当前挂载命名空间身份、有效根身份与当前进程限制（无 `CAP_SYS_ADMIN`/`CAP_SYS_CHROOT`、`no_new_privs` 已启用、私有专用命名空间、seccomp/LSM/能力约束生效）与域描述符一致；任何缺失、不可读、不一致或无法证明强制共享域的情况一律失败关闭（Runtime `ROUTE_UNAUTHORIZED`，写入方不执行变更）。**第二，拓扑在全部锁释放前不可变**：可信启动/部署上下文在接纳任何参与者之前必须将域内整棵挂载树递归设为 private（如 `mount_setattr(..., AT_RECURSIVE)` 清除全部 shared/slave 传播；挂载表中不得存在任何 `shared:`/`master:`/`propagate_from:` 传播关系，仅允许 private 或 unbindable），且该挂载命名空间必须专用、递归私有且密封，参与者及其后代在域生命周期内被 seccomp/LSM/能力丢弃与命名空间限制禁止执行 `mount`/`umount2`/`move_mount`/`open_tree`/`fsmount`/`mount_setattr`/`pivot_root`/`chroot`/`setns` 及带 `CLONE_NEWNS`/`CLONE_NEWUSER` 的命名空间创建（含 `unshare`/`clone`/`clone3` 对应标志），且域内不得有未受同一密封约束的进程，因此挂载拓扑从域创建到 Runtime 与全部写入方释放全部锁始终不变；仅在被锁路径两端做本地快照检查不足以代替该不可变保证。参与者必须在首次阻塞取锁前、每次重试及最终复核读取当前挂载表/传播元数据（`/proc/self/mountinfo` 的 `shared:`/`master:`/`propagate_from:` 标签或 `statmount` 等效字段）确认整棵挂载树递归私有，任何传播链存在、元数据不可读或无法证明均失败关闭（Runtime `ROUTE_UNAUTHORIZED`，写入方不执行变更）；对需要创建缺失路径分量的写入方，该最终复核必须在取得从 `/` 到最近存在祖先的全部现存计划锁后、创建/发布任何新路径分量之前完成并成功通过，失败时释放已取锁且不创建任何目录/路径（目标路径保持原状），禁止先创建缺失目录再执行可能失败的最终元数据复核（B39）；仅有本地私有声明而无传播元数据证明不足以放行，因为域外上游 master 的挂载事件可在预检后沿 slave 传播注入域内并形成锁定路径别名或子树挂载（B38(d3-iv)）。跨命名空间或不同有效根的参与者（例如同一 inode A 在写入方命名空间位于 `/cfg/a`、在 Runtime 命名空间位于 `/cfg/b/auth`，各自本地挂载表均看似合法）会在域/根身份核对处失败关闭，不得进入阻塞取锁；预检后由参与者发起的挂载注入被密封约束拒绝（系统调用失败、拓扑不变，合规请求可继续），由域外传播注入则被递归私有属性阻止；任何可检测的传播/密封/域/挂载变化必须在继续阻塞或提交前失败关闭而不是沿用旧计划。**第三，单路径 inode 拓扑**：在同一强制共享挂载域内，每个将被锁定的目录 inode 只有唯一的规范绝对路径可达；禁止目录 bind mount、同一文件系统/超级块的重复挂载、子树 bind mount 等任何使同一 inode 可由多个规范路径或挂载项到达的布局（符号链接已由逐分量 `O_NOFOLLOW` 排除，但对别名目标同样不建立锁协议）。在首次阻塞取锁前、写入方每次规划/重试取锁前以及最终复核时，必须从 `/proc/self/mountinfo` 读取当前挂载表并与逐分量 `statx(..., STATX_MNT_ID)`（或等效接口）交叉校验：路径上每个已存在目录所在挂载项的挂载根 `root` 字段必须为 `/`（拒绝把子树如 `/cfg/a` bind 到 `/cfg/b/auth` 的挂载项）；同一超级块 `major:minor` 在当前挂载命名空间中只能出现一个挂载项（拒绝把整文件系统或 bind 根重复挂载到第二个路径）；写入方计划集合与 Runtime 路径上每个已打开目录的 `(st_dev, st_ino, mount_id)` 不得在不同规范路径上重复。任一条件不满足、`/proc/self/mountinfo` 不可读或接口返回不一致均失败关闭（Runtime 为 `ROUTE_UNAUTHORIZED`，写入方不执行变更），不得因为 `O_NOFOLLOW` 允许 bind mount 或用户态路径看似规范而继续。每个已存在目录分量的挂载命名空间身份、mount ID、挂载根与超级块 `major:minor`，以及域描述符身份/有效根身份/整棵挂载树递归私有传播校验结果与传播标志同时纳入 `G_snap` 与写入方最终路径复核；`G_now` 时任一域/密封/拓扑不变量失败或挂载身份与 `G_snap` 不一致，按安全失败输出唯一 `ROUTE_UNAUTHORIZED`（不得继续提交）；普通目录的 inode/内容变化仍按下文快照代规则分类。**边界**：上述目录拓扑校验只证明参与锁协议的目录 inode 的单一路径与锁序，不宣称普通文件无硬链接别名或底层存储 backing path 无别名；授权文件只经已锁目录 dirfd 读取并纳入快照摘要，绕过目录锁的硬链接/直接文件写入属于 §3 非协作写入方信任边界；含 overlay/union 多 backing、FUSE 或远程等无法经 `mountinfo`/`statx` 证明稳定单一路径与挂载身份的锁路径挂载、无法证明 §3 崩溃原子发布前置条件（崩溃原子不覆盖目录 rename 与目录 fsync 持久化顺序语义）的发布目标、以及任何无法验证同一共享强制挂载域的部署一律失败关闭，不得降级为仅路径检查；Runtime 失败关闭仅针对可观察违规，不从尾目录缺失推断假想的完整部分发布状态（该完整性由 §3 受信存储前置条件与夹具预期状态断言验证，见 B39）。该拓扑前置条件适用于默认根与自定义目录、Runtime 与全部写入方，并同样适用于 §9.1.1 之外的写入方锁计划路径。
- **固定锁定根、全部祖先锁与授权目录打开**：授权目录为默认路径或配置覆盖的绝对路径。默认在事务开始时对 `$XDG_CONFIG_HOME` 调用**一次** `canonicalize` 得到规范信任根（无法规范化、缺失或不是目录则失败关闭）；该规范绝对路径在本次派发事务全程**固定（pinned）**，后续锁获取、`R_snap`、`G_snap`、`G_now` 与提交都只针对这条路径，不得在事务中重新解析 `$XDG_CONFIG_HOME` 或改从新目标读取。`$XDG_CONFIG_HOME` 别名符号链接本体及其解析路径中**不在固定规范目标路径上**的父目录/符号链接不额外纳入 §9.1.1 的锁定/复核链（若某父目录同时是固定规范目标路径的祖先，则已作为规范路径祖先被锁与复核）：协作或非协作重指向该别名不会把同一事务切换到另一规范根，事务仍按开始时固定的规范根完成或失败，下一事务才重新 `canonicalize`。此固定语义是明确信任边界，不声称检测别名重指向（见矩阵 B40）。自定义路径必须是绝对路径且按原始字节拒绝 `.`/`..`。定义**固定锁定根**为文件系统根 `/`：Runtime 不只锁“最近存在祖先”，而是从 `/` 起沿授权目录的规范绝对路径逐分量以 `O_RDONLY|O_DIRECTORY|O_NOFOLLOW` 打开**每个已存在目录**，每打开一个分量立即取得该目录 inode 的 `flock(LOCK_SH)` 并核对路径仍解析到该 inode 后再继续打开下一分量；遇到首个缺失分量后只记录剩余分量缺失，缺失仅允许发生在信任根之下的可配置尾段（例如默认 `$XDG_CONFIG_HOME/agyflow/`、`authorizations/`）。Runtime 一直持有从 `/` 到授权目录（若存在）或到最近存在祖先（若授权目录缺失）的全部已存在目录 `LOCK_SH`，直到派发事务全部持久化写入提交之后：
  - 若授权目录存在：上述全部已存在目录（含授权目录本身）均持 `LOCK_SH`；
  - 若授权目录不存在：持从 `/` 到最近存在祖先的全部 `LOCK_SH`，并在内存中形成持锁期间的**同步空快照**（不存在授权目录 inode 可锁）；这不是打开失败，基线 Profile 仍按正常空记录集路径判定（包括 B36(g) 及 B39）。
  路径上任一已存在分量为符号链接或非常规目录、打开或锁失败、锁 inode 与路径解析不一致且新路径不是结构有效的普通目录链，一律失败关闭为 `ROUTE_UNAUTHORIZED`。若在建立 `G_snap` 前的打开/加锁/路径核对阶段发现结构有效的普通目录替换/创建/删除（无符号链接/错误类型），释放已取锁并从 `/` 重新开始打开与加锁；持续不稳定或仍无法完成则 `ROUTE_UNAUTHORIZED`。
- **写入方同步规则（预先固定锁计划、自 `/` 向下逐分量核验取锁、统一全序）**：所有记录/撤销写入路径——未来的 AgyFlow/运维配置命令以及文档化的人工维护步骤——必须先确定本轮所有将变更的目录项（文件变更的父目录；目录分量创建/删除/重命名/替换中每个被变更目录项的当前存在父目录；跨父目录 rename 的源父目录与目标父目录），从 `/` 起沿每条受影响父目录的规范绝对路径构造**完整祖先目录链**，并取这些链的并集作为所需锁集合。锁模式必须在阻塞前一次性确定：凡将有目录项变更的父目录（含文件变更时的授权目录本身）取 `flock(LOCK_EX)`，仅作为路径祖先出现的目录取 `flock(LOCK_SH)`，同一目录同时属于两类时取 `LOCK_EX`。构造并集前与每次重试时，写入方必须先核对自身处于可信域描述符指定的强制共享密封挂载域（同一挂载命名空间身份、同一有效根、整棵挂载树递归私有传播元数据与密封限制），并在最终复核再次核对；域/密封/传播/根身份不一致或无法验证时失败关闭且不执行变更。最终复核必须在所有会使目标路径分量发生变更的操作之前完成：对已存在路径，在取得完整计划锁集合后、落盘任何目录项/记录更改前执行；对需要创建缺失路径分量的写入方，在取得从 `/` 到最近存在祖先（含）的全部现存计划锁后、创建任何缺失目录之前执行，不得先创建目录再复核。然后写入方必须按上一段对全部计划路径及祖先链执行单路径 inode 拓扑校验（挂载项 `root == /`、超级块无重复挂载项、计划路径不重复 `(st_dev, st_ino, mount_id)`），发现 bind-mount/重复挂载别名、挂载表不可读或校验失败即失败关闭且不执行变更。计划还必须记录每个计划中已存在目录在其规范路径上的**预期 device/inode** 与缺失标志（规划阶段的只读观察不是锁，绝不能先用旧句柄或旧 inode 阻塞后再补核验）。所有写入方与 Runtime 使用同一全局全序：按目录**规范绝对路径的原始字节字典序**（前缀祖先目录在其后代之前；不同分支按路径字节序）处理去重后的计划目录集合。写入方必须**自 `/` 向下逐分量取锁**：先打开并核验 `/`、按计划模式对其取锁；随后对每个计划目录，必须通过**已经持有计划锁且已核验**的父目录 fd 以 `O_RDONLY|O_DIRECTORY|O_NOFOLLOW` 重新打开该分量（`/` 之外不得仅凭预计算前打开的旧 fd 或旧 inode 直接取锁），核对打开目录的 device/inode 与计划预期一致且为普通目录，然后才可对该分量调用 `flock(fd, 计划模式)`（这是唯一允许阻塞的位置），禁止先持下层锁再取上层锁、禁止无锁修改或阻塞后升级锁模式。若在执行某分量核验前发现路径缺失/被创建/删除/重命名/替换、inode 与计划不符、父目录尚未持锁核验，必须**在阻塞于该分量或更下层锁之前**释放已取全部锁并按当前路径重新计算计划后重试；符号链接/错误类型、打开或锁/inode 核验失败、持续不稳定则失败关闭不执行变更。任何缺失目标路径分量（无论单级如 `agyflow/` 已存在而仅 `authorizations/` 缺失，或多级同时缺失）均不得逐级直接发布到目标路径；写入方必须先在已持 `LOCK_EX` 的最近存在祖先 `P` 下以**隐藏暂存树 + 单次原子 rename 发布点**创建（单级缺失时暂存顶层目录自身对应唯一缺失分量，多级缺失时暂存顶层目录对应首个缺失分量且其内同名子目录链对应其余缺失分量；现有父目录无缺失时不使用发布点，按下文普通原子文件落盘）：**在创建任何暂存目录之前**，写入方必须先取得并核验从 `/` 到 `P`（含）的全部现存计划锁，并在该持有状态下成功完成域/密封/递归私有传播/根身份及现存路径/锁/目标目录项状态的**最终复核**；最终复核失败必须释放已取锁并失败关闭，不创建任何暂存或目标目录、不改变目标路径。只有最终复核成功且 §3 崩溃原子发布前置条件已由受信部署描述符建立并验证后，才可经已持锁 `P` 的 fd 创建唯一随机命名的隐藏暂存目录项（如 `.agyflow-staging-<随机>`，与任何目标分量不同；以 `mkdirat(Pfd, S, 0700)` 创建后立即以 `O_RDONLY|O_DIRECTORY|O_NOFOLLOW` 打开核对为普通目录并取 `LOCK_EX`，已存在则换新随机名，禁止跟随符号链接）；`P` 的 `LOCK_EX` 使协作写入方与 Runtime 均不能并发观察或穿过该父目录，Runtime 与授权加载器只沿固定目标路径读取，绝不读取或把隐藏暂存项当成授权目录/记录，暂存项不属于目标路径。随后在已持锁暂存目录 fd 下按最终缺失分量顺序逐级创建其余缺失目录（单级缺失时无其余目录；每级 `O_NOFOLLOW` 打开核对 inode/普通目录后取 `LOCK_EX`）并在最终暂存目录内以同目录临时文件 + fsync + rename/删除 + fsync 写好本轮全部目标记录/撤销变更（单级缺失时目标记录/撤销文件在发布前已完整写入该暂存目录，与暂存目录一起由同一次 rename 发布），自底向上 fsync 各级暂存目录；暂存树中每个目录的挂载身份/拓扑不变量与锁集合按最终对应路径纳入复核。全部暂存内容就绪后、执行发布前，写入方必须再次核对从 `/` 到 `P` 的锁/路径/目标目录项预期及域/密封/递归私有传播/根/挂载拓扑元数据；失败则不得发布，按锁内 fd 逆序删除暂存树（先删文件再删空目录）后失败关闭，此时目标路径仍完全未变。**唯一发布点**是对已持 `LOCK_EX` 的 `P` 目录 fd 以 `renameat2(Pfd, S, Pfd, c1, RENAME_NOREPLACE)`（或等价原子不覆盖 rename）把完整暂存树一次原子重命名到首个缺失分量 `c1`；执行前必须确认 §3 崩溃原子发布前置条件仍成立，若不成立或目标文件系统/内核不支持原子不覆盖 rename 则失败关闭且不发布，不得降级为可覆盖普通 rename 或逐级创建；发布前必须以 `fstatat(Pfd, c1, AT_SYMLINK_NOFOLLOW)` 确认 `c1` 仍缺失，禁止用可覆盖目标的普通 rename、禁止逐级把中间目录暴露到目标路径。rename 成功即把完整缺失目录链及本轮目标文件原子发布到目标路径，因此目标路径在任何时刻都不存在“只有部分目录分量”的状态；发布后继续持有原有锁及暂存树各 inode 上的 `LOCK_EX`（rename 不改变 inode），执行 `fsync(Pfd)` 后才可释放全部锁。若发布前任一创建/打开/类型/inode/锁定/复核失败且暂存清理也失败（如 `EIO`），目标路径仍保持原状，只可能在已锁 `P` 下残留隐藏暂存项，写入方必须失败关闭、不得写目标记录或确认成功；残留暂存项不是授权路径内容，加载器忽略，恢复时必须在同一锁协议下以新随机名重试或由受控维护经已锁父目录 fd 清理，绝不把残留暂存项 rename 到目标。**明确拒绝**（`renameat2` 以 `EEXIST`/`ENOTEMPTY` 因目标已存在拒绝、`EINVAL`/`ENOSYS`/`EOPNOTSUPP` 因不支持原子不覆盖 rename，或核对到目标已存在）不产生发布，目标路径保持原状且不得写入目标记录；不支持原子不覆盖 rename 时必须失败关闭且不得降级为可覆盖 rename/逐级创建。**不确定结果**：若 `renameat2` 返回 `EIO`/`ESTALE`/超时/信号中断/响应丢失等无法判定是否生效的错误、或发布实际已生效但调用报告不确定错误、或发布后 `fsync(Pfd)` 出现 `EIO`/超时/崩溃等不确定性，一律按不确定结果处理：不得确认成功、不得盲目回滚/就地修补目标、必须失败关闭；在 §3 崩溃原子发布前置条件成立时，就本次 rename 的直接效果而言（在无后续合规写入方变更时），单次原子 rename 保证目标状态只能从发布前完整旧状态（通常缺失）变为完整新树（全部缺失目录分量和本轮目标记录/撤销变更一起存在），永不为部分树；该直接效果断言不限制恢复取锁前合规写入方对记录集作出其他合法完整变更。（完整性由 §3 受信存储前置条件与崩溃夹具的受信预期状态断言保证，不是 Runtime 凭尾目录缺失推断的检测结论。）恢复（含进程崩溃/重启后的恢复，以及不确定结果后的下一次恢复）必须从 `/` 重新执行完整只读/锁定协议与域/拓扑/传播校验，在取得锁后读取目标实际状态并据其正常判定（完整新树按正常目录/记录处理，仍缺失/合法单级缺失按空记录集），不得假设目标仍缺失或已发布，也不得盲目回滚覆盖。**发布实际生效但调用报告不确定错误且进程未崩溃、恢复取锁前无其他合规写入方改变目标**的无并发变更活体夹具中，恢复在锁下必须观察到完整新树；一般恢复（含崩溃恢复——父目录 `fsync(P)` 未持久前崩溃可回到完整旧状态——或恢复取锁前已有合规写入方改变目标）只要求在锁下评估实际观察到的完整状态，不得强制假设必然见到新树。若需清理发布前残留的隐藏暂存项，只能在取得 `P` 的 `LOCK_EX` 并核验后按锁内 fd 清理。若检测到可观察的安全/存储违规（I/O 错误、存储前置条件无法证明或明确报告被违反、路径分量类型错误/符号链接、域/密封/拓扑/摘要/记录校验失败等），一律失败关闭为 `ROUTE_UNAUTHORIZED`（写入方不执行变更/不确认成功），不得退回空集合或隐式 ALLOW；Runtime 没有可信预期状态时不得仅凭尾目录缺失（如 `agyflow/` 存在而 `authorizations/` 缺失）推断并宣称检测到假想的“部分/混合发布状态”，该布局按正常缺失目录/空快照路径与 B39 处理，发布完整性由 §3 存储前置条件与夹具的受信预期状态断言验证。禁止先创建目标缺失目录再执行可能失败的最终域/传播/密封复核，禁止逐级发布、依赖可能失败的删除来掩盖部分目标路径，或把不确定 rename/fsync 结果当作未发布/成功（B39）。全部锁持有到原子落盘（同目录临时文件 + fsync + rename/删除 + fsync 目录）完成之后；禁止无锁修改或就地截断：
  - 修改、新增、替换、重命名或删除授权目录**内部**的任意 `*.toml` / `revoked.toml`：受影响父目录为授权目录；从 `/` 到授权目录的父目录链中，祖先目录取 `LOCK_SH`，授权目录取 `LOCK_EX`。
  - 创建、删除、重命名或以其它 inode/符号链接**替换路径上任一目录分量**（包括创建缺失的中间目录如 `agyflow/`、`authorizations/`，以及替换授权目录本身）：对每个将变更目录项的当前存在父目录及其从 `/` 起的完整祖先链按上段取锁/排序；任何目标路径分量缺失（单级或多级）时均按上一段自 `/` 向下核验并锁定从 `/` 到最近存在父目录 `P` 的链（祖先 `LOCK_SH`、`P` `LOCK_EX`），并在创建任何暂存目录之前完成最终复核（域/密封/递归私有传播/根/现存路径/目标状态；失败则释放锁、目标路径不变）及确认 §3 崩溃原子发布前置条件；只有最终复核成功且前置条件成立后，才在已持锁 `P` 下创建隐藏暂存树逐级构建全部缺失目录及本轮目标文件（单级缺失的暂存顶层目录即对应唯一缺失分量且目标记录在发布前已完整写入）、逐级取 `LOCK_EX`/校验/fsync，发布前复核通过后仅以一次原子不覆盖 `renameat2` 把完整暂存树发布到首个缺失分量。发布前失败或暂存清理失败时目标路径保持原状、隐藏残留不得进入目标；明确拒绝（目标已存在 `EEXIST`/不支持原子不覆盖 rename 等）不发布且目标路径不变；若 `renameat2` 结果不确定（`EIO`/超时/响应丢失等，包括发布实际生效但报错）或发布后 `fsync(Pfd)` 不确定，即使发布实际已生效也不得确认成功或按未发布处理，必须失败关闭并重走完整协议从 `/` 读取实际状态（一般恢复在锁下评估实际观察到的完整状态——可为原完整旧状态、原完整新树，或恢复取锁前已有合规写入方变更后的其他合法完整记录集，不强制假设必然新树；仅发布实际生效但报错且进程未崩溃、恢复取锁前无其他合规写入方改变目标的活体夹具须见完整新树；崩溃恢复可因父目录 `fsync(P)` 未持久而见完整旧状态；精确比较原完整旧状态/预期完整新树仅用于 B39 崩溃夹具的受信存储预期状态 oracle）；崩溃后重启恢复同样重走完整协议；可观察的安全/存储违规（I/O 错误、存储前置条件无法建立或明确报告被违反、类型/路径/域/密封/拓扑错误等）失败关闭为 `ROUTE_UNAUTHORIZED`，但不得仅凭尾目录缺失（合法单级缺失与假想部分布局可能相同）推断部分状态，完整性由受信存储前置条件与夹具预期状态断言验证（B39）。若 Runtime 在派发事务全程对固定规范路径上从 `/` 到授权目录的全部已存在目录持有 `LOCK_SH`，则写入方受影响链中位于该授权路径上的父目录/祖先必与其共享 inode，从而在取得 `LOCK_EX`（或与已有 `LOCK_SH` 冲突）时阻塞直到派发事务提交并释放锁；写入方先持某祖先目录 `LOCK_EX`（例如在 `agyflow/` 缺失时先锁 `$XDG_CONFIG_HOME` 再创建 `agyflow/` 并继续持锁）时，Runtime 从 `/` 向下打开并加锁也必然在该同一 inode 上阻塞，不能改用更深的新目录绕过（见 B39）。
  - **跨父目录重命名**：若一次 rename（文件或目录，含把记录迁入/迁出授权目录或移动目录分量）同时变更源父目录与目标父目录两个不同目录项，写入方必须按上段预先计算**两条完整祖先链的并集**、每目录预期 inode 与计划锁模式（自 `/` 起分别到源父目录与目标父目录；两条父目录若不同均取 `LOCK_EX`，其余共享祖先取 `LOCK_SH`），并按规范绝对路径原始字节字典序（祖先目录在其后代之前）自 `/` 向下逐分量经已持锁且核验的父目录 fd 重新打开、核对 inode 与计划一致后才对该分量取计划锁；源项删除、目标项落盘且两个父目录均 fsync 完成前不得释放任何锁。不得只锁一个父目录、不得按相反/任意顺序取第二个锁、不得在持有一个父锁后再去发现另一父目录路径，也不得对预计算前打开的旧 inode/旧路径句柄直接阻塞取锁。取得完整集合后必须从 `/` 以 `O_NOFOLLOW` 重新核对两条父目录链 inode 与锁一致并复核目标目录项预期。若另一写入方在写入方取得共同祖先锁**之前**重命名了父目录或祖先（例如第三写入方仅持 `/cfg` `LOCK_EX` 把 `/cfg/a` 移到 `/cfg/z` 后释放），写入方在自 `/` 向下取得并核验 `/cfg` 后重新打开 `/cfg/a` 会发现 inode/路径与计划不符，必须在阻塞于该分量或更下层锁前释放全部已取锁并重算重试；若移动发生在写入方已持有共同祖先锁之后，则因该祖先 `LOCK_EX`/`LOCK_SH` 冲突而阻塞直至移动完成。因此不会出现“一方持移动前的旧 inode 等待另一父锁、另一方按新路径等待旧 inode”的循环等待（见 B38(d1) 的移动父目录先于祖先锁/旧 inode 计划交错）。同一父目录内 rename 只需该父目录 `LOCK_EX` 及其祖先 `LOCK_SH`。若无法打开/核对父目录、确定规范路径顺序，或遇符号链接/错误类型、打开/锁/inode 核验失败、持续不稳定，失败关闭且不执行 rename。
  - **与 Runtime 锁集合的重叠范围**：Runtime 只锁定固定规范授权路径上从 `/` 到授权目录的目录；因此只有写入方锁集合中位于该授权路径上的父目录/祖先才**保证**与 Runtime 锁集合重叠并阻塞直到派发事务提交。跨父目录 rename 的另一父目录若在授权路径之外，仍由写入方按上述协议对其它写入方加锁保护，但不属于 Runtime 的锁集合，文档与测试不得声称 Runtime 会锁定它。
  该锁协议是 §3 信任边界内的协作同步规则：按 §3，能绕过锁直接写目录或父目录的主体已等价于拥有授权能力。Runtime 不承诺检测绕过协议、且在最后一次 `G_now` 复核之后才发生的非协作改动；Runtime 只保证锁定与路径校验期间的协作同步及 `G_now` 前可观察变动的失败关闭。
- **快照代**：在锁持有期间定义 `G_snap = (强制共享挂载域的挂载命名空间 nsfs 身份、有效根 (device/inode/mount_id) 身份、密封校验结果与整棵挂载树递归私有/传播元数据校验结果及传播标志, 从 / 到授权目录路径上每个已存在目录的 device/inode、mount ID、挂载根与超级块 major:minor 及缺失标志序列, 授权目录存在标志, 按名排序的全部目录项 name/inode/size/mtime_ns, 以及快照中全部 *.toml 与 revoked.toml 原始字节的 SHA-256)`。步骤 1 只在 `G_snap` 下生成一次不可变 `R_snap`（目录缺失时 `R_snap` 为空集合，`G_snap` 记录缺失标志）。在同一组 `LOCK_SH` 仍持有的前提下，Runtime 在派发事务**提交前**从 `/` 重新以 `O_NOFOLLOW` 遍历路径并核对现有分量 inode/缺失标志（不为新 inode 取锁）；若路径结构与 `G_snap` 相同，只通过已锁定的目录 fd 重新枚举目录项并核对元数据与原始字节摘要；若路径结构不同，不读取新路径内容而直接按下述分类得到 `G_now`：
  - **有效结构或内容变动 → 回滚并完整重试**：若重遍历发现路径结构或 inode 序列与 `G_snap` 不同，或目录项/字节摘要不同，但路径上所有已存在分量仍是位于固定根下的普通目录（没有符号链接/错误类型），例如 `revoked.toml` 新增/修改、任意记录新增/替换/删除、授权目录或任一祖先目录被创建/删除/以普通目录替换（包括发生在先前的最终元数据检查之后、`G_now` 之前），均视为可观察快照变化 `G_now != G_snap`：必须中止并回滚当前派发事务和所有持久化写入，不得提交派发；释放全部锁后从步骤 1 完整重试。不得在释放锁后或锁外做“最后一次复核”再提交；快照代复核与派发提交必须在同一锁持有区间内完成。
  - **安全失败 → 唯一 `ROUTE_UNAUTHORIZED`**：若重遍历或锁核验发现符号链接/非常规目录、路径不再位于固定根下的规范路径、打开/核验失败、锁 inode 不可验证、强制共享挂载域/密封限制/挂载命名空间身份/有效根身份失败或与可信域描述符/`G_snap` 不一致、整棵挂载树递归私有/传播元数据校验失败或出现任意传播关系或与 `G_snap` 不一致、单路径 inode 拓扑校验失败或 mount ID/挂载根/超级块与 `G_snap` 不一致，或完整重试后仍无法获得稳定的锁定快照（持续不稳定），一律失败关闭为 `ROUTE_UNAUTHORIZED`，不得以任何快照继续提交。
- **无内存/跨命令缓存**：锁、快照代与 `R_snap` 仅存在于单次派发事务；不同事务不得复用。
- **明确的可证明边界**：本协议对遵守上述锁协议的写入方保证在 Runtime 持有锁至提交完成期间其变更无法提交；对非协作写入方只保证 `G_now` 时点可观察到的有效结构/内容不一致会回滚重试，安全校验失败或持续不稳定则失败关闭，不宣称内核级或提交瞬间后不可检测。默认根别名 `$XDG_CONFIG_HOME` 的重指向不属于事务快照：事务固定开始时解析出的规范根，不因别名改指另一目录而切换授权源或混合两个根的记录（B40）；别名符号链接本体及不在固定规范路径上的父目录不额外加锁，固定规范路径上的祖先仍按上述规则持锁。此边界与 §3「写目录等价于授权能力」的信任模型一致，并据此定义矩阵 B38(d1)/(d2)/(d3)、B39 与 B40。强制共享密封挂载域（同一挂载命名空间与有效根、整棵挂载树递归私有从而无 shared/slave 传播、拓扑从域创建到全部锁释放不可变）是跨参与者锁序证明的前提：仅靠每个参与者在各自命名空间内检查本地挂载表不能排除不同挂载视图、预检后插入挂载或域外上游 master 经 slave 传播注入；因此跨命名空间/不同有效根、未密封、挂载树未递归私有或无法验证域描述符/传播元数据的部署一律在任何阻塞取锁前失败关闭（B38(d3)）。在该共享域内，单路径 inode 拓扑防止同一目录 inode 经 bind mount 等别名由两个规范路径到达；目录校验只证明被锁目录 inode 的单路径与锁序，不声称普通文件无硬链接别名或底层 backing path 无别名，含 overlay/union 多 backing、FUSE/远程等无法证明稳定单一路径与挂载身份的锁路径挂载失败关闭；递归私有属性阻止域外上游 master 的挂载事件传播进入域内；若挂载表传播元数据无法证明递归私有则失败关闭。其他能够改变内核挂载表/命名空间或底层存储的受信外主体与绕过协议的非协作写者同属本信任边界之外，但 `G_now` 时点可检测的域/密封/传播/挂载变化仍失败关闭。

Runtime 契约 v2 必须在派发决策的同一事务内执行以下复核，且不得只重读信封中的贡献记录：

1. **单次一致快照与完整记录集**：在 §9.1.1 的 `LOCK_SH` 与 `G_snap` 下，于派发事务内**一次**读取 `authorizations/` 下全部 `*.toml` 字节与 `revoked.toml` 字节，形成不可变记录集快照 `R_snap`；结构/编码/大小/符号链接校验、全目录 `id` 唯一、全局 `overlapping`/`contributors`/重复与歧义检查、贡献记录筛选、原始字节摘要均只能使用这同一个 `R_snap`，不得先评估决策再第二次重读某个文件并把第二次字节摘要与第一次决策配对。读取后、提交前按 §9.1.1 在锁内复核快照代 `G_now == G_snap`；若仅为 §9.1.1 的**有效普通目录结构/内容变化**使 `G_now != G_snap`，必须回滚并从步骤 1 完整重试；若出现 §9.1.1 的**安全失败**（域/密封/递归私有传播/挂载身份/拓扑不变量失败或与 `G_snap`/可信域描述符不一致、符号链接或错误类型、锁或路径核验失败、持续不稳定），必须立即失败关闭为唯一 `ROUTE_UNAUTHORIZED`，不得回滚重试掩盖；不得混用两个快照。即使 Profile 完全等于 ROUTING 基线、信封没有 `authorization_record`，也必须执行完整记录集检查，以发现校验后新增的重叠、歧义或重复记录；只重读贡献记录会漏掉这些情况。
2. **最终绑定复核**：按 §6 在最终有效绑定上重新执行 M1–M10 validation，重算最终绑定 `E_rec` 与其判定 `A_rec`。为区分「绑定输入被改」与「仅记录/工作树拒绝改变了 `authorization` 字段」，优先级 1 的指纹比较使用归一化指纹 `F(E_rec, A_req)`：把信封声明的 `authorization` 结果 `A_req` 代入重算得到的最终绑定后按 Schema §7.1 求指纹，再与请求 `effective_config_fingerprint` 比较。`E_rec` 的 roles/profile/policy/constraints/参数等任何非授权输入变化都会使 `F(E_rec, A_req)` 与请求不一致并触发优先级 1；若差异**仅**来自记录/工作树拒绝使 `A_rec` 从 `AUTHORIZED` 翻为 `NOT_AUTHORIZED`（§10），则 `F(E_rec, A_req)` 与请求一致，优先级 1 不触发，交由优先级 2/3 报告真实原因。
3. **贡献记录重算**：从同一 `R_snap` 计算 `contributors(R_snap, E_rec, t)`（第 1 步保证基数 ≤ 1），在同一快照内检查该记录的生命周期、撤销、`project_id`、`worktree_id` 与三个指纹，并使用 `R_snap` 中该记录的原始字节计算摘要；不得只重读信封指向的文件而跳过第 1 步，也不得从快照之外再次读取摘要。
4. **贡献记录绑定**：信封 `authorization_record` 必须与第 3 步基于同一 `R_snap` 重算出的唯一贡献记录精确一致：
   - 唯一贡献记录存在 → 信封必须出现 `authorization_record`，且其 `id` 等于该记录 `id`、`sha256` 等于 `R_snap` 中该记录原始字节摘要；省略 `authorization_record`、省略 `id`/`sha256`、`id` 不同、或摘要指向其它记录都失败关闭。
   - 无贡献记录 → 信封不得出现 `authorization_record`；出现即失败关闭（仅 `worktree_id` 不匹配的候选记录除外，见下表优先级 2）。
   该比对不能因两条不同记录具有相同 `effective_fingerprint`（§10）而省略；指纹只编码判定，记录身份只由 `authorization_record` 绑定。

失败时只输出**一个** v2 reason，按以下固定优先级判定（每一步命中即停止，不得同时输出第二个码）：

| 优先级 | 条件 | 唯一 reason |
|---|---|---|
| 1 | 信封出现 `authorization_record.sha256`，且同 `id` 的唯一记录存在于 `R_snap` 但其原始字节 SHA-256 与信封值不一致；**或** `request.effective_config_fingerprint` ≠ `F(E_rec, A_req)`（即除 `authorization` 结果外，最终绑定输入/指纹被改变） | `EFFECTIVE_CONFIG_MISMATCH` |
| 2 | 无优先级 1 失败；除本行 (i) 允许的记录 `worktree_id` 不匹配外，记录集结构/重复/重叠/生命周期/撤销/项目/三个指纹均无失败，且无其它贡献记录绑定失败；且满足以下任一条件：(i) `contributors_candidate(R_snap, E_rec, t)` 恰为一条候选记录且信封 `authorization_record` 的 `id`/`sha256` 与该候选记录一致（应用 `worktree_match` 之前判定），但该候选记录的 `worktree_id` 不等于当前工作树派生值；**或** (ii) 请求 `worktree` 与有效配置绑定的 worktree 不一致（独立条件，不要求存在候选记录或信封 `authorization_record`；基线 Profile 无记录时同样适用） | `WORKTREE_CONFIG_MISMATCH` |
| 3 | 其余任何记录集、目录/路径/锁、贡献记录绑定或路由失败（`INVALID` / `DUPLICATE` / `AMBIGUOUS` / `REVOKED` / `NOT_YET_VALID` / `EXPIRED` / 指纹或项目 `MISMATCH` / 多贡献 / 路由未授权 / 目录/祖先路径同步失败、固定锁定根或祖先锁/inode 校验失败；以及记录背书的授权省略 `authorization_record`/`id`/`sha256`、无贡献却携带 `authorization_record`（不含优先级 2 的仅工作树不匹配候选）、`id` 不同，或替换为另一条贡献记录——即使两者 `effective_fingerprint` 相同） | `ROUTE_UNAUTHORIZED` |

分类断言（B36 逐例只允许表中的唯一 reason）：

- (a) 信封摘要对应的贡献记录字节被改动：优先级 1 `EFFECTIVE_CONFIG_MISMATCH`。
- (b) 请求 `effective_config_fingerprint` 被直接改动：`F(E_rec, A_req)` 不一致 → 优先级 1 `EFFECTIVE_CONFIG_MISMATCH`。
- (c) 基线 Profile（无 `authorization_record`）校验后新增重叠记录或重复 `id` 记录：仅 `A_rec` 可能翻转，归一化指纹仍与请求一致，优先级 1 不触发 → 优先级 3 `ROUTE_UNAUTHORIZED`。
- (d) 有贡献记录时校验后新增重叠或重复 `id` 记录：同上 → 优先级 3 `ROUTE_UNAUTHORIZED`；不得被优先级 1 的指纹变化掩盖。
- (e) 校验后新增撤销/到期/未生效：归一化指纹一致、无 worktree 专属失败 → 优先级 3 `ROUTE_UNAUTHORIZED`。
- (f) 仅记录 `worktree_id` 不匹配：唯一候选 `contributors_candidate` 与信封 `id`/`sha256` 一致，归一化指纹一致、无其它记录失败 → 优先级 2 `WORKTREE_CONFIG_MISMATCH`。
- (g) 请求 `worktree` 与有效配置绑定的 worktree 不一致：基线 Profile（无候选记录、无 `authorization_record`）或贡献记录路径均适用；归一化指纹一致、无其它记录失败 → 优先级 2 `WORKTREE_CONFIG_MISMATCH`（独立于 (i) 的候选记录条件）。

例如：贡献记录字节被篡改只能是 `EFFECTIVE_CONFIG_MISMATCH`（不能同时报 `ROUTE_UNAUTHORIZED`）；基线 Profile 校验后新增一条与现有记录重叠或重复 `id` 的记录只能是 `ROUTE_UNAUTHORIZED`；仅记录 `worktree_id` 不匹配（满足 (f) 的候选与信封条件）或请求/绑定工作树不一致（(g)）只能是 `WORKTREE_CONFIG_MISMATCH`。每条失败必须断言 `reasons` 恰好等于唯一期望码。

跨机器重放（同一策略、同一 Profile、同一 `project_id`）在设计上**无法**阻止，因为记录没有签名；这属于 §3 已声明的信任边界，不是实现缺陷。

## 10. 信封与命令面（计划，按批准实现）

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
- 记录本身的 `id`/`sha256` **不进入** `E`：因此两条不同的生效记录只要产生相同判定（且都满足单记录贡献），指纹就相同；记录身份由信封 `authorization_record` 的 `id` 与 `sha256` 单独绑定。Runtime v2 必须从完整记录集重算唯一贡献记录，并核对信封 `authorization_record` 的存在性、`id` 与 `sha256` 与该重算结果逐项相等；省略摘要的记录背书授权、无贡献却携带记录、以及替换为另一条同 `effective_fingerprint` 的贡献记录都必须拒绝，不能只看指纹。同时 Runtime v2 必须复核完整记录集（§9.1），摘要只绑定贡献记录，不替代全局记录集检查。这样既避免自指，也不会把可撤销文件内容混入配置指纹。
- 因为 `authorization` 进入 `E` 指纹，记录拒绝会把 `AUTHORIZED` 变为 `NOT_AUTHORIZED` 并改变完整指纹；Runtime v2 按 §9.1 以归一化指纹 `F(E_rec, A_req)` 做优先级 1 比较，避免该翻转掩盖本应报告的 `ROUTE_UNAUTHORIZED` 或 `WORKTREE_CONFIG_MISMATCH`。
- 授权命令仍拒绝 `--role-model` / `--role-effort`；记录不能替代命令行覆盖禁令。
- 诊断命令的 `--dry-run` 闩锁不变。

## 11. 错误码（已批准追加）

现有 §8.1 词表已冻结。以下**七个**稳定码为 append-only 追加，已批准一次性完整加入 Schema §8.1：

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
3. 对 `project_id` 匹配当前项目的记录，按上表优先级判定单条状态：先看是否撤销、是否未生效、是否过期，再判断 `worktree_id`/三个指纹是否匹配（`MISMATCH`）；绑定全部匹配且生命周期有效的记录才是 `active` 候选。时间和撤销状态优先于 `MISMATCH`，输出稳定。`REVOKED` 只适用于目录中仍存在的结构合法记录；记录文件已删除时不产生该码（见 §8），`revoked.toml` 中指向不存在记录的条目只保持禁复用作用。
4. `INVALID`/`DUPLICATE`/`AMBIGUOUS` 使整体 `NOT_AUTHORIZED`；`REVOKED`/`NOT_YET_VALID`/`EXPIRED`/`MISMATCH` 只使该记录不贡献覆盖，槽位退回基线路径，基线本身仍可授权其它未偏离槽位。`MISMATCH` 仅针对 `project_id` 匹配当前项目的记录；不同 `project_id` 的记录既不产生 `MISMATCH`，也不参与本项目覆盖或歧义判定（但结构非法与全目录 `id` 重复仍按全局规则失败关闭）。
5. 违规输出按「优先级 → 记录 `id` → 槽位」稳定排序；同一记录不在不同优先级重复登记。

**Runtime 兼容与映射（已核对，尚未实施）**：

- 七个 `AUTHORIZATION_RECORD_*` 是 **AgyFlow 诊断词表**，不是 Runtime 错误码；向 Runtime 契约 v1 的封闭 `error_codes` **不添加**这些码。批准后它们只追加到 Schema §8.1 AgyFlow 词表。
- AgyFlow 门禁词表仍封闭：被记录拒绝的槽位在 `gate.blockers[]` 中恒折叠为既有 `PROFILE_NOT_AUTHORIZED`；授权通过但 Runtime 未绑定时为 `PROFILE_UNBOUND`；明细在 `config validate` / `config show` / `config explain` 的 `violations[]` 与 `profiles list` 行的 `violations[]` 中出现（`config authorize show` 仍属后续批次）。
- 契约 v1 不消费 `authorization_record` 回显；Runtime 侧仍以 `RUNTIME_*` 阻断、`launch = BLOCKED`、`binding = NOT_BOUND` 表示。只有在批准的契约 v2 中，Runtime 事务内完整复核失败才按 §9.1 的唯一优先级映射到**恰好一个**既有 v2 reason：摘要/有效指纹不一致 → `EFFECTIVE_CONFIG_MISMATCH`；仅 worktree 绑定不一致 → `WORKTREE_CONFIG_MISMATCH`；其余全部记录集/路由失败 → `ROUTE_UNAUTHORIZED`。同一失败不得同时映射两个 reason，测试需逐用例断言唯一期望码。对应 AgyFlow 门禁前缀仍为 `RUNTIME_*`，两者不得混用。Runtime v1 的兼容验证结论是：在 v2 生效前，记录码不会泄漏进门禁词表，Runtime 仍拒绝派发。

## 12. 跨语言黄金向量（实现要求）

实现时必须提供以下固定夹具，Rust 与 Python 校验器对同一输入必须给出**同一** `authorization`、**同一**贡献记录摘要（若有）与**同一**违规码集合（按 §11 优先级）：

| 向量 | 输入 | 期望 |
|---|---|---|
| `AUTH-GV-1` | 记录覆盖 R3/R4，主模型与 ROUTING 不同（回退链不变）且全部在 Registry 授权范围 | `authorization = AUTHORIZED`，`authorization_record.roles = [R3,R4]` |
| `AUTH-GV-2` | 同上记录，但 `expires_at` 已过 | `NOT_AUTHORIZED`，`AUTHORIZATION_RECORD_EXPIRED`，偏离槽位退回基线 |
| `AUTH-GV-3` | 记录覆盖 R0 且 Profile 的 R0 `agent = "opencode"`（且 validation FAIL） | `NOT_AUTHORIZED`，`CONTROLLER_EXCLUSIVITY_VIOLATION`（记录不放宽 M1，且 validation 是全局门） |
| `AUTH-GV-4` | 记录 `roles` 含 `R9_FINAL_AUDITOR` | 整体 `NOT_AUTHORIZED`，`AUTHORIZATION_RECORD_INVALID` + `ROLE_NOT_AUTHORIZED` |
| `AUTH-GV-5` | 两条生效记录重叠覆盖 R3（另一组为两条不重叠记录分别授权 R3/R4） | 两者均 `AUTHORIZATION_RECORD_AMBIGUOUS`，整体 `NOT_AUTHORIZED`，无 `authorization_record` |
| `AUTH-GV-6` | 记录字节在校验后被改动（模拟 TOCTOU）；另含基线 Profile 校验后新增重叠/重复记录 | 字节摘要不一致 → 信封 `sha256` 与文件不一致，Runtime v2 唯一拒绝 reason `EFFECTIVE_CONFIG_MISMATCH`；新增重叠/重复记录 → 唯一 `ROUTE_UNAUTHORIZED`（契约 v2 用例，标记 BLOCKED） |

这些向量的 TOML 夹具与期望 JSON 在实现批次加入 `tests/`，并同步 `docs/VALIDATION_EVIDENCE.md`。

## 13. 实施计划（已批准）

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
6. `worktree_id` 由 §4.2 的域分隔 SHA-256 从 canonical worktree root 派生，AgyFlow 与 Runtime v2 必须共享该算法；记录缺省表示项目内所有工作树，出现则精确匹配同一派生值。
7. Runtime v2 必须在派发事务内复核完整记录集（含基线 Profile 无摘要路径），并按 §9.1 为每个失败输出唯一 reason。

### 14.2 待批准/实现批次决定

1. 是否实现 `config authorize show --id` 子命令：本批次不实现独立子命令，只要求信封回显唯一贡献记录。
2. 方案 B 与 §11 七个追加错误码：已由第二十二轮独立复审批准。
3. 用户级自定义绝对目录 `[authorizations] dir`：在首个实现批次启用，默认目录同时实现。
