# CLI 覆盖验证报告（Batch 4A-3.4）

本报告记录 [CLI 覆盖契约](AGYFLOW_CLI_OVERRIDE_CONTRACT.md) 中 CFG-CLI-01…10 的接线实现与验证证据。词表、信封键与退出码均沿用 [Profile Schema §8](AGYFLOW_PROFILE_SCHEMA_SPEC.md#8-错误码)，本增量不新增错误码。状态：`IMPLEMENTED_VERIFIED / ACCEPTED`（第二十二轮独立 Codex CLI 复审（`6c61003`/`7633e3e`/Slurm `3558666`）判 `ACCEPT`：0 个 P1、0 个 P2、0 个开放 P3，第二十一轮 P3 闭合；生产激活仍禁止；历史：4A-3.4 三轮独立复审均为 `AMEND_REQUIRED`：首轮 4 P2 + 3 P3、第二轮 4 P2 + 4 P3、第三轮 3 P2 + 3 P3；三轮发现均已修复并通过完整 Slurm `7633e3e`/`3558666`；第四至第二十一轮独立复审均为 `AMEND_REQUIRED`（0 个 P1；第四轮 2 P2 + 1 P3、第五轮 2 P2 + 2 P3、第六轮 3 P2 + 1 P3、第七轮 2 P2 + 1 P3、第八轮 2 P2、第九轮 1 P2 + 1 P3、第十轮 1 P2 + 2 P3、第十一轮 1 P2 + 1 P3、第十二轮 1 P2 + 1 P3、第十三轮 1 P2 + 2 P3、第十四轮 1 P2 + 0 P3（第十三轮各项全部闭合）、第十五轮 1 P2 + 1 P3（第十四轮 P2 闭合）、第十六轮 3 P2 + 1 P3（第十五轮回滚/清理失败与 `38ce42c` 引用闭合）、第十七轮 2 P2 + 0 P3（第十六轮单级/多级暂存闭合）、第十八轮 1 P2 + 1 P3（第十七轮 P2(2) 闭合）、第十九轮 1 P2 + 1 P3（第十八轮 P2/P3 部分闭合）、第二十轮 0 P2 + 1 P3（第十九轮 P2 与剩余第十八轮 P2 闭合，第十九轮 P3 部分闭合）、第二十一轮 0 P2 + 1 P3（第二十轮 P3 部分闭合），均只涉及 4A-4 规范/矩阵与文档台账），各轮修复已完成（第十轮规范修复 `a957b85`，4B 状态对齐 `52b2965`；第十一轮规范提交 `22d4923`，4B 台账提交 `f8dced1`；第十二轮强制共享密封挂载域/B38(d3) 扩展与台账补齐提交 `28f961a`；第十三轮递归私有挂载传播/结果分类对齐、B38 `(d3-iv)` 与台账计数补齐提交 `a74860d`；第十四轮写入方缺失目录最终复核前移/失败清理与 B39 夹具、台账补齐提交 `38ce42c`；第十五轮隐藏暂存树+原子 rename 发布点/不确定结果恢复、B39 清理失败夹具与 `38ce42c` 台账补齐提交 `21220f2`；第十六轮单级/多级缺失暂存、明确拒绝/不确定结果分离与 §3 崩溃原子发布前置条件、B39 独立崩溃恢复夹具修订提交 `225f727`；第十七轮恢复/完整性夹具边界与受信预期状态断言修订提交 `61d9e2f`；第十八轮一般恢复实际状态评估/台账措辞修订提交 `80d4cd3`；第十九轮 rename 直接效果表述与台账命名引用修订提交 `9d5bb1f`；第二十轮两处台账残留待审措辞修订提交 `fe2bdfc`；第二十一轮 role-routing 第十九轮裁决行/修复摘要与 roadmap 闭合状态修订，提交 `6c61003`），已由第二十二轮独立复审 `ACCEPT`）。

## 1. 结论

| 项 | 状态 |
|---|---|
| 覆盖选项接线 | **IMPLEMENTED**：`config validate` / `config show` / `config explain` 接受 `--role-model`、`--role-effort`、`--dry-run` |
| 授权命令拒绝覆盖 | **IMPLEMENTED**：`gate` / `start` / `resume` 追加 `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION`，退出码 2 |
| 强制约束不可绕过 | **IMPLEMENTED**：覆盖只改逐字段值，E1–E5 与 §7.2 谓词在最终值上重新求值 |
| 指纹不可冒充 | **IMPLEMENTED**：覆盖把 `origin` 置为 `CLI_OVERRIDE`，等值覆盖得到不同 `effective_fingerprint` |
| Profile 指纹稳定 | **IMPLEMENTED**：`profile_fingerprint` 仍来自文件原始字节的规范化内容 |
| 诊断 PASS ≠ 可派发 | **IMPLEMENTED**：`binding` 恒为 `NOT_BOUND`，`authorization` 与退出码共用同一谓词 |
| Runtime 绑定 | **BLOCKED**：需要 4A-4 授权记录与 Runtime 契约支持 |

覆盖是**诊断专用**能力：它改变诊断输出与 `effective_fingerprint`，但永远不产生授权记录，也不改变 Runtime 侧任何状态。

## 2. 实现位置

| 文件 | 责任 |
|---|---|
| `src/overrides.rs` | `A=B` 解析、角色别名规范化、重复冲突、值域校验、逐字段应用、返回 `AppliedOverrides`（被覆盖路径集合 + 原始文件是否声明该字段） |
| `src/effective.rs` | `EffectiveOrigin`（`FILE` \| `CLI_OVERRIDE`）、`resolve_with`、`source_with`、`binding_source` 覆盖标记 |
| `src/cli.rs` | 三个诊断子命令的选项、`--dry-run` 闩锁、`DRY_RUN_REQUIRED_FOR_OVERRIDE`、授权命令的覆盖阻断、`doctor --profile` |
| `src/config.rs` | 全局 `schema = 2` 与 `[profiles]`（`profiles.dir` 决定 Profiles 目录） |

`effective::resolve` 保留为 `resolve_with(.., EffectiveOrigin::File, 未覆盖集合, 空原始声明表)` 的薄包装，因此文件解析与覆盖解析共用**同一个**解析器，不存在第二套求值路径。

## 3. 选项语法（CFG-CLI-06/07）

| 选项 | 取值形态 | 规范化 |
|---|---|---|
| `--role-model <ROLE>=<KEY>` | `KEY` 必须满足 `[a-z0-9_]{1,96}`，即 Registry key 语法 | `ROLE` 经 `gate::normalize_role` 变为槽位名 |
| `--role-effort <ROLE>=<EFFORT>` | `EFFORT ∈ {low, medium, high, xhigh, max, ultra}` | 同上 |
| `--dry-run` | 无值 | 覆盖存在时为必需 |

规则与失败码一一对应：

1. 缺少 `=`、空角色或空值 → `OVERRIDE_SYNTAX_INVALID`，路径 `role`。
2. 值以 `-` 开头、或含空白/控制字符 → `OVERRIDE_SYNTAX_INVALID`（防止把后续参数伪装成值）。
3. 角色名不在别名表、也不是已知槽位名 → `ROLE_UNKNOWN`。
4. 角色是已知但未授权的槽位（`R1_SENIOR_PLANNER`、`R5_UTILITY_WORKER`、`R6_ADVANCED_DEVELOPER`、`R9_FINAL_AUDITOR`、`R10_VALIDATOR`）→ `ROLE_NOT_AUTHORIZED`。
5. `--role-model` 的值不是 Registry key 语法（含 `provider/model-id`、原始 `model_id`、含大写或 `/`）→ `OVERRIDE_FIELD_NOT_ALLOWED`，路径 `roles.<SLOT>.model`。Agent、Provider 与原始模型标识不可由调用方指定。
6. `--role-effort` 的值不在 effort 词表 → `EFFORT_UNSUPPORTED`，路径 `roles.<SLOT>.effort`。
7. 同一槽位同一字段重复覆盖 → `CONFIG_SOURCE_CONFLICT`，路径 `roles.<SLOT>.<field>`。别名与槽位名指向同一槽位时同样算重复（`developer=` 与 `complex_developer=` 冲突）。

所有违规一次性收集，顺序与参数顺序一致；命中任一违规即不读取 Profile、不产生 `effective`。

原始角色字符串与原始值**永不回显**：违规只带稳定码与归一化路径。测试 `diagnostic_overrides_use_one_error_vocabulary` 对每个用例断言 `stdout` 与 `stderr` 都不含被拒绝的字面量。

## 4. 应用顺序与优先级

```text
Mandatory Policy Constraints > CLI Overrides > Project Configuration > Profile > Global Defaults > Built-in Defaults
```

- 覆盖在 Profile 解析成功之后、`resolve_with` 之前逐字段应用，因此文档层失败优先于覆盖求值；缺失 `--dry-run` 闩锁的失败更早，在项目选择与 Profile 文件 I/O 之前发生，只报告 `DRY_RUN_REQUIRED_FOR_OVERRIDE`。
- `--role-model` 同时采纳 Registry 键的 `cli`（agent）与 `provider`：这两者是键的属性，不是调用方输入；三者（model/agent/provider）均记入 `AppliedOverrides.changed` 并归属 `CLI_OVERRIDE`。命中未知键时只写 `model`，由 resolver 报 `MODEL_UNKNOWN` 并脱敏。
- 无覆盖时必须保持 4A-3.3 基线语义：`provenance` 不写任何 `roles.<slot>.binding_source` 条目，`effective.roles.<slot>.binding_source = PROFILE`，`config explain roles.<slot>.binding_source` 回退 `BUILTIN`。
- 覆盖不改变 `[defaults]`、`required_capabilities`、回退链，只改被点名角色的 `model` 或 `effort`。
- 覆盖不自动纠正：与强制约束冲突时原值保留，违规按专用码上报（`overrides_cannot_bypass_mandatory_constraints` 断言 `R8` 的 `effort = "low"` 被原样保留并报 `EFFORT_CONSTRAINT_CONFLICT`）。

## 5. 强制约束与授权谓词（CFG-CFG-03）

覆盖后仍执行完整求值链：

- E1/E2/E3 effort 校验（`EFFORT_UNSUPPORTED`、`EFFORT_CONSTRAINT_CONFLICT`）；
- Registry 授权范围（`MODEL_NOT_AUTHORIZED_FOR_ROLE`）；
- Agent 与 Registry CLI 一致性、Provider 排除（`AGENT_CLI_MISMATCH`、`PROVIDER_EXCLUDED`）；
- 回退链上限与合法性（`FALLBACK_CHAIN_TOO_LONG`、`FALLBACK_UNAUTHORIZED`）；
- 执行参数边界（`TIMEOUT_OUT_OF_RANGE` 等）；
- §7.2 授权谓词（`PROFILE_NOT_AUTHORIZED`）。

因此「诊断 PASS」只表示文档与规范化层通过；退出码 0 还要求 `authorization = AUTHORIZED`。覆盖到未授权键（例如把 developer 指向 R2 的 `codex_gpt_6_2_astra`）得到 `authorization = NOT_AUTHORIZED` 与退出码 2，即使文档结构完全合法。

## 6. 指纹与来源（CFG-CLI-10）

- `origin` 是 `E` 的字段：文件解析为 `FILE`，出现任一被应用的覆盖即为 `CLI_OVERRIDE`。规范化输入因此不同，**等值覆盖也必然得到不同的 `effective_fingerprint`**。测试对 `--role-effort controller=medium`（与文件同值）断言 `origin`、`binding_source`、`provenance` 与指纹差异。
- `profile.fingerprint` 与 `sources[].sha256` 不变：Profile 指纹来自原始文件字节，覆盖不触碰它。
- 被覆盖字段的 `provenance` 获胜者为 `CLI_OVERRIDE`，其 `shadowed` 由**文件原始声明状态**决定：Profile 原本声明该字段时列 `[PROFILE, BUILTIN]`，原本省略时只列 `[BUILTIN]`（例如 `--role-effort developer=low` 在未声明 `effort` 的角色上不得虚报 `PROFILE`）。模型覆盖的 `model`/`agent`/`provider` 三者共享同一归属；未覆盖角色的 `provenance` 不变。
- `roles.<SLOT>.binding_source` 在覆盖时为 `CLI_OVERRIDE`，且只对被覆盖角色在 `provenance` 中写入 `binding_source` 条目；无覆盖输出不含该条目，保证基线逐字节兼容。
- `--dry-run` 不参与指纹：它是安全闩锁而不是配置值；缺失时命令在任何选择/Profile 文件读取之前失败，不产生可消费的输出。

## 7. 错误码（全部来自冻结词表）

| 码 | 触发 | 阶段 |
|---|---|---|
| `OVERRIDE_SYNTAX_INVALID` | 缺少 `=`、空值、前导 `-`、空白或控制字符 | STRUCTURE |
| `ROLE_UNKNOWN` | 角色名无法规范化 | STRUCTURE |
| `ROLE_NOT_AUTHORIZED` | 已知但未授权的槽位 | STRUCTURE |
| `OVERRIDE_FIELD_NOT_ALLOWED` | 模型值不是 Registry key 语法 | STRUCTURE |
| `EFFORT_UNSUPPORTED` | effort 不在词表 | STRUCTURE |
| `CONFIG_SOURCE_CONFLICT` | 同槽位同字段重复覆盖 | STRUCTURE |
| `DRY_RUN_REQUIRED_FOR_OVERRIDE` | 覆盖存在但缺少 `--dry-run` | STRUCTURE |
| `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION` | 授权命令收到模型/effort 覆盖 | 门禁阻断码 |
| `PROFILE_OVERRIDE_NOT_ALLOWED` / `PROFILE_NOT_RESOLVED` | 授权命令的 `--profile` 与解析不一致 / 无解析结果 | 门禁阻断码 |

本增量没有新增码，也没有重命名既有码。

## 8. 信封与退出码

- 覆盖类失败发生在 STRUCTURE 阶段：`state = FAIL`、`validation = FAIL`、`authorization = NOT_AUTHORIZED`、`stage = STRUCTURE`、`pending = ["RESOLVE","AUTHORIZE","BIND"]`、`binding = NOT_BOUND`，`profile`/`constraints`/`effective`/`fingerprint`/`provenance` 缺键（不写 `null`）。
- 缺失 `--dry-run` 的闩锁检查先于覆盖值解析与选择文件/Profile I/O；即使同时存在畸形覆盖值或缺陷选择文件，也只报 `DRY_RUN_REQUIRED_FOR_OVERRIDE` 且不回显原值。
- 原始被拒绝的覆盖输入不回显；但**已识别并进入 resolver 的值**（如 `--role-effort reviewer=low` 的 `low`）按既有契约原样保留在 `effective` 并以专用码上报，这两条脱敏规则不同。
- 文本模式 Clap 解析错误固定输出 `error: invalid command line\n`（不回显参数、路径或控制字节）；`--json` 请求时输出 `{"state":"FAIL","error":"invalid command line"}`，两者退出码 2。`--help`/`--version` 正常输出且退出 0。
- `dry_run` 反映闩锁声明：使用覆盖时等于 `--dry-run` 是否传入；未使用覆盖的只读诊断命令恒为 `true`。
- 退出码仍只用 `0` 与 `2`：`0` 仅当 `validation = PASS` 且 `authorization = AUTHORIZED`。
- JSON 键为追加式：本增量新增 `doctor --profile` 的三个可选键（`profile_binding`、`effective_fingerprint`、`authorization`）与顶层错误信封的 `error_code`；既有键、顺序语义与退出码不变。

## 9. 授权命令（CFG-CLI-01…04、CFG-RT-01）

| 输入 | 结果 |
|---|---|
| `gate/start/resume --role-model …` 或 `--role-effort …` | 追加 `OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION`，`gate` 决策 `DENY`，`start`/`resume` 保持 `BLOCKED`、`verified_launch_arguments = []` |
| 未解析出 Profile 却传 `--profile <name>` | `PROFILE_NOT_RESOLVED` |
| `--profile` 与解析结果不一致 | `PROFILE_OVERRIDE_NOT_ALLOWED` |
| 解析出 Profile 且授权通过 | 追加 `PROFILE_UNBOUND`（Runtime 未绑定） |
| 解析出 Profile 但未通过谓词 | 追加 `PROFILE_NOT_AUTHORIZED`，不回退到默认绑定 |
| 未选择任何 Profile 且无覆盖 | `blockers` 与 4A-3.3 逐字节一致，**不**追加 Profile 类阻断码 |

被拒绝的覆盖不会进入 `pipeline`，因此不会产生 `effective`、租约、任务或会话；`start`/`resume` 仍不构造 launch argv。

## 10. 测试覆盖

单元测试（`src/overrides.rs`，3 项；`src/cli.rs` 另有覆盖管线/缓存单元测试）：

| 测试 | 断言 |
|---|---|
| `syntax_and_vocabulary_fail_closed` | 7 个语法/词表用例的码与归一化路径 |
| `duplicate_overrides_are_a_conflict` | 别名与槽位名指向同一槽位即冲突 |
| `aliases_normalise_to_the_canonical_slot` | `complex_developer` → `R3_PRIMARY_DEVELOPER` |

集成测试（`tests/cli.rs`，当前 46 项中的覆盖/选择/门禁相关项）：

| 测试 | 覆盖 |
|---|---|
| `diagnostic_overrides_require_the_dry_run_latch` | CFG-CLI-05/08/10；等值覆盖的 `origin`、`binding_source`、`provenance`、指纹差异；无覆盖基线 `PROFILE`/无 `binding_source` provenance；模型覆盖三字段 `CLI_OVERRIDE` 与原始声明 `shadowed`；effort 覆盖 omitted `BUILTIN` 遮蔽；未授权键不放大授权；畸形覆盖值在畸形闩锁先报闩锁 |
| `diagnostic_overrides_use_one_error_vocabulary` | CFG-CLI-06/07；8 个用例的码、阶段与不回显 |
| `overrides_cannot_bypass_mandatory_constraints` | CFG-CFG-03；E3 冲突保留原值 |
| `authorization_commands_never_accept_overrides` | CFG-CLI-01/02/03/04；四个命令的阻断码与 `BLOCKED` 文本；未选择时完整基线 `blockers` 字节稳定 |
| `selected_profile_is_bound_only_diagnostically` | CFG-RT-01；`PROFILE_UNBOUND` 追加与未选择时的字节一致 |
| `doctor_reports_a_profile_as_diagnostic_only` | `doctor --profile` 的 `DIAGNOSTIC_ONLY`/`UNRESOLVED` 与 `launch = BLOCKED` |
| `override_latch_precedes_selection_io_and_clap_errors_are_redacted` | 缺陷选择 + 缺闩锁只报闩锁；畸形覆盖值 + 缺闩锁只报闩锁且不回显；文本/JSON Clap 错误脱敏；help/version 正常 |
| `doctor_with_healthy_probes_still_requires_profile_authorization` | 健康探针下已授权 Profile 退出 0，未授权/缺失退出 2 |
| `config_paths_refuse_symlinked_components_and_accept_a_symlinked_xdg_root` | 全局配置/Profile 路径的 `NOFOLLOW` 分量与可接受符号链接 XDG 根 |
| `custom_profile_directories_are_absolute_and_symlink_free` | 自定义绝对目录的正常/链接/缺失路径 |

## 11. 限制

1. 覆盖结果**不可**被 Runtime 消费：`binding` 恒为 `NOT_BOUND`，直到 4A-4 授权记录格式冻结且 Runtime 契约支持。
2. `--dry-run` 只是声明式闩锁；命令本身一直是只读的，闩锁用于阻止脚本把覆盖结果当作稳定配置。
3. 覆盖无法表达 `effort = "none"`（fixture Registry 的 `opencode` 模型默认 effort 为 `none`）：词表冻结为六个值，`none` 属于 Registry 默认值而非可覆盖值。需要覆盖 `none` 时必须修改 Registry，而不是扩展 CLI 词表。
4. 逐字段覆盖不支持 `defaults.*` 或 `required_capabilities`；契约只定义了模型与 effort 两类覆盖。
5. 未做端到端验证：覆盖后的 `effective_fingerprint` 尚未被任何 Runtime 侧消费者核对。

## 12. 证据

| 项 | 值 |
|---|---|
| 代码提交 | 见 [验证记录](VALIDATION_EVIDENCE.md) 中本增量条目 |
| Slurm 作业 | 见 [验证记录](VALIDATION_EVIDENCE.md) 中本增量条目 |
| 测试计数 | 92 项单元 + 47 项 CLI + 3 项 exit-code + 34 项 Python（完整 Slurm `7633e3e`/`3558666` 通过；产物与 revision 见 [验证记录](VALIDATION_EVIDENCE.md)） |
| 生产状态影响 | 无；全部测试在隔离 fixture 中运行，未读写生产 Runtime、策略、凭据或会话 |
