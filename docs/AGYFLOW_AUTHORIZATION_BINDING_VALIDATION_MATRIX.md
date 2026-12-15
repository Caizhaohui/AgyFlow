# 授权绑定验证矩阵（Batch 4A-4）

本矩阵把 [授权记录规范](AGYFLOW_AUTHORIZATION_RECORD_SPEC.md) 的每条绑定规则映射到**可执行的验证断言**。状态说明：

| 状态 | 含义 |
|---|---|
| `IMPLEMENTED_VERIFIED` | 已实现并有通过的 Slurm 验证证据 |
| `IMPLEMENTED` | 已实现，证据见本文件「A 部分」 |
| `DESIGNED` | 规范已冻结，实现未开始（需批准） |
| `BLOCKED` | 依赖 Runtime 或另行批准 |

A 部分是 4A-3.4 已落地的授权前置（覆盖禁令、Profile 指纹、选择绑定、诊断与门禁分离）。B 部分是 4A-4 记录绑定。

## A. 已落地的授权前置（4A-3.4）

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
| CFG-AUTH-A18 | 未选择 Profile 时门禁不变 | 无选择、无覆盖 | `blockers` 与 4A-3.3 逐字节一致 | IMPLEMENTED | `authorization_commands_never_accept_overrides` |
| CFG-AUTH-A19 | 诊断 PASS ≠ 授权 | `config validate` 成功 | `binding = NOT_BOUND`，`pending = ["BIND"]` | IMPLEMENTED | `config_validate_runs_the_full_pipeline` |
| CFG-AUTH-A20 | 覆盖语法单一词表 | 8 个非法覆盖用例 | 码与归一化路径固定，不回显原值 | IMPLEMENTED | `diagnostic_overrides_use_one_error_vocabulary` |
| CFG-AUTH-A21 | RESOLVE 阶段失败结构化 | 删除 `MODEL_REGISTRY.yaml` | `stage = RESOLVE`、`pending = ["AUTHORIZE","BIND"]` | IMPLEMENTED | `resolve_stage_and_explain_indices_fail_closed` |
| CFG-AUTH-A22 | explain 越界下标失败 | `fallbacks.9` / 对象子树 | `CONFIG_FIELD_UNKNOWN`，退出 2 | IMPLEMENTED | `explain_rejects_out_of_range_indices` |
| CFG-AUTH-A23 | 列表不声称授权 | `profiles list` | `selected`/`allowed_for_project` 真实；顶层 `NOT_AUTHORIZED` | IMPLEMENTED | `profiles_list_reports_selection_state` |
| CFG-AUTH-A24 | doctor 诊断不声称绑定 | `doctor --profile standard` | `DIAGNOSTIC_ONLY`、`launch = BLOCKED` | IMPLEMENTED | `doctor_reports_a_profile_as_diagnostic_only` |

## B. 授权记录绑定（4A-4，设计）

| ID | 规则 | 输入 | 期望 | 状态 |
|---|---|---|---|---|
| CFG-AUTH-B01 | 记录 schema/version 固定 | `schema = "agyflow.profile-authorization"`、`version = 1` | 其它值 → `AUTHORIZATION_RECORD_INVALID`，记录不生效 | DESIGNED |
| CFG-AUTH-B02 | 未知键/段一律拒绝 | `[roles]`、`sha256 = …` | `AUTHORIZATION_RECORD_INVALID`，不回显键名 | DESIGNED |
| CFG-AUTH-B03 | 记录内禁止自指 | 记录含 `digest`/`signature` | 同上（防止自引用与伪签名） | DESIGNED |
| CFG-AUTH-B04 | 目录与文件打开方式 | 符号链接记录目录/文件、FIFO、>16 KiB | `AUTHORIZATION_RECORD_INVALID`，不是「无记录」 | DESIGNED |
| CFG-AUTH-B05 | 记录 id 全目录唯一 | 两个文件同 `id` | `AUTHORIZATION_RECORD_DUPLICATE`，整体 `NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B06 | 工作树内记录不生效 | 记录位于 `<project>/.agyflow/authorizations/` | `AUTHORIZATION_RECORD_INVALID`；项目不能自授权 | DESIGNED |
| CFG-AUTH-B07 | Profile 指纹绑定 | 记录 `profile_fingerprint` ≠ E 的 Profile 指纹 | 该记录不覆盖任何槽位；无其它记录则 `NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B08 | 策略指纹绑定 | `policy_fingerprint` ≠ 活动策略指纹 | 同上 | DESIGNED |
| CFG-AUTH-B09 | 约束集指纹绑定 | `constraints_fingerprint` ≠ `948fcf23…` | 同上 | DESIGNED |
| CFG-AUTH-B10 | 项目绑定 | `project_id` ≠ 当前项目 | 同上；通配符被结构校验拒绝 | DESIGNED |
| CFG-AUTH-B11 | 工作树绑定 | 记录含 `worktree_id` 且不匹配 | 同上 | DESIGNED |
| CFG-AUTH-B12 | 工作树缺省语义 | 记录无 `worktree_id` | 对项目所有工作树生效（含 linked worktree） | DESIGNED |
| CFG-AUTH-B13 | 到期即失效 | `now ≥ expires_at + 60s` | `AUTHORIZATION_RECORD_EXPIRED`，槽位退回 `route_ok` | DESIGNED |
| CFG-AUTH-B14 | 未生效不得提前使用 | `now < not_before − 60s` | `AUTHORIZATION_RECORD_NOT_YET_VALID` | DESIGNED |
| CFG-AUTH-B15 | 有效期上限 | `expires_at − not_before > 90 天` | `AUTHORIZATION_RECORD_INVALID` | DESIGNED |
| CFG-AUTH-B16 | 撤销生效 | `revoked.toml` 含该 `id` | `AUTHORIZATION_RECORD_REVOKED`，槽位退回 `route_ok` | DESIGNED |
| CFG-AUTH-B17 | 撤销条目不可冲突 | 同 `id` 两条撤销 | `AUTHORIZATION_RECORD_INVALID` | DESIGNED |
| CFG-AUTH-B18 | 删除等价撤销 | 记录文件被删除 | 与 B16 相同判定 | DESIGNED |
| CFG-AUTH-B19 | 槽位集合封闭 | `roles = ["R9_FINAL_AUDITOR"]` | `AUTHORIZATION_RECORD_INVALID` + `ROLE_NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B20 | 槽位不得重复 | `roles = ["R3…","R3…"]` | `AUTHORIZATION_RECORD_INVALID` | DESIGNED |
| CFG-AUTH-B21 | 覆盖槽位的主模型可偏离 ROUTING | 记录覆盖 R3/R4，Profile 主模型使用另一条 Registry 已授权路由（回退链不变） | `AUTHORIZED`，信封回显 `authorization_record` | DESIGNED |
| CFG-AUTH-B22 | 未覆盖槽位主模型仍须等值 | 记录只覆盖 R3/R4 | R0/R2/R7/R8 的主模型仍须与 ROUTING 相等 | DESIGNED |
| CFG-AUTH-B37 | 记录不放宽回退链等值 | 记录覆盖 R3，Profile 回退 key 序列与 ROUTING 不同 | `FALLBACK_UNAUTHORIZED` / `PROFILE_NOT_AUTHORIZED`（M4 不可放宽） | DESIGNED |
| CFG-AUTH-B23 | 多记录覆盖同槽位 | 两条生效记录覆盖 R3 | `AUTHORIZATION_RECORD_AMBIGUOUS`，整体 `NOT_AUTHORIZED` | DESIGNED |
| CFG-AUTH-B24 | 记录不放宽 M1 | 记录覆盖 R0，Profile R0 `agent = "opencode"` | `CONTROLLER_EXCLUSIVITY_VIOLATION` | DESIGNED |
| CFG-AUTH-B25 | 记录不放宽 M2 | 记录覆盖 R2，Profile R2 `effort = "low"` | `EFFORT_CONSTRAINT_CONFLICT` | DESIGNED |
| CFG-AUTH-B26 | 记录不放宽 Registry 授权 | 记录覆盖槽位但 key 的 scope 不含该槽位 | `MODEL_NOT_AUTHORIZED_FOR_ROLE` | DESIGNED |
| CFG-AUTH-B27 | 记录不放宽 Provider 排除 | key 属排除 Provider | `PROVIDER_EXCLUDED` | DESIGNED |
| CFG-AUTH-B28 | 记录不放宽独立性 | 记录覆盖 R8 且与 R3 同 Agent | `REVIEWER_NOT_INDEPENDENT` | DESIGNED |
| CFG-AUTH-B29 | 覆盖禁令不受记录影响 | 有记录 + `--role-model` | 仍 `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION` | DESIGNED |
| CFG-AUTH-B30 | 记录按判定影响指纹 | 同一 Profile，有/无记录 | 判定不同 → `effective_fingerprint` 不同；两个不同记录产生同一判定 → 指纹相同、`authorization_record.sha256` 不同 | DESIGNED |
| CFG-AUTH-B31 | 记录不产生绑定 | 有效记录 + 谓词通过 | `binding = NOT_BOUND`、`gate = DENY` + `PROFILE_UNBOUND` | DESIGNED |
| CFG-AUTH-B32 | 无生效记录时键缺失 | 无记录 | `authorization_record` 缺键，不写 `null` | DESIGNED |
| CFG-AUTH-B33 | TOCTOU 复核 | 校验后记录字节变化 | 信封 `sha256` ≠ 文件摘要；Runtime 事务内拒绝（契约 v2） | BLOCKED |
| CFG-AUTH-B34 | 跨项目/跨策略重放 | 记录复制到另一项目或旧策略 | 不匹配即失效 | DESIGNED |
| CFG-AUTH-B35 | 跨语言一致 | Rust 与 Python 校验同一夹具 | 同一 `authorization` 与同一违规码集合 | DESIGNED |
| CFG-AUTH-B36 | 撤销/到期后不得复用 id | 重新授权 | 必须使用新 `id` | DESIGNED（流程约束） |

## C. 覆盖缺口与阻塞

| 项 | 状态 | 说明 |
|---|---|---|
| 实际记录文件 | 未创建 | 需另行批准；本批次只有规范与矩阵 |
| 授权入口变更 | 未进行 | 需另行批准 |
| 追加错误码 | 未实现 | 需批准后写入 Schema §8.1（append-only，六码） |
| Runtime 事务内复核 | BLOCKED | 契约 v2 + `allow_oma_patch` |
| 跨语言黄金向量夹具 | DESIGNED | 实现批次加入 `tests/` 与 `VALIDATION_EVIDENCE` |
| `config authorize show` | 未决 | 见规范 §14 |

## D. 复审记录

| 轮次 | 范围 | 结论 | P1/P2 |
|---|---|---|---|
| — | 4A-4 规范与矩阵 | 待独立复审 | — |
