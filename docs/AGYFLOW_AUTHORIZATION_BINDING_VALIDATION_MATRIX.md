# 授权绑定验证矩阵（Batch 4A-4）

本矩阵把 [授权记录规范](AGYFLOW_AUTHORIZATION_RECORD_SPEC.md) 的每条绑定规则映射到**可执行的验证断言**。状态说明：

| 状态 | 含义 |
|---|---|
| `IMPLEMENTED_VERIFIED` | 已实现并有通过的 Slurm 验证证据 |
| `IMPLEMENTED` | 已实现，证据见本文件「A 部分」 |
| `DESIGNED` | 规范已冻结，实现未开始（需批准） |
| `BLOCKED` | 依赖 Runtime 或另行批准 |

A 部分是 4A-3.4 已落地的授权前置及首轮（Codex A1）与第二轮独立复审修复的证据（覆盖禁令、Profile 指纹、选择绑定、诊断与门禁分离、路径/覆盖/脱敏回归）。B 部分是 4A-4 记录绑定（规范 + 矩阵待批准，未实现）。

## A. 已落地的授权前置（4A-3.4 及 A1 修复）

| ID | 规则 | 输入 | 期望 | 状态 | 证据 |
|---|---|---|---|---|---|
| CFG-AUTH-A01 | 授权命令不接受模型覆盖 | `gate --role-model developer=…` | `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION`，`DENY`，退出 2 | IMPLEMENTED | `authorization_commands_never_accept_overrides` |
| CFG-AUTH-A02 | 授权命令不接受 effort 覆盖 | `gate --role-effort developer=…` | 同上 | IMPLEMENTED | 同上 |
| CFG-AUTH-A03 | `start`/`resume` 不构造 argv | `start --dry-run --role-model …` | `BLOCKED`、`verified_launch_arguments = []` | IMPLEMENTED | 同上 |
| CFG-AUTH-A04 | 覆盖必须带闩锁 | `config validate --role-model …`（无 `--dry-run`） | `DRY_RUN_REQUIRED_FOR_OVERRIDE`，无 `effective` | IMPLEMENTED | `diagnostic_overrides_require_the_dry_run_latch` |
| CFG-AUTH-A05 | 等值覆盖不得冒充文件授权 | `--role-effort controller=medium` | `origin = CLI_OVERRIDE`、指纹不同、`AUTHORIZED` | IMPLEMENTED | 同上 |
| CFG-AUTH-A06 | 覆盖不放大 Registry 授权 | `--role-model developer=codex_gpt_6_2_astra` | `validation = PASS`、`authorization = NOT_AUTHORIZED` | IMPLEMENTED | 同上 |
| CFG-AUTH-A07 | 覆盖不绕过强制约束 | `--role-effort reviewer=low` | `EFFORT_CONSTRAINT_CONFLICT`，值原样保留 | IMPLEMENTED | `overrides_cannot_bypass_mandatory_constraints` |
| CFG-AUTH-A08 | Profile 指纹与文件原始字节绑定 | `config validate --profile standard` | `profile.fingerprint` = 内容指纹；`sources[].sha256` = 字节摘要 | IMPLEMENTED | `config_validate_runs_the_full_pipeline` |
| CFG-AUTH-A09 | 项目选择固定指纹必须匹配 | pin 改为全 0 | `PROFILE_FINGERPRINT_MISMATCH`，退出 2 | IMPLEMENTED | `project_profile_selection_is_validated` |
| CFG-AUTH-A10 | 选择缺陷不被 `--profile` 掩盖 | 同上 + `--profile standard` | 仍 `PROFILE_FINGERPRINT_MISMATCH` | IMPLEMENTED | 同上 |
| CFG-AUTH-A11 | 未列入允许列表即失败 | `ALLOWLIST = ["standard"]`，选择 `second` | `PROFILE_NOT_ALLOWED_FOR_PROJECT` | IMPLEMENTED | 同上 |
| CFG-AUTH-A12 | 全局禁止项目选择 | `project_selection = DENY`（默认） | `PROJECT_PROFILE_NOT_ALLOWED` | IMPLEMENTED | `project_selection_deny_and_global_default` |
| CFG-AUTH-A13 | 选择文件不得逃逸 | 符号链接叶子 / 符号链接 `.agyflow` | `PROFILE_PATH_INVALID` | IMPLEMENTED | `project_profile_selection_is_validated` |
| CFG-AUTH-A14 | 选择文件只能选择 | `[roles.R3_PRIMARY_DEVELOPER]` | `PROFILE_UNKNOWN_FIELD`（`[REDACTED_FIELD]`） | IMPLEMENTED | 同上 |
| CFG-AUTH-A15 | 未初始化项目不得选择 | 删除 `project.toml` | `PROJECT_NOT_INITIALIZED` | IMPLEMENTED | 同上 |
| CFG-AUTH-A16 | 解析成功但 Runtime 未绑定 | 有效选择 + 通过谓词 | `gate` 追加 `PROFILE_UNBOUND`，`DENY` | IMPLEMENTED | `selected_profile_is_bound_only_diagnostically` |
| CFG-AUTH-A17 | 谓词不通过不回退 | 选择未授权 Profile | `PROFILE_NOT_AUTHORIZED`，无 `PROFILE_UNBOUND` | IMPLEMENTED | 同上 |
| CFG-AUTH-A18 | 未选择 Profile 时门禁不变 | 无选择、无覆盖 | `blockers` 与 4A-3.3 逐字节一致 | IMPLEMENTED | `authorization_commands_never_accept_overrides`（期望完整基线列表，重复运行字节一致） |
| CFG-AUTH-A19 | 诊断 PASS ≠ 授权 | `config validate` 成功 | `binding = NOT_BOUND`，`pending = ["BIND"]` | IMPLEMENTED | `config_validate_runs_the_full_pipeline` |
| CFG-AUTH-A20 | 覆盖语法单一词表 | 8 个非法覆盖用例 | 码与归一化路径固定，不回显原值 | IMPLEMENTED | `diagnostic_overrides_use_one_error_vocabulary` |
| CFG-AUTH-A21 | RESOLVE 阶段失败结构化 | 删除 `MODEL_REGISTRY.yaml` | `stage = RESOLVE`、`pending = ["AUTHORIZE","BIND"]` | IMPLEMENTED | `resolve_stage_and_explain_indices_fail_closed` |
| CFG-AUTH-A22 | explain 越界下标失败 | `fallbacks.9` / 对象子树 | `CONFIG_FIELD_UNKNOWN`，退出 2 | IMPLEMENTED | `explain_rejects_out_of_range_indices` |
| CFG-AUTH-A23 | 列表不声称授权 | `profiles list` | `selected`/`allowed_for_project` 真实；顶层 `NOT_AUTHORIZED` | IMPLEMENTED | `profiles_list_reports_selection_state` |
| CFG-AUTH-A24 | doctor 诊断不声称绑定 | 健康探针 + `doctor --profile standard` / 未授权 / 缺失 | 已授权 `DIAGNOSTIC_ONLY` 退出 0；未授权/缺失 `NOT_AUTHORIZED` 退出 2；`launch = BLOCKED` | IMPLEMENTED | `doctor_with_healthy_probes_still_requires_profile_authorization`、`doctor_reports_a_profile_as_diagnostic_only` |
| CFG-AUTH-A25 | 选择校验、解析与 `profiles list` 使用同一次读取 | 选择校验后把 Profile 替换成语义不同的文档/再删除 | 解析与生产 `profiles_report` 列表路径都复用 `checked_profile`，选中行指纹仍为固定值且不同于被替换文档；无缓存时 `PROFILE_UNKNOWN` | IMPLEMENTED | `cli::tests::project_selection_profile_is_reused_without_reopening_the_file` |
| CFG-AUTH-A26 | XDG 根可符号链接，其下分量不可 | 符号链接 `$XDG_CONFIG_HOME`；符号链接 `agyflow/`、`config.toml`、旧 `agy-collab/` | 根接受；其下链接 `PROFILE_CONFIG_INVALID` | IMPLEMENTED | `config_paths_refuse_symlinked_components_and_accept_a_symlinked_xdg_root` |
| CFG-AUTH-A27 | 自定义 Profile 目录原始字节校验与逐分量 `NOFOLLOW` | 绝对 `profiles.dir` 正常、叶子/中间分量链接、尾部 `.`、缺失分量后接 `..`、缺失目录 | 正常 `AUTHORIZED`；链接/`.`/`..` 在任何 I/O 前报 `PROFILE_PATH_INVALID`；缺失目录 `PROFILE_UNKNOWN` | IMPLEMENTED | `custom_profile_directories_are_absolute_and_symlink_free` |
| CFG-AUTH-A28 | 全局配置错误码按实际兼容行为 | 重复 TOML 键、未知 `[cli]` 键、相对 `dir`、现有文件缺 `schema`、非 UTF-8、schema 1/2 合法 | 分别精确匹配码（非 UTF-8 与缺 `schema` 为 `PROFILE_SCHEMA_INVALID`）；前任 `5984036` 拒绝 schema 2 为退出 2 的通用 JSON 错误（无 `error_code`），当前二进制接受 | IMPLEMENTED | `global_schema_two_is_structured_and_fail_closed` |
| CFG-AUTH-A29 | 无覆盖输出保持基线 provenance | 文件 Profile 无覆盖 | `effective.roles.<slot>.binding_source = PROFILE`；`provenance` 无 `binding_source`；`explain` 回退 `BUILTIN` | IMPLEMENTED | `diagnostic_overrides_require_the_dry_run_latch`、`config_show_and_explain_follow_the_same_envelope` |
| CFG-AUTH-A30 | 模型覆盖正确归属 Agent/Provider/Model | `--role-model developer=codex_gpt_6_2_astra` | 三字段 provenance 均 `CLI_OVERRIDE`、shadowed `["PROFILE","BUILTIN"]`；未覆盖角色无 `binding_source` provenance | IMPLEMENTED | `diagnostic_overrides_require_the_dry_run_latch` |
| CFG-AUTH-A31 | effort 覆盖按原始声明归因 | `--role-effort developer=low`（文件未声明 effort） | shadowed `["BUILTIN"]`（不虚报 `PROFILE`） | IMPLEMENTED | 同上 |
| CFG-AUTH-A32 | 闩锁先于选择 I/O 与覆盖值解析；Clap 错误脱敏 | 缺陷选择文件 + 覆盖缺 `--dry-run`；畸形覆盖值缺 `--dry-run`；文本/JSON 非法命令行含机密与控制字节 | 只报 `DRY_RUN_REQUIRED_FOR_OVERRIDE`，畸形值不回显且不先报语法码；文本固定 `error: invalid command line`；JSON 同固定错误且不含原值；help/version 正常 | IMPLEMENTED | `override_latch_precedes_selection_io_and_clap_errors_are_redacted`、`diagnostic_overrides_require_the_dry_run_latch` |
| CFG-AUTH-A33 | Agent 未知分支在列表报告路径被测试 | `agent_entries` 注入未注册 Agent | `AGENT_UNREGISTERED`、路径 `agents.mystery`、不探测 | IMPLEMENTED（单元） | `cli::tests::agents_list_reports_an_unregistered_table_member_without_probing_it` |
| CFG-AUTH-A34 | 门禁基线原始 stdout 字节兼容 | 隔离 Git+策略 fixture 执行 `gate --json` | stdout 与前任 `5984036` 固定夹具逐字节一致（仅项目路径、项目 ID、revision、fixture 所属策略指纹四个替换） | IMPLEMENTED | `predecessor_gate_stdout_is_byte_compatible` |
| CFG-AUTH-A35 | Policy、解析与列表共用同一次 Registry 读取 | 检查后替换磁盘 `MODEL_REGISTRY.yaml` | `pipeline` 解析与生产 `profiles_report` 列表都用 `Policy.checked_registry`：磁盘有合法 Registry 但检查结果无时失败关闭于 `registry`；检查结果有时即使磁盘被替换仍进入授权判定 | IMPLEMENTED（单元） | `cli::tests::resolution_and_listing_reuse_the_inspected_registry` |

## B. 授权记录绑定（4A-4，设计，待批准）

| ID | 规则 | 输入 | 期望 | 状态 |
|---|---|---|---|---|
| CFG-AUTH-B01 | 记录 schema/version 固定 | `schema = "agyflow.profile-authorization"`、`version = 1` | 其它值 → `AUTHORIZATION_RECORD_INVALID`，记录不生效 | DESIGNED |
| CFG-AUTH-B02 | 未知键/段一律拒绝 | `[roles]`、`sha256 = …` | `AUTHORIZATION_RECORD_INVALID`，不回显键名 | DESIGNED |
| CFG-AUTH-B03 | 记录内禁止自指 | 记录含 `digest`/`signature` | 同上（防止自引用与伪签名） | DESIGNED |
| CFG-AUTH-B04 | 目录与文件打开方式 | 符号链接记录目录/文件/中间分量、FIFO、>16 KiB、自定义相对目录 | `AUTHORIZATION_RECORD_INVALID`，不是「无记录」 | DESIGNED |
| CFG-AUTH-B05 | 记录 id 全目录唯一且是全局前置条件 | 两个文件同 `id`（即使 Profile 与 ROUTING 完全一致） | `AUTHORIZATION_RECORD_DUPLICATE`，整体 `NOT_AUTHORIZED`，无 `authorization_record` | DESIGNED |
| CFG-AUTH-B06 | 工作树内记录不生效 | 记录位于 `<project>/.agyflow/authorizations/` 或记录目录落在工作树内 | `AUTHORIZATION_RECORD_INVALID`；项目不能自授权 | DESIGNED |
| CFG-AUTH-B07 | Profile 指纹绑定 | 记录 `profile_fingerprint` ≠ E 的 Profile 指纹 | 该记录不覆盖任何槽位；`MISMATCH`；无其它记录则偏离槽位 `NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B08 | 策略指纹绑定 | `policy_fingerprint` ≠ 活动策略指纹 | 同上 | DESIGNED |
| CFG-AUTH-B09 | 约束集指纹绑定 | `constraints_fingerprint` ≠ `948fcf23…` | 同上 | DESIGNED |
| CFG-AUTH-B10 | 项目绑定与跨项目隔离 | `project_id` ≠ 当前项目 | 结构合法的跨项目记录被忽略（不报 `MISMATCH`、不参与覆盖/歧义）；通配符被结构校验拒绝；复制到另一项目不生效 | DESIGNED |
| CFG-AUTH-B11 | 工作树绑定 | 记录含 `worktree_id` 且不等于 §4.2 派生的当前工作树 ID | 不覆盖当前工作树；`AUTHORIZATION_RECORD_MISMATCH`；不产生隐式跨工作树授权；仅当满足 §9.1 优先级 2 的 B36(f) 条件（唯一候选与信封 `id`/`sha256` 一致且无其它记录失败）时 Runtime v2 唯一映射 `WORKTREE_CONFIG_MISMATCH`，否则落入优先级 3 `ROUTE_UNAUTHORIZED` | DESIGNED |
| CFG-AUTH-B12 | 工作树缺省语义与共享派生 | 记录无 `worktree_id`；以及同一仓库的 linked worktree | 缺省仅对同一 `project_id` 的所有工作树生效，绝不跨项目；§4.2 规定 AgyFlow `Project.root` 与 Runtime v2 canonical `worktree` 用同一域分隔 SHA-256 派生，同工作树子目录相同、linked worktree 不同 | DESIGNED |
| CFG-AUTH-B13 | 到期即失效 | `now ≥ expires_at + 60s` | `AUTHORIZATION_RECORD_EXPIRED`，槽位退回基线 | DESIGNED |
| CFG-AUTH-B14 | 未生效不得提前使用 | `now < not_before − 60s` | `AUTHORIZATION_RECORD_NOT_YET_VALID` | DESIGNED |
| CFG-AUTH-B15 | 有效期上限 | `expires_at − not_before > 90 天` | `AUTHORIZATION_RECORD_INVALID` | DESIGNED |
| CFG-AUTH-B16 | 撤销条目生效且 id 不可复用 | `revoked.toml` 含该 `id` 且记录文件仍存在；撤销后重新授权 | 该现有记录报 `AUTHORIZATION_RECORD_REVOKED`，槽位退回基线；`id` 不可复用，重新授权必须用新 `id`（流程约束） | DESIGNED |
| CFG-AUTH-B17 | 撤销条目不可冲突 | 同 `id` 两条撤销或撤销文件格式非法 | `AUTHORIZATION_RECORD_INVALID`，整体失败关闭 | DESIGNED |
| CFG-AUTH-B18 | 删除丢失覆盖但不等同 `REVOKED` 诊断 | 记录文件被删除（无/有历史撤销条目） | 覆盖丢失、槽位退回基线；因不存在可识别记录，**不产生** `AUTHORIZATION_RECORD_REVOKED`；撤销条目只保留禁复用作用 | DESIGNED |
| CFG-AUTH-B19 | 槽位集合封闭 | `roles = ["R9_FINAL_AUDITOR"]` | `AUTHORIZATION_RECORD_INVALID` + `ROLE_NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B20 | 槽位不得重复 | `roles = ["R3…","R3…"]` | `AUTHORIZATION_RECORD_INVALID` | DESIGNED |
| CFG-AUTH-B21 | 覆盖槽位的主模型可偏离 ROUTING | 记录覆盖 R3/R4，Profile 主模型使用另一条 Registry 已授权路由（回退链不变） | `AUTHORIZED`，信封回显唯一贡献记录的 `authorization_record` | DESIGNED |
| CFG-AUTH-B22 | 未覆盖槽位主模型仍须等值 | 记录只覆盖 R3/R4 | R0/R2/R7/R8 的主模型仍须与 ROUTING 相等 | DESIGNED |
| CFG-AUTH-B23 | 重叠记录全局歧义，不被基线匹配短路 | 两条生效记录覆盖 R3；即使 Profile R3 主模型等于 ROUTING.primary | 整体 `AUTHORIZATION_RECORD_AMBIGUOUS`，`NOT_AUTHORIZED`，无 `authorization_record` | DESIGNED |
| CFG-AUTH-B24 | 禁止多记录授权 | 两条生效记录分别覆盖 R3/R4（不重叠），Profile 两个槽位都偏离 | 整体 `AUTHORIZATION_RECORD_AMBIGUOUS`，`NOT_AUTHORIZED`，不允许多条记录共同授权 | DESIGNED |
| CFG-AUTH-B25 | validation 是最终有效绑定上的全局强制门 | 最终 `E` 在 M1–M10 任一失败（如 M1 违反、R8 独立性、M4 回退链、M5 scope、M6 Provider 排除、effort 冲突）+ 匹配记录 | `NOT_AUTHORIZED`；记录不得把最终绑定 validation 失败改写成 `AUTHORIZED`；M1–M10 在记录覆盖后的最终 `E.roles` 上完整求值，不沿用 ROUTING 原始路由结论 | DESIGNED |
| CFG-AUTH-B26 | 记录不放宽 M1 | 记录覆盖 R0，Profile R0 `agent = "opencode"` | `CONTROLLER_EXCLUSIVITY_VIOLATION` + `NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B27 | 记录不放宽 M2 | 记录覆盖 R2，Profile R2 `effort = "low"` | `EFFORT_CONSTRAINT_CONFLICT` + `NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B28 | 记录不放宽 Registry 授权 | 记录覆盖槽位但 key 的 scope 不含该槽位 | `MODEL_NOT_AUTHORIZED_FOR_ROLE` + `NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B29 | 记录不放宽 Provider 排除 | key 属排除 Provider | `PROVIDER_EXCLUDED` + `NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B30 | 记录不放宽独立性 | 记录覆盖 R8，最终有效绑定中 R8 与最终 R3 同 Agent（按最终绑定而非 ROUTING 原始路由重算） | `REVIEWER_NOT_INDEPENDENT` + `NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B31 | 覆盖禁令不受记录影响 | 有记录 + `--role-model` | 仍 `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION` | DESIGNED |
| CFG-AUTH-B32 | 记录按判定影响指纹且单记录进入信封 | 同一 Profile，有/无记录；两条不同记录产生同一判定；恒等 Profile | 判定不同 → `effective_fingerprint` 不同；同一判定 → 指纹相同，信封只携带一条 `authorization_record.sha256` 且随记录字节不同；恒等 Profile 无贡献记录则键缺失（不写 `null`） | DESIGNED |
| CFG-AUTH-B33 | 记录不产生绑定 | 有效记录 + 谓词通过 | `binding = NOT_BOUND`、`launch = BLOCKED`、`gate = DENY` + `PROFILE_UNBOUND` | DESIGNED |
| CFG-AUTH-B34 | 无生效记录/无贡献时键缺失 | 无记录或恒等 Profile | `authorization_record` 缺键，不写 `null` | DESIGNED |
| CFG-AUTH-B35 | 记录不放宽回退链等值 | 记录覆盖 R3，最终有效绑定回退 key 序列与 ROUTING 不同 | `FALLBACK_UNAUTHORIZED` / `PROFILE_NOT_AUTHORIZED`（M4 在最终绑定上不可放宽） | DESIGNED |
| CFG-AUTH-B36 | TOCTOU 与 Runtime v2 全记录集复核（每例恰好一个期望 reason） | (a) 信封摘要对应记录字节在校验后被改动；(b) `effective_config_fingerprint` 与重算不一致；(c) 基线 Profile（无 `authorization_record`）校验后新增重叠记录或重复 `id` 记录；(d) 有贡献记录时校验后新增重叠/重复记录；(e) 校验后新增撤销/到期/未生效；(f) 仅记录 `worktree_id` 不匹配且唯一候选与信封 `id`/`sha256` 一致；(g) 请求 `worktree` 与有效配置绑定的 worktree 不一致（含基线 Profile 无记录） | Runtime v2 在派发事务内持有授权目录 `LOCK_SH`（§9.1.1）并在**单一一致快照**下重新读取**完整**记录集与 `revoked.toml`（评估、贡献筛选与摘要比较不得跨快照），重算最终绑定 M1–M10 与有效指纹，不得只重读贡献记录；优先级 1 指纹比较使用归一化 `F(E_rec, A_req)`，仅记录/工作树拒绝造成的 `authorization` 翻转不触发优先级 1；优先级 2 的 (f) 以应用 `worktree_match` 前的唯一候选 `contributors_candidate` 与信封 `id`/`sha256` 匹配为前提，而 (g) 是与候选记录无关的独立请求/绑定工作树不匹配条件（不要求候选或信封记录）；断言每条 `reasons == [唯一码]`：(a)(b) → `EFFECTIVE_CONFIG_MISMATCH`；(c)(d)(e) → `ROUTE_UNAUTHORIZED`；(f)(g) → `WORKTREE_CONFIG_MISMATCH`（不得同时报两个码）；七个记录码不进入 Runtime v1 词表 | BLOCKED |
| CFG-AUTH-B37 | 跨语言一致与码优先级 | Rust 与 Python 校验同一夹具（含 `INVALID > DUPLICATE > AMBIGUOUS > REVOKED > NOT_YET_VALID > EXPIRED > MISMATCH` 单记录主码、全局前置条件、最终绑定 M1–M10、共享 `worktree_id` 派生、同 `project_id` 与跨项目诊断范围、违规排序、删除不等同 `REVOKED` 诊断） | 同一 `authorization`、同一贡献记录摘要（若有）、同一 `worktree_id` 与同一违规码集合（按优先级与稳定排序） | DESIGNED |
| CFG-AUTH-B38 | Runtime v2 绑定重算出的唯一贡献记录、单快照与目录同步 | (a) 有贡献记录的授权省略信封 `authorization_record.sha256`；(b) 无贡献记录（基线/恒等或记录被拒绝，**不包括**仅 `worktree_id` 不匹配的唯一候选记录——该情形按 B36(f) 为 `WORKTREE_CONFIG_MISMATCH`）却携带 `authorization_record`；(c) 替换为另一条贡献记录（信封 `id`/`sha256` 与重算唯一贡献不同，即使两者 `effective_fingerprint` 相同）；(d1) 遵守锁协议的写入方在 Runtime 事务期间尝试修改/新增/删除授权记录或 `revoked.toml`（在授权目录 inode 上取 `LOCK_EX`、其祖先取 `LOCK_SH`），或创建/删除/重命名/替换路径上任一目录分量（预先把每个将变更目录项的当前存在父目录的完整祖先链取并集：变更父目录 `LOCK_EX`、仅祖先 `LOCK_SH`，按规范绝对路径原始字节字典序（祖先目录在其后代之前）自 `/` 向下逐分量执行：计划记录每个已存在目录的预期 device/inode，每个分量必须先经已持有计划锁且已核验的父目录 fd 以 `O_NOFOLLOW` 重新打开并核对 inode/普通目录与计划一致，才可对该分量阻塞取计划锁并复核路径；含**移动父目录先于祖先锁/旧 inode 计划交错**：第三写入方先持 `/cfg` `LOCK_EX` 将 `/cfg/a` 移至 `/cfg/z` 后释放，写入方取得并核验 `/cfg` 后重新打开 `/cfg/a` 发现 inode/路径与计划不符，必须在阻塞于该分量或更下层锁前释放全部已取锁并重算重试；若移动发生在共同祖先锁持有之后则因祖先锁冲突阻塞，旧 inode 句柄不得直接阻塞取锁，不形成循环等待）；跨父目录 rename 预先计算源/目标两条完整祖先链并集（源/目标父目录 `LOCK_EX`、其余祖先 `LOCK_SH`，祖先目录在其后代之前），按上述逐分量经已锁父目录核验后取完整集合，并持有至两项目录项落盘及两个目录 fsync，无法核对则失败关闭不执行 rename；(d2) 在 `R_snap` 读取后到 `G_now` 复核前，可观察到记录/撤销字节、目录项、目录缺失/存在状态或固定规范根路径的目录 inode/路径解析发生有效普通目录结构变化（默认别名 `$XDG_CONFIG_HOME` 的重指向不在固定根快照内，见 B40）（包括 `revoked.toml` 新增或修改，或授权目录/任一祖先被创建、删除、以普通目录替换）；(d3) 锁序反转与挂载域/拓扑稳定性三类交错：`(d3-i)` 同一共享命名空间内 `/cfg/a` 为 inode A、`/cfg/b` 为 inode B、`/cfg/b/auth` 是 A 的目录 bind mount，跨父目录写入方按规范路径序先对 A（`/cfg/a`）取 `LOCK_EX` 再等待 B，而 Runtime 以 `/cfg/b/auth` 为授权目录先持 B `LOCK_SH` 再等待 A `LOCK_SH`，双方在阻塞取锁处互等且不到达最终复核；`(d3-ii)` 两个不同挂载命名空间视图：A 为文件系统根，在写入方命名空间挂载于 `/cfg/a`、在 Runtime 命名空间挂载于 `/cfg/b/auth`，双方同见 B 于 `/cfg/b`，各自本地挂载表均满足 `root == /`、单挂载项与 `(dev,ino,mount_id)` 唯一，写入方计划可持 A `LOCK_EX` 等 B 而 Runtime 持 B `LOCK_SH` 等 A；`(d3-iii)` 预检后、阻塞取锁前在共享命名空间注入子树 bind mount 或重挂载 A 以在原稳定拓扑之后重新制造 `(d3-i)` 循环；另有 chroot/不同有效根或 overlay/union/FUSE/远程等无法证明单一路径与稳定挂载身份的视图 | 同一 `R_snap` 完成结构/重复/歧义门、唯一贡献记录筛选、生命周期/指纹/工作树检查与原始字节摘要核对；Runtime 从首次读取起对从固定锁定根 `/` 到授权目录路径上**全部已存在目录**（含授权目录，或缺失时的最近存在祖先及所有上层祖先）持有 `LOCK_SH` 并维持到全部派发持久化写入提交之后（目录缺失时取同步空快照，见 B39）。写入方按 §9.1.1 预先固定完整锁计划（锁集合、模式与每目录预期 device/inode）并按同一全序自 `/` 向下逐分量取锁：文件变更时授权目录 `LOCK_EX`、其祖先 `LOCK_SH`；目录分量创建/删除/替换时受影响父目录 `LOCK_EX`、其祖先 `LOCK_SH`（多级缺失在已持锁父目录下逐级创建，经已锁父目录 fd 以 `O_NOFOLLOW` 打开核验新建目录 inode/类型后取 `LOCK_EX`，持有此前全部锁到整条路径及各级 fsync）；每个分量必须先经已持锁且已核验父目录 fd 以 `O_NOFOLLOW` 重新打开核对 inode/普通目录与计划一致，才允许对该分量调用 `flock` 阻塞；若在取得共同祖先锁前发生父目录/祖先移动（含 `/cfg/a`→`/cfg/z` 后 `/cfg` 已释放的交错），重开该分量发现计划不符必须在阻塞于该分量或更下层锁前释放全部已取锁、重算计划重试；若移动发生在持有共同祖先锁后则因祖先 `LOCK_EX`/`LOCK_SH` 冲突阻塞；跨父目录 rename 预先计算源/目标两条完整祖先链并集（源/目标父目录 `LOCK_EX`、其余祖先 `LOCK_SH`，按规范绝对路径原始字节字典序（祖先目录在其后代之前））逐分量核验后取完整集合并持有至两个目录项落盘及两个目录均 fsync，取完全部锁后仍从 `/` 重新 `O_NOFOLLOW` 核对路径 inode 与目标目录项，无法核对顺序/路径或遇符号链接/错误类型则失败关闭不执行 rename，移动父目录与相反方向跨父目录 rename 均不得形成循环等待；只有位于固定规范授权路径上的父目录/祖先**保证**与 Runtime 已锁集合重叠，跨父目录 rename 的另一父目录若在授权路径之外不属于 Runtime 锁集合，但仍受写入方协议保护；位于授权路径上的写入方变更必须阻塞等待直至派发事务提交并释放共享锁后才可提交，不可能在事务窗口内落盘（含写入方先持祖先锁的交错，见 B39）。(d2) 中经从 `/` 重新 `O_NOFOLLOW` 遍历得到的有效普通目录结构/内容变化使 `G_now != G_snap` 时，必须在同一锁持有区间内回滚当前事务、不提交派发、释放锁后从步骤 1 完整重试；符号链接/非常规目录、锁 inode 不可核验、打开/路径核验失败或重试后持续不稳定则唯一失败原因 `ROUTE_UNAUTHORIZED`。非协作写入方绕过锁且在最后一次 `G_now` 之后提交的改动不属于本协议可检测保证（§3 信任边界内等价授权能力），文档与测试不得声称可检测。不得把第二次重读摘要与第一次决策配对；失败关闭且逐例恰好一个唯一 reason：省略摘要/无贡献携带/替换贡献（非同一记录原始字节摘要不一致）→ `ROUTE_UNAUTHORIZED`；若信封 `sha256` 与同 `id` 唯一记录在 `R_snap` 中的原始字节不一致 → 优先级 1 `EFFECTIVE_CONFIG_MISMATCH`；不得因指纹相同放行；(d3) 要求 Runtime 与全部写入方先处于同一可信部署描述符固定的**强制共享挂载域**（同一挂载命名空间 nsfs 身份与同一有效根身份，专用密封命名空间无 `CAP_SYS_ADMIN`/`CAP_SYS_CHROOT`、`no_new_privs` 与 seccomp/LSM/能力约束禁止 `mount`/`umount2`/`move_mount`/`open_tree`/`fsmount`/`mount_setattr`/`pivot_root`/`chroot`/`setns` 及新挂载/用户命名空间创建，拓扑从域创建到全部锁释放不可变）；首次阻塞取锁前、每次重试及最终复核必须核对当前命名空间/有效根/密封限制与可信域描述符一致，不一致或无法证明即失败关闭（`(d3-ii)` 跨命名空间/不同根即使各自本地表合法也必须在阻塞前拒绝；`(d3-iii)` 挂载注入被密封约束阻止，任何可检测密封/域/挂载变化在继续阻塞/提交前失败关闭）。在该域内再执行单路径 inode 拓扑校验（`statx` mount ID 与 `/proc/self/mountinfo`：每个挂载项 `root == /`、同一超级块 `major:minor` 不得多个挂载项、路径/锁计划不得重复 `(st_dev,st_ino,mount_id)`；`(d3-i)` 子树 bind mount 因 `root != /`/重复 inode 在取锁前拒绝）；任一违规、接口不可读、chroot/不同有效根或 overlay/union/FUSE/远程等无法证明单一路径与稳定挂载身份的锁路径均失败关闭（Runtime 唯一 `ROUTE_UNAUTHORIZED`，写入方不执行变更），命名空间/有效根/mount 身份纳入 `G_snap` 与写方最终复核；不得仅靠 `O_NOFOLLOW`/canonical path 或本地 mountinfo 看似一致放行别名、跨挂载视图或可变命名空间拓扑；目录校验只证明被锁目录 inode 单路径与锁序，不宣称普通文件无硬链接别名或 backing path 无别名（授权文件经已锁目录 dirfd 读取并纳入快照摘要，绕过目录锁的硬链接/直接写入属于非协作写者信任边界）。夹具（注入挂载表/`statx`/nsfs/能力与密封探测，并在平台支持时以隔离共享密封域/独立挂载命名空间/chroot 真实夹具复核）必须覆盖 `(d3-i)`、`(d3-ii)`、`(d3-iii)` 与不可验证密封/域描述符/挂载类型，断言全部在阻塞取锁前失败关闭、写入方无变更且无锁等待 | BLOCKED |
| CFG-AUTH-B39 | 授权目录（或其默认父目录）缺失时的基线请求、同步空快照与写入方先持锁交错 | 无 `authorizations/` 目录（或默认 `$XDG_CONFIG_HOME/agyflow/` 尚未创建）的基线 Profile（无记录、无 `authorization_record`）；事务期间协作写入方尝试创建该目录；**写入方先持 `$XDG_CONFIG_HOME` `LOCK_EX`（`agyflow/` 尚缺失）并创建 `agyflow/` 后继续持锁、Runtime 此时才启动**的交错；以及相反顺序（Runtime 先运行，写入方随后创建授权目录/中间目录） | §3 将缺失目录视为空记录集；§9.1.1 要求 Runtime 从固定锁定根 `/` 向下对路径上全部已存在目录（缺失时包括 `$XDG_CONFIG_HOME` 等所有上层祖先）持 `LOCK_SH` 并形成同步空快照 `G_snap`（缺失标志），不是打开失败；基线按正常空记录集路径完成判定（worktree 不匹配时按 B36(g)），不因缺少目录报 `ROUTE_UNAUTHORIZED`。写入方创建任一缺失目录分量前必须在将变更目录项的当前存在父目录 inode 上取 `LOCK_EX` 并持有至整条路径创建/fsync 完成；因此写入方先持 `$XDG_CONFIG_HOME` `LOCK_EX` 时，Runtime 从 `/` 向下加锁必在同一 inode 上阻塞直至写入方释放并完成，不能只锁新出现的 `agyflow/` 绕过；Runtime 先持锁时写入方必须阻塞至派发提交后。`G_now` 发现有效普通目录从缺失变存在/反向或 ancestry 发生有效普通目录替换则回滚并完整重试；符号链接/错误类型、打开/锁/路径核验失败或持续不稳定 → 唯一 `ROUTE_UNAUTHORIZED`。已存在路径分量为符号链接或错误类型仍失败关闭为 `ROUTE_UNAUTHORIZED` | BLOCKED |
| CFG-AUTH-B40 | 默认根符号链接别名在事务中重指向时的固定目标语义 | 默认 `$XDG_CONFIG_HOME` 通过独立别名父目录 `/alias` 下的符号链接 `/alias/current -> /cfg/A` 指向规范目录 A（别名父目录 `/alias` 不在 A 的规范路径链上）；事务开始 `canonicalize` 并固定 A；事务运行中别名重指向规范目录 B（B 含不同记录/撤销），随后执行 `G_now`/提交 | 事务开始时解析出的规范目标 A 在本次命令/派发事务内固定（pinned）：Runtime 的锁集合、`R_snap`、`G_snap`、`G_now` 与提交只属于 A，不重新解析 `$XDG_CONFIG_HOME`，不读取 B 的记录或把 B 与 A 快照配对；别名符号链接本体及其父目录 `/alias` 等不在固定规范目标路径上的目录不在锁定/复核链（若某别名父目录同时是固定规范路径 A 的祖先，则作为 A 的祖先已被锁与复核），重指向不改变在途事务，下一事务重新 `canonicalize` 并从 B 读取。不声称检测别名重指向；须在规范 §3/§9.1.1 明示该固定语义 | BLOCKED |

## C. 覆盖缺口与阻塞

| 项 | 状态 | 说明 |
|---|---|---|
| 实际记录文件 | 未创建 | 需另行批准；本批次只有规范与矩阵 |
| 授权入口变更 | 未进行 | 需另行批准 |
| 追加错误码 | 未实现 | 七个 `AUTHORIZATION_RECORD_*` 码需批准后一次性 append-only 写入 Schema §8.1；Runtime v1 兼容映射见规范 §11，不进入 Runtime 封闭词表 |
| Runtime 事务内复核 | BLOCKED | 契约 v2 + `allow_oma_patch`；必须复核完整记录集（含基线无摘要）并逐失败输出唯一 v2 reason |
| 跨语言黄金向量夹具 | DESIGNED | 实现批次加入 `tests/` 与 `VALIDATION_EVIDENCE` |
| `config authorize show` | 未决 | 见规范 §14 |

## D. 复审记录

| 轮次 | 范围 | 结论 | P1/P2 |
|---|---|---|---|
| A1（Codex CLI，`2e2fe6e`/Slurm `3558170`） | 4A-3.4 代码 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；4 P2（选择 pin 重读、路径跟随符号链接、无覆盖输出/覆盖 provenance、4A-4 谓词歧义/多记录）+ 3 P3（全局配置错误覆盖、脱敏/闩锁证据、弱回归断言） |
| 第二轮（Codex CLI，`ca965bf`/Slurm `3558527`） | 4A-3.4 A1 修复轮 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；4 P2（`profiles list` 第二读竞态、自定义 Profile 路径 `.`/`..` 原始字节校验、最终绑定 M1–M10 与 Runtime v2 全记录集复核、共享 `worktree_id` 派生与唯一 v2 reason）+ 4 P3（全局配置错误/报告兼容措辞、畸形覆盖先报语法未先报闩锁、缺少前任原始 stdout 夹具、B16/B18 删除与 `REVOKED` 区分） |
| 第三轮（Codex CLI，`e516657`/Slurm `3558606`） | 4A-3.4 第二轮修复轮 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；3 P2（Registry 校验后重读影响解析/列表、优先级 1 指纹掩盖 B36(c)–(f) 唯一 reason、Runtime v2 必须绑定重算贡献记录的存在性/`id`/`sha256`）+ 3 P3（第二轮配置/闩锁关闭确认、断言/词表关闭确认、枚举前删除/中间 `/./`/文档对齐） |
| 第四轮（Codex CLI，`e3a9e3f`/Slurm `3558666`） | 4A-3.4 代码 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；2 P2（仅 worktree 不匹配候选的优先级 2 定义、Runtime v2 单次一致快照）+ 1 P3（测试计数） |
| 第四轮修复轮（文档-only `6a9884f`） | 上述 2 P2 + 1 P3：规范 §6/§9.1、矩阵 B36/B38 与计数 | 已修订 | 第五轮复审对象 |
| 第五轮（Codex CLI，`6a9884f`/Slurm `3558666`） | 4A-3.4 代码 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；2 P2（请求/绑定工作树不一致缺独立优先级 2 条件；撤销/记录在最终检查后至提交前无同步窗口）+ 2 P3（台账滞后、测试计数已闭合） |
| 第五轮修复轮（文档-only `d585e03`） | 上述 2 P2 + 台账：规范 §9.1.1 目录 `LOCK_SH`/`LOCK_EX` 同步与快照代贯穿至提交、优先级 2 (i)/(ii) 独立条件、B11 限定 B36(f)、新增 B36(g)、B38(d) 覆盖提交前撤销 | 修订完成 | 已由第六轮复审 |
| 第六轮（Codex CLI，`d585e03`/Slurm `3558666`） | 4A-3.4 代码 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；3 P2（目录路径本身替换未纳入同步且 B38(d) 对 `G_now` 后非协作改动作出不可证明保证；§3 缺失目录空快照与 §9.1.1 打不开即拒绝冲突；需矩阵覆盖缺失目录基线）+ 1 P3（选择报告开头仍称待第五轮） |
| 第六轮修复轮（文档-only，已由第七轮复审） | 上述 3 P2 + 1 P3：规范 §3/§9/§9.1.1 增加锚点目录 `LOCK_SH`/`LOCK_EX` 同步目录创建/删除/替换、缺失目录锚点锁下同步空快照并明确协作/非协作可证明边界；优先级 3 明列目录/路径/锁失败；B38(d) 拆为 (d1) 协作写入方必须阻塞等待与 (d2) `G_now` 前可观察变动必须回滚重试；新增 B39 缺失目录基线；选择报告状态同步 | 修订完成 | 已由第七轮复审（见下） |
| 第七轮（Codex CLI，`3dfdda8`/Slurm `3558666`） | 4A-3.4 代码 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；2 P2（目录同步仍可被“写入方先持上层 `LOCK_EX` 创建父目录、Runtime 后启动只锁新下层目录”交错绕过；`G_now` 发现目录替换时“直接 `ROUTE_UNAUTHORIZED`”与“有效替换回滚重试”规则冲突）+ 1 P3（`DEVELOPMENT_STATE` 两行审查历史止于第五轮） |
| 第七轮修复轮（文档-only，已由第八轮复审） | 上述 2 P2 + 1 P3：规范 §3/§9/§9.1.1 改用固定锁定根 `/` 并对从 `/` 到授权目录路径上全部已存在目录按自上而下顺序持 `LOCK_SH`；写入方同样自 `/` 向下在将变更目录项父目录取 `LOCK_EX`，覆盖创建缺失中间目录与写入方先持锁交错；明确分类“有效普通目录结构/内容变化 → 回滚并完整重试”与“符号链接/错误类型/锁或路径核验失败/持续不稳定 → `ROUTE_UNAUTHORIZED`”；B38(d1)/(d2) 同步；B39 增加写入方先持锁交错；`DEVELOPMENT_STATE` 补第六、七轮历史 | 修订完成（提交 `761eaf9`） | 已由第八轮复审（见下） |
| 第八轮（Codex CLI，`761eaf9`/Slurm `3558666`） | 4A-3.4 代码 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；2 P2（默认根 `$XDG_CONFIG_HOME` 可为符号链接，事务中被重指向另一规范目录时旧目标复核通过、未定义固定目标语义或覆盖别名；跨父目录 rename 需同时锁两个父目录但缺确定性取锁顺序，反向 rename 可死锁）；已确认第七轮写入方先持锁交错、`G_now` 有效变动回滚/安全失败分类、台账 P3 闭合 |
| 第八轮修复轮（文档-only，已由第九轮复审） | 上述 2 P2：规范 §3/§9.1.1 明确默认 `canonicalize($XDG_CONFIG_HOME)` 结果在单次命令/派发事务内固定（pinned），别名重指向不切换/不混用授权源，后续事务重新解析，不声称检测别名重指向；写入方跨父目录 rename 在 rename 前同时取得源/目标两个父目录 inode `LOCK_EX`，按规范绝对路径原始字节字典序（前缀目录在前）依次获取并持有至两项落盘及两个目录 fsync，无法核对则失败关闭；B38(d1)/(d2) 同步，新增 B40（别名重指向固定目标语义） | 修订完成（提交 `ea42146`） | 已由第九轮复审（见下） |
| 第九轮（Codex CLI，`ea42146`/Slurm `3558666`） | 4A-3.4 代码 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；1 P2（跨父目录 rename 双父目录锁仍有移动父目录死锁：第三写入方可只锁 `/cfg` 重命名 `/cfg/a` 到 `/cfg/z`，与正在分别获取两个移动父目录锁的写入方形成循环等待；B38(d1) 还误写“前缀目录在祖先之前”且夸大授权路径外父目录必与 Runtime 锁重叠）+ 1 P3（B40 别名父目录总在锁链外的措辞需限定独立别名父目录） |
| 第九轮修复轮（文档-only，已由第十轮复审） | 上述 1 P2 + 1 P3：规范 §9.1.1 写入方规则改为任何变更前预先计算所有受影响父目录的完整祖先链并集，一次性确定模式（变更父目录 `LOCK_EX`、仅祖先 `LOCK_SH`，冲突取 `LOCK_EX`），按规范绝对路径原始字节字典序（祖先目录在其后代之前）取完整集合、取锁后从 `/` 重新核对 inode 路径，发现有效变化释放全部重试/安全失败关闭；跨父目录 rename 保护两条完整祖先链并明确移动父目录交错不形成循环等待；明确仅位于固定规范授权路径上的父目录/祖先保证与 Runtime 锁集合重叠，路径外父目录仅受写入方协议保护；B38(d1) 同步并修正为“祖先目录在其后代之前”；B40 与 §3/§9.1.1 限定独立别名父目录，说明若别名父目录恰为规范路径祖先则已被锁/复核 | 修订完成（提交 `81a8bda`） | 已由第十轮复审（见下） |
| 第三轮修复轮（`7633e3e`/Slurm `3558666`） | 上述 3 P2 + 3 P3 + 规范 §9.1/§10 + 矩阵 B36/B38 + 文档对齐 | 修复已由完整 Slurm `3558666` 验证（92 单元 / 47 CLI / 3 退出码 / 34 Python，binary `e94baac3…ffa6`，manifest `45557c92…f047`）；中间 Clippy 失败作业 `3558654` 由 `7633e3e` 修复 | 第四轮已复审（见上） |
| 第十轮（Codex CLI，`81a8bda`/Slurm `3558666`） | 4A-3.4 代码 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；1 P2（移动父目录死锁仍可在旧 inode 计划窗口发生：写入方在取得共同祖先锁前观察到 `/cfg/a`=A、`/cfg/b`=B，第三写入方持 `/cfg` `LOCK_EX` 将 `/cfg/a` 移到 `/cfg/z` 后释放，写入方按旧计划直接对已打开 A 阻塞等待 B，另一写入方按新路径先锁 B 再等待 A，均未到达最终复核）+ 2 P3（§3 打开规则仍缺独立别名父目录限定；`AGYFLOW_BATCH4A_REMAINING_WORK_REPORT.md` 的 4B 第四轮复审状态与 `DEVELOPMENT_STATE.md` 待复审台账不一致） |
| 第十轮修复轮（文档-only，已由第十一轮复审） | 上述 1 P2 + 2 P3：规范 §3 打开规则补齐独立别名父目录/符号链接不额外加锁且不声称检测重指向（同时是规范路径祖先的别名父目录已锁/复核）；§9.1.1 写入方规则改为预先固定锁计划并记录每个已存在目录预期 device/inode，自 `/` 向下逐分量必须经已持有计划锁且已核验的父目录 fd 以 `O_NOFOLLOW` 重新打开、核对 inode/普通目录与计划一致后才允许对该分量 `flock` 阻塞，任何取锁前路径/父目录变化必须在阻塞于该分量或更下层锁前释放全部已取锁并重算重试（绝不对旧 inode/旧句柄直接阻塞），多级缺失新建目录同样经已锁父目录打开核验再取 `LOCK_EX`，取得完整集合后保留最终 `/` 重核；跨父目录 rename 明确移动发生在共同祖先锁前（如 `/cfg` `LOCK_EX` 移动 `/cfg/a`→`/cfg/z` 后释放）时重开分量发现不符即释放重试，移动发生在持锁后因祖先锁冲突阻塞，消除旧 inode 循环等待；B38(d1) 同步增加移动父目录先于祖先锁/旧 inode 计划交错。4B 状态单独文档变更按复查证据对齐（隔离候选 `28b5357`、Slurm 测试 `3558833` 81/81 与集成 `3558834` PASS、第四轮 `AMEND_REQUIRED` 已修、待第五轮） | 修订完成（`a957b85`/`52b2965`，4B 文档另见下） | 已由第十一轮复审（见下） |
| 第十一轮（Codex CLI，`730c54c`/Slurm `3558666`） | 4A-3.4 代码 + 4A-4 规范/矩阵 | `AMEND_REQUIRED` | 0 P1；1 P2（bind mount 可反转 inode 锁序：`/cfg/a`=A、`/cfg/b`=B、`/cfg/b/auth` bind mount A；跨父目录写入方先锁 A 等 B，Runtime 经 `/cfg/b/auth` 先锁 B 等 A，拓扑稳定、`O_NOFOLLOW`/父 inode 核对均通过）；已确认第十轮移动父目录旧 inode 计划交错闭合、§3 别名限定与 B40 闭合；P3 4B 台账需记录第五轮 `AMEND_REQUIRED` 及后续候选证据 |
| 第十一轮修复轮（文档-only，已由第十二轮复审） | 上述 1 P2 + 4B 台账：规范 §3/§9.1.1 增加单路径 inode 拓扑强制校验（单一路径/挂载项；`statx` mount ID 与 `/proc/self/mountinfo` 验证 `root == /`、同超级块不得重复挂载、计划/路径不得重复 `(dev,ino,mount_id)`；不可读/违规失败关闭；mount 身份纳入 `G_snap` 与最终复核；安全失败 `ROUTE_UNAUTHORIZED`），B38 新增 (d3) 交错与断言；4B 状态按隔离候选 `28b5357`/`aee8bb0`/`186df95`/`e27bc9e`/`c7f149f`/`abc0c1f`、Slurm 测试 `3558833`/`3559017`/`3559024`/`3559143`/`3559293`/`3559389`（最终 151/151）与集成 `3558834`/`3559019`/`3559026`/`3559145`/`3559294`/`3559390`（最终 PASS，evidence SHA-256 `f4d25d78466e4ed562549d112907fe29e4342cf2a5cf0e1a9288f27446151ea1`）及第六至第八轮 `AMEND_REQUIRED`、第九轮对 `abc0c1f` 的 `ACCEPT`（隔离只读候选/未激活）对齐 | 修订完成（规范/矩阵提交 `22d4923`；4B 台账提交 `f8dced1`） | 已由第十二轮复审（见下） |
| 第十二轮（Codex CLI，`f8dced1`/`7633e3e`/Slurm `3558666`） | 4A-3.4 代码 + 4A-4 规范/矩阵 + 4B 台账 | `AMEND_REQUIRED` | 0 P1；1 P2（原 bind mount 已在稳定共享命名空间拒绝，但不同挂载命名空间/不同有效根视图可反转 inode 锁序，且预检后注入挂载可重建原循环；每个参与者本地挂载表均看似合法；要求所有参与者共享受强制挂载命名空间与有效根、拓扑保持至释放锁或容忍别名的锁协议，并扩展 B38 覆盖两种调度；明确目录校验不证明公共 chroot 视图或普通文件/overlay backing 无别名）+ 1 P3（`VALIDATION_EVIDENCE` 缺 Track B 第五轮结论与作业 `3559017`/`3559019`/`3559024`/`3559026`；CLI 覆盖与 Profile 选择报告仍称第十一轮待复审）。已确认第十轮/第十一轮闭合项与 4A-3.4 代码无阻塞缺陷 |
| 第十二轮修复轮（文档-only，待第十三轮复审） | 上述 1 P2 + 1 P3：规范 §3/§9.1.1 增加强制共享密封挂载域（可信启动描述符固定挂载命名空间 nsfs 身份与有效根，专用私有命名空间无 `CAP_SYS_ADMIN`/`CAP_SYS_CHROOT`、启用 `no_new_privs`、seccomp/LSM/能力丢弃禁止 `mount`/`umount2`/`move_mount`/`open_tree`/`fsmount`/`mount_setattr`/`pivot_root`/`chroot`/`setns` 及 `CLONE_NEWNS`/`CLONE_NEWUSER` 命名空间创建，拓扑自域创建至全部锁释放不可变；首次阻塞取锁前、每次重试与最终复核核对域/根/密封限制，不可验证或失败关闭）；域内保留单路径 inode 拓扑校验（挂载项 `root == /`、超级块无重复挂载项、计划/路径不重复 `(dev,ino,mount_id)`）；`G_snap`/写入方复核纳入域/根/mount 身份，`G_now` 域/密封/挂载变化 → 唯一 `ROUTE_UNAUTHORIZED`；边界明确目录校验不证明普通文件无硬链接别名或 overlay backing 无别名，overlay/union/FUSE/远程或无法验证共享域一律失败关闭；B38(d3) 扩展为 `(d3-i)` 同命名空间 bind mount、`(d3-ii)` 双挂载命名空间视图、`(d3-iii)` 预检后挂载注入及 chroot/不同有效根/overlay 等并更新夹具断言；同时补齐 `VALIDATION_EVIDENCE` 第五轮结论与作业 `3559017`/`3559019`/`3559024`/`3559026` 及 CLI 覆盖/Profile 选择报告状态 | 修订完成 | 待独立 Codex CLI 第十三轮重审；通过前不得记为 `ACCEPT*` |
