# Profile 选择验证报告（Batch 4A-3.4）

本报告记录 [Profile Schema §2.2 / §4](AGYFLOW_PROFILE_SCHEMA_SPEC.md) 的全局 `schema = 2`、`[profiles]` 选择语义与项目选择文件在 4A-3.4 中的实现与验证。错误码全部来自 §8.1 冻结词表，未新增、未重命名。状态：`IMPLEMENTED_VERIFIED / ACCEPTED`（第二十二轮独立 Codex CLI 复审（`6c61003`/`7633e3e`/Slurm `3558666`）判 `ACCEPT`：0 个 P1、0 个 P2、0 个开放 P3，第二十一轮 P3 闭合；生产激活仍禁止；历史：首轮、第二轮与第三轮复审的 P2/P3 已修复并通过完整 Slurm `7633e3e`/`3558666`；第四至第二十一轮复审 `AMEND_REQUIRED` 仅涉及 4A-4 文档与本报告状态（0 个 P1；第四轮 2 P2 + 1 P3、第五轮 2 P2 + 2 P3、第六轮 3 P2 + 1 P3、第七轮 2 P2 + 1 P3、第八轮 2 P2、第九轮 1 P2 + 1 P3、第十轮 1 P2 + 2 P3、第十一轮 1 P2 + 1 P3、第十二轮 1 P2 + 1 P3、第十三轮 1 P2 + 2 P3、第十四轮 1 P2 + 0 P3（第十三轮各项全部闭合）、第十五轮 1 P2 + 1 P3（第十四轮 P2 闭合）、第十六轮 3 P2 + 1 P3（第十五轮回滚/清理失败闭合）、第十七轮 2 P2 + 0 P3（第十六轮单级/多级暂存闭合）、第十八轮 1 P2 + 1 P3（第十七轮 P2(2) 闭合）、第十九轮 1 P2 + 1 P3（第十八轮 P2/P3 部分闭合）、第二十轮 0 P2 + 1 P3（第十九轮 P2 与剩余第十八轮 P2 闭合，第十九轮 P3 部分闭合）、第二十一轮 0 P2 + 1 P3（第二十轮 P3 部分闭合）），已完成各轮修订（第十轮规范修复 `a957b85`，第十一轮规范提交 `22d4923` 与 4B 台账 `f8dced1`，第十二轮强制共享密封挂载域/跨挂载视图与挂载注入及台账补齐提交 `28f961a`，第十三轮递归私有挂载传播校验/结果分类对齐、B38 `(d3-iv)` 与台账计数补齐提交 `a74860d`，第十四轮写入方缺失目录最终复核前移/失败清理、B38/B39 夹具与台账补齐提交 `38ce42c`，第十五轮隐藏暂存树+原子 rename 发布点/不确定结果恢复、B39 清理失败夹具与 `38ce42c` 台账补齐提交 `21220f2`，第十六轮单级/多级缺失均强制暂存、明确拒绝/不确定恢复分离与 §3 崩溃原子发布前置条件、B39 独立崩溃恢复夹具修订提交 `225f727`，第十七轮恢复/完整性夹具边界与受信预期状态断言修订提交 `61d9e2f`，第十八轮一般恢复实际状态评估/台账措辞修订提交 `80d4cd3`，第十九轮 rename 直接效果表述与台账命名引用修订提交 `9d5bb1f`；第二十轮两处台账残留待审措辞修订提交 `fe2bdfc`；第二十一轮 role-routing 第十九轮裁决行/修复摘要与 roadmap 闭合状态修订，提交 `6c61003`），已由第二十二轮独立复审 `ACCEPT`，证据见 [验证记录](VALIDATION_EVIDENCE.md)）。

## 1. 结论

| 项 | 状态 |
|---|---|
| 全局 `schema = 2` + `[profiles]` | **IMPLEMENTED**：`dir`、`default`、`project_selection`、`allowed`、`require_project_fingerprint` |
| `schema = 1` 兼容 | **IMPLEMENTED**：无 `[profiles]` 时行为与 4A-3.3 逐字节一致；带 `[profiles]` 是未知段，不是被忽略 |
| 项目选择文件 `.agyflow/profile.toml` | **IMPLEMENTED**：仅可选择名称与固定指纹，禁止声明角色、默认值或策略目录 |
| 选择优先级 | **IMPLEMENTED**：`--profile` > 项目选择 > 全局默认 > 未解析 |
| 指纹固定（pin） | **IMPLEMENTED**：与 Profile 规范化内容指纹比较，不一致即失败 |
| 安全打开 | **IMPLEMENTED**：全局配置与 Profile 目录/文件均用组件级 `O_NOFOLLOW` dirfd 读取，拒绝符号链接分量/叶子与大于 64 KiB 的文档；受信 `$XDG_CONFIG_HOME` 根自身可为符号链接（canonicalize 后作为根） |
| 同一次读取复用 | **IMPLEMENTED**：选择校验得到的 `checked_profile` 直接交给解析，显式 `--profile` 同名与 `profiles list` 选中行也复用，不在校验后重读文件 |
| 失败关闭 | **IMPLEMENTED**：选择缺陷不会被 `--profile` 掩盖，也不会被降级为「未选择」 |
| `profiles list` 选择视图 | **IMPLEMENTED**：`selected`、`allowed_for_project` 为真实解析结果；选中行复用 `checked_profile`，即使文件在校验后被替换也报告固定时的指纹与路径；列表仍不产生绑定 |
| 授权命令 | **IMPLEMENTED**：`gate` 追加 `PROFILE_UNBOUND` / `PROFILE_NOT_AUTHORIZED`，决策仍为 `DENY` |
| Runtime 绑定 | **BLOCKED**：需要 4A-4 授权记录格式与 Runtime 契约 v2 |

项目选择只回答「这个项目想用哪个**已存在**的 Profile」。它不能定义 Profile，也不能改变 Registry 授权范围。

## 2. 全局 `schema = 2`

### 2.1 字段与默认

| 键 | 类型 | 默认 | 规则 |
|---|---|---|---|
| `profiles.dir` | 绝对路径 | `$XDG_CONFIG_HOME/agyflow/profiles` | 必须是绝对路径，按原始路径字节在任何文件系统 I/O 前拒绝 `.`/`..` 分量（含中间/尾部 `.` 与缺失分量后出现的 `..`）；目录可以不存在（表示「没有 Profile」） |
| `profiles.default` | 名称 | 无 | 必须符合 `[a-z0-9][a-z0-9._-]{0,63}` |
| `profiles.project_selection` | `"DENY"` \| `"ALLOWLIST"` | `DENY` | 大小写敏感 |
| `profiles.allowed` | 名称数组 | 空 | 每项独立做名称语法校验 |
| `profiles.require_project_fingerprint` | 布尔 | `true` | v1 只接受 `true`；`false` 是自相矛盾的配置 |

### 2.2 拒绝规则

1. `schema` 缺失/非整数类型 → `PROFILE_SCHEMA_INVALID`；整数但不是 `1`/`2`（含 `schema = 3`、`schema = -1`）→ `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED`。
2. `schema = 1` 出现 `[profiles]` → `PROFILE_UNKNOWN_FIELD`（旧 schema 不静默忽略新段）。
3. 未知顶层键、`[profiles]` 未知键、`[cli]` 未知键（schema 1/2）→ `PROFILE_UNKNOWN_FIELD`。
4. 非表类型、相对 `profiles.dir`、未知 `project_selection` 值等结构/类型错误 → `PROFILE_SCHEMA_INVALID`；非法 Profile 名称 → `PROFILE_NAME_INVALID`。
5. `project_selection = "ALLOWLIST"` 但 `allowed` 为空 → `PROFILE_CONFIG_INVALID`；`require_project_fingerprint = false` → `PROFILE_CONFIG_INVALID`。
6. `allowed` 中出现重复名称、TOML 文档内重复键 → `CONFIG_SOURCE_CONFLICT`（同层重复声明不静默归一；避免把拼写错误折叠成一个集合）。
7. 全局配置路径上 `agyflow/`、`agy-collab/`、`config.toml` 为符号链接/错误类型/不可读/超限 → `PROFILE_CONFIG_INVALID`；根 `$XDG_CONFIG_HOME` 自身是符号链接时按 canonicalize 结果接受。

信封层面，这些失败是顶层结构化错误：`state = "FAIL"`、退出码 2，并附 `error_code`；原始键名与原始值不回显（测试 `global_schema_two_is_structured_and_fail_closed` 断言输出不含被拒绝的字面键名；`config_paths_refuse_symlinked_components_and_accept_a_symlinked_xdg_root` 覆盖路径分支）。

### 2.3 兼容性

没有 `config.toml` 文件时使用内置默认设置（等价于 schema 1 的 `ProfileSettings` 常量），因此既有测试（`global_xdg_config_wins_and_unknown_values_are_not_echoed`、`legacy_xdg_config_is_read_only_fallback`）的断言不变；**已存在的** `config.toml` 省略 `schema` 则失败关闭为 `PROFILE_SCHEMA_INVALID`，不默认按 1 解析。当前二进制同时接受 `schema = 1` 与 `2`；旧二进制（`5984036`）读取 `schema = 2` 时以退出码 2 返回通用 JSON 错误 `{"error":"global configuration has an invalid schema or path","state":"FAIL"}`（无 `error_code`），仍 fail closed、不忽略 `[profiles]` 继续。

## 3. 项目选择文件

路径固定为 `<project>/.agyflow/profile.toml`，schema 固定：

```toml
schema = "agyflow.project-profile"
version = 1
profile = "standard"
expected_profile_fingerprint = "…64 个十六进制字符…"
```

### 3.1 允许的键

只有四个：`schema`、`version`、`profile`、`expected_profile_fingerprint`。任何其它键（包括 `[roles]`、`[defaults]`、`policy_dir`、`dir`）→ `PROFILE_UNKNOWN_FIELD`，路径写作 `[REDACTED_FIELD]`，不携带原始键名。这是「项目只能选择、不能定义」的直接编码。

### 3.2 读取方式

| 步骤 | 机制 | 失败码 |
|---|---|---|
| 打开项目根 | `open(root, RDONLY\|DIRECTORY\|NOFOLLOW)` | `PROFILE_PATH_INVALID`（`path = "project"`） |
| 打开 `.agyflow` | `openat(root, ".agyflow", …NOFOLLOW)` | 符号链接 → `PROFILE_PATH_INVALID` |
| 打开 `profile.toml` | `openat(dir, "profile.toml", …NOFOLLOW\|NONBLOCK)` | 符号链接 → `PROFILE_PATH_INVALID` |
| 元数据与大小 | 必须是常规文件且 ≤ 64 KiB | `PROFILE_PATH_INVALID` |
| UTF-8 与 BOM | 拒绝非 UTF-8 与 BOM；全局配置非 UTF-8 同样映射 `PROFILE_SCHEMA_INVALID`，路径/可读性错误才是 `PROFILE_CONFIG_INVALID` | `PROFILE_SCHEMA_INVALID`（`path = "document"`） |
| TOML 解析 | 解析失败即失败 | `PROFILE_SCHEMA_INVALID` |
| 摘要 | `sha256(原始字节)` 作为 `sources[].sha256` | — |

读取使用 dirfd 相对打开，因此 `.agyflow` 或叶子在检查后被替换为符号链接也不会让读取逃逸工作树；`O_NONBLOCK` 防止 FIFO 阻塞。选择校验得到的已解析 `Profile` 会缓存在 `Selection.checked_profile` 中，后续解析同名 Profile（包括显式 `--profile` 复述）与 `profiles list` 选中行都直接复用该对象，不重新打开文件，因此选择校验、解析与列表指纹始终来自同一次读取；单元测试 `cli::tests::project_selection_profile_is_reused_without_reopening_the_file` 把文件替换成语义不同的文档（指纹确实变化）后验证解析与生产 `profiles_report` 列表路径仍使用原指纹，删除后缓存仍可复用，且无缓存时对照路径报 `PROFILE_UNKNOWN`。

### 3.3 校验顺序

```text
读取文档 → 项目已初始化？ → 全局选择策略允许？ → Profile 名称合规？ → 加载 Profile → 指纹固定一致？
```

对应码：`PROJECT_NOT_INITIALIZED`、`PROJECT_PROFILE_NOT_ALLOWED`（`DENY`）或 `PROFILE_NOT_ALLOWED_FOR_PROJECT`（`ALLOWLIST` 未列出）、`PROFILE_UNKNOWN` / `PROFILE_NAME_INVALID`、`PROFILE_FINGERPRINT_MISMATCH`。

顺序是刻意的：选择策略先于文件加载，因此即使项目指向一个**存在且合法**但未被允许的 Profile，也得到 `PROFILE_NOT_ALLOWED_FOR_PROJECT`，而不会泄漏该 Profile 的内容差异。

### 3.4 指纹固定的语义

`expected_profile_fingerprint` 与 `profile::fingerprint(&parsed)` 比较，即 Profile 文档的规范化内容指纹（Schema §7.1），不是文件字节摘要。因此：

- 注释、空行、键顺序变化不改变指纹；
- 任何影响 Effective Configuration 的值变化都会改变指纹并触发 `PROFILE_FINGERPRINT_MISMATCH`；
- 项目无法「接受任意版本」——`expected_profile_fingerprint` 是必填项，缺失即 `PROFILE_SCHEMA_INVALID`。

## 4. 解析优先级与来源审计

### 4.1 优先级

```text
--profile > 项目选择 > 全局默认 > 未解析（PROFILE_NOT_RESOLVED）
```

- 项目选择文件存在且合法 → 使用该项目指定的名称，`Origin::Project`。
- 项目未选择 → 使用 `[profiles].default`，`Origin::GlobalDefault`。
- 都没有 → 未解析，`config validate` 返回 `PROFILE_NOT_RESOLVED`，退出码 2。
- `--profile` 只替换名称。**项目选择文件存在但缺陷时，`--profile` 不会掩盖该缺陷**：诊断命令仍以该缺陷失败（测试 `project_profile_selection_is_validated` 断言固定指纹不一致时 `--profile standard` 依然退出 2）。

### 4.2 `sources[]`

| `kind` | 何时出现 | `sha256` |
|---|---|---|
| `GLOBAL` | 读取到全局配置 | 全局文件原始字节 |
| `PROJECT` | 项目选择**实际提供了名称** | 选择文件原始字节 |
| `PROFILE` | Profile 加载成功 | Profile 文件原始字节 |

`--profile` 覆盖名称时，项目选择不再是输入，因此不写 `PROJECT` 条目——审计只记录真正参与解析的来源。全局默认不产生 `PROJECT` 条目。

信封 `sources[]` 顺序稳定为 `GLOBAL → PROJECT → PROFILE`。

## 5. 授权命令与列表

### 5.1 `gate` / `start` / `resume`

| 状态 | 追加的阻断码 |
|---|---|
| 未选择 Profile | 无（`blockers` 与 4A-3.3 逐字节一致） |
| 已选择、谓词通过、Runtime 未绑定 | `PROFILE_UNBOUND`，`decision = DENY` |
| 已选择、谓词不通过 | `PROFILE_NOT_AUTHORIZED`，不回退到默认绑定 |
| 选择文件有缺陷 | `PROFILE_NOT_AUTHORIZED`（门禁词表不追加解析细节；`config validate` 报告明细） |
| `--profile` 与解析结果不一致 | `PROFILE_OVERRIDE_NOT_ALLOWED` |
| 有 `--profile` 但未解析出名称 | `PROFILE_NOT_RESOLVED` |

`start` / `resume` 仍为 `BLOCKED`，`verified_launch_arguments = []`；选择 Profile 不会让它们构造 argv。

### 5.2 `profiles list`

- `selected = true` 仅对实际解析出的名称成立；
- `allowed_for_project` 来自 `[profiles]` 策略（`DENY` 恒 `false`；`ALLOWLIST` 按名称匹配）；
- 每条可解析的 Profile 都经过 resolver，`authorization` 是真实结果而非占位；
- 顶层 `authorization = NOT_AUTHORIZED`、`binding = NOT_BOUND`、`stage = "STRUCTURE"`、`pending = []`：列表是结构视图，永不声称派发授权；
- Profile 目录不可读或为符号链接 → `PROFILE_PATH_INVALID`、退出码 2（枚举失败不解释为「没有 Profile」）；
- 目录不存在 → 空列表、退出码 0。

### 5.3 `doctor --profile`

显式传入 `--profile` 时追加 `profile_binding`、`effective_fingerprint`、`authorization`；可解析（包括可解析但未授权）时 `profile_binding = "DIAGNOSTIC_ONLY"`，保留其诊断 `effective_fingerprint` 与真实 `authorization`（未授权为 `NOT_AUTHORIZED`、退出码 2），`launch` 仍为 `BLOCKED`，其余键与语义不变。未传 `--profile` 时三个键缺失（不写 `null`）。无法解析（缺失、缺陷选择文件或解析失败）时报告 `profile_binding = "UNRESOLVED"`、`authorization = "NOT_AUTHORIZED"`、省略 `effective_fingerprint`，并以退出码 2 失败，不得借用已授权形状。

## 6. 错误码

| 码 | 场景 |
|---|---|
| `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED` | 全局 `schema` 整数不是 1/2（含 `schema = 3`、`schema = -1`） |
| `PROFILE_UNKNOWN_FIELD` | schema 1 带 `[profiles]`、顶层/`[profiles]`/`[cli]` 未知键、选择文件出现选择之外的键 |
| `PROFILE_SCHEMA_INVALID` | 全局/Profile/选择文档的类型、schema、version 错误、全局文件缺 `schema`、非 UTF-8、BOM、相对 `profiles.dir`、未知 `project_selection` |
| `CONFIG_SOURCE_CONFLICT` | TOML 重复键、`allowed` 重复名称、同槽位同字段重复覆盖 |
| `PROFILE_NAME_INVALID` | 名称语法不合规（含大写、`..`、路径分隔） |
| `PROFILE_CONFIG_INVALID` | 自相矛盾配置（`ALLOWLIST` 为空、`require_project_fingerprint = false`），或全局配置路径断言/符号链接/不可读/超限（不含非 UTF-8） |
| `PROFILE_PATH_INVALID` | Profile/项目文件符号链接、非常规文件、超过大小上限、目录枚举失败 |
| `PROFILE_UNKNOWN` | 选定的 Profile 不存在 |
| `PROJECT_NOT_INITIALIZED` | 选择文件存在但项目未初始化 |
| `PROJECT_PROFILE_NOT_ALLOWED` | 全局 `DENY` |
| `PROFILE_NOT_ALLOWED_FOR_PROJECT` | `ALLOWLIST` 未包含该名称 |
| `PROFILE_FINGERPRINT_MISMATCH` | 固定指纹与内容指纹不一致 |
| `PROFILE_NOT_RESOLVED` | 三个来源都没有给出名称 |
| `PROFILE_UNBOUND` | 授权通过但 Runtime 未绑定 |

## 7. 测试

单元测试（`src/selection.rs`，3 项）：`selection_document_rejects_unsupported_sections`（禁止段 → `PROFILE_UNKNOWN_FIELD`，最小文档通过）、`selection_name_grammar_is_enforced_before_any_path`（`../standard` → `PROFILE_NAME_INVALID`）、`fingerprint_requires_lowercase_hex`（pin 语法只接受 64 位小写十六进制）。缺 pin 与 schema/version 错误由集成测试 `global_schema_two_is_structured_and_fail_closed` 与 `parse_document` 的结构化分支覆盖。

集成测试（`tests/cli.rs`）：

| 测试 | 覆盖 |
|---|---|
| `project_profile_selection_is_validated` | CFG-CFG-08/09/10/12/14；`PROJECT` 来源摘要、pin 不一致（含 `--profile` 不掩盖）、未列入允许列表、禁止键、未初始化项目、符号链接叶子与符号链接 `.agyflow` |
| `project_selection_deny_and_global_default` | `DENY` 拒绝项目选择；无选择时全局默认生效且不写 `PROJECT` 来源 |
| `global_schema_two_is_structured_and_fail_closed` | schema 2 接受；13 个拒绝用例（现有文件缺 `schema`、不支持的 schema、未知 `[profiles]`/`[cli]` 键、schema 1 `[profiles]`、空 `ALLOWLIST`、`false` 固定开关、非法名称、重复键/重复 allowed、相对 `dir`）的 `error_code` 与不回显；全局非 UTF-8 → `PROFILE_SCHEMA_INVALID` |
| `cli::tests::project_selection_profile_is_reused_without_reopening_the_file` | 替换为不同语义文档后解析与 `profiles_report` 选中行仍使用固定指纹；删除后缓存仍复用，但删除早于枚举时 `profiles_report` 失败关闭为 `PROFILE_UNKNOWN`（不返回带 `PROJECT` 来源却无选中行的成功列表）；无缓存对照 `PROFILE_UNKNOWN` |
| `cli::tests::resolution_and_listing_reuse_the_inspected_registry` | 解析与 `profiles_report` 共用 `Policy.checked_registry`，校验后替换磁盘 Registry 不会配对旧策略与新 Registry |
| `profiles_list_reports_selection_state` | `selected` / `allowed_for_project` / 逐条 `authorization`；列表不声称授权 |
| `selected_profile_is_bound_only_diagnostically` | `PROFILE_UNBOUND` 追加、`PROFILE_NOT_RESOLVED`、`PROFILE_OVERRIDE_NOT_ALLOWED`、缺陷选择失败关闭 |
| `doctor_reports_a_profile_as_diagnostic_only`、`doctor_with_healthy_probes_still_requires_profile_authorization` | 三个键的 opt-in 语义、已授权 `DIAGNOSTIC_ONLY`、可解析但未授权保留诊断指纹与 `NOT_AUTHORIZED`/退出 2、缺失 Profile 的 `UNRESOLVED`/无指纹/退出 2 |
| `config_paths_refuse_symlinked_components_and_accept_a_symlinked_xdg_root` | 全局配置与 Profile 分量的 `NOFOLLOW`、符号链接 XDG 根正例 |
| `custom_profile_directories_are_absolute_and_symlink_free` | 自定义绝对 `profiles.dir` 的正常、链接叶子/中间分量、尾部 `.`、中间 `/./`、缺失分量后接 `..`（原始字节在 I/O 前拒为 `PROFILE_PATH_INVALID`）与缺失目录 |

## 8. 限制

1. 选择文件只能固定指纹，不能声明「允许任意后续版本」；轮换 Profile 需要同时更新 `.agyflow/profile.toml` 并提交该文件。
2. 选择文件的缺陷在 `gate` 中统一折叠为 `PROFILE_NOT_AUTHORIZED`。这是有意的：门禁词表是封闭集合，明细由 `config validate` 提供。
3. `profiles.dir` 允许指向项目之外：它由全局配置（用户级）声明，不是项目可控输入。
4. 选择语义尚未被 Runtime 使用：`binding` 恒为 `NOT_BOUND`，直到 4A-4 授权记录格式冻结。
5. 未做跨机验证：`sources[]` 的路径是规范化绝对路径，跨机器比较需要按 `sha256` 而不是路径。

## 9. 证据

| 项 | 值 |
|---|---|
| 代码提交 | `7633e3e`（第三轮修复 `205086c`；完整证据见 [验证记录](VALIDATION_EVIDENCE.md)） |
| Slurm 作业 | `3558666`（92 单元 / 47 CLI / 3 退出码 / 34 Python；失败作业 `3558654` 由 `7633e3e` 修复） |
| 测试计数 | 92 项单元 + 47 项 CLI + 3 项 exit-code + 34 项 Python = 176（完整 Slurm `7633e3e`/`3558666` 通过；产物与 revision 见 [验证记录](VALIDATION_EVIDENCE.md)） |
| 生产状态影响 | 无；所有用例在隔离 fixture（独立 HOME、XDG、策略目录、Git 工作树）中运行 |
