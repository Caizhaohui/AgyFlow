# 阶段路线图

本路线图区分**已实现**、**已冻结待实现**、**需授权**三类工作。任何阶段都不构成生产激活授权。

## 1. 阶段总表

| 阶段 | 交付门槛 | 当前状态 |
|---|---|---|
| R1 | 封闭式 Rust CLI、项目标识、策略与 Runtime 绑定检查、隔离验证 | 已交付 |
| R2-A | 全局策略统一为 V4.2 | 2026-12-08 已部署；仓库候选领先一个安全性修正 |
| R2-B | 版本化只读 Runtime 契约与确定性门禁 | 已硬化；契约 v1 为 `UNIMPLEMENTED`，真实派发保持 `DENY` |
| R3 | 会话引用与项目、Worktree、revision、策略绑定；进程与 Slurm reconciliation、单写锁、租约代际、幂等恢复 | 未开始；依赖 R2-B 真实纵切片 |
| R4 | 真实 headless 流式事件与停止条件；原生 TUI 单持有者 | 未开始 |
| R5 | 授权后的隔离长稳与跨项目测试 | 未开始 |
| R6 | 二进制、依赖、插件资源、升级、回退、迁移与运行手册 | 未开始 |
| **R2-C / 4A** | **可配置角色路由：架构、Schema、CLI、兼容性、验证矩阵冻结** | **4A-1 设计 PASS（`c11ef7a`）；4A-2 已关闭（`c97b047`）；4A-3 进行中** |
| **R2-C / 4B** | **Runtime 契约 v2：Effective Configuration 消费与只读纵切片** | **隔离只读候选已获独立 Codex CLI 复审 `ACCEPT`（`abc0c1f`；Slurm 测试 `3559389` 151/151 与集成 `3559390` PASS），保持 `CANDIDATE / ISOLATED_ONLY / NOT_ACTIVATED`；生产契约 v2/激活仍禁止** |
| **R2-C / 4C** | **原子 ownership/session 与 `start`/`resume` 放开** | **阻塞：需 4B 完成与独立复审** |

## 2. R2-C 子阶段

| 子阶段 | 内容 | 前置 | 验收 |
|---|---|---|---|
| 4A-1 | 五份设计文档与约束矩阵冻结 | 无 | **已 PASS，绑定 `c11ef7a`**（五轮只读复审）；设计提交零代码/零配置改动，代码基线 `f4189a6` 由 job `3550483` 验证 |
| 4A-2 | 约束集外置、Registry 解析器、约束指纹 | 4A-1 PASS | **已关闭（`c97b047`，Slurm `3551672`）**：约束集嵌入（`9ee2655`）、Registry 解析与授权匹配外置（`58c7a69`）、Agent pinning/排除归一化/身份等式/文法对齐（`b4a4c67`…`c97b047`）；三轮复审均 `ACCEPT*`。M3 模型家族、M10 指纹绑定随 4A-3.2/4A-4 落地；M8 的执行参数范围与回退上限已由 4A-3.1 从内嵌约束集读取并强制；现有 CLI 输出不变 |
| 4A-3 | Profile 解析、合并、provenance、`config validate/explain`、四个 `list` | 4A-2 | 进行中：3.1 已关闭（Profile 文档解析、规范化指纹与 `config validate` 结构阶段；两轮独立复审，收尾 `608ec6b`/Slurm `3551919`）；3.2 resolver 已关闭（五轮独立复审，最终 `ACCEPT_WITH_LIMITATIONS`，0 个 P2；`b8b0387`/`3552725`）；3.3 命令层已接线（完整流水线、`show`/`explain`、四个 `list`；三轮独立复审均 `ACCEPT_WITH_LIMITATIONS`、0 个 P1/P2，3 个 P2 已关闭（余下 3 项 P3（`agents.<cli>` 分支无测试、`binding_source` 无 provenance、`RESOLVE`/越界下标与 list 形状缺断言）随覆盖选项增量）；最终 `5984036`/Slurm `3553349`：82 单元 / 30 CLI / 3 退出码 / 34 Python）；4A-3.4 覆盖与选择层已接线（`--role-model`/`--role-effort`/`--dry-run`、全局 `schema = 2` `[profiles]`、项目 `.agyflow/profile.toml` 指纹固定、`doctor --profile`，并关闭 3 个遗留 P3）；首轮独立 Codex 复审（`2e2fe6e`/Slurm `3558170`：89/42/3/34）判 `AMEND_REQUIRED`（4 P2 + 3 P3），修复轮（`checked_profile` 复用、路径分量 `NOFOLLOW`、基线 provenance 与覆盖归因、闩锁/脱敏、全局配置错误覆盖）完整验证为 `ca965bf`/`3558527`（91/46/3/34）；第二轮独立复审仍判 `AMEND_REQUIRED`（4 P2 + 4 P3），第二轮修复（`profiles_report` 缓存复用、原始路径分量校验、非 UTF-8 映射、闩锁先于覆盖解析、前任 stdout 夹具）与 4A-4 规范/矩阵澄清已由 `e516657`/`3558606` 完整验证（91/47/3/34，binary `489ae82d…9306f`，manifest `9dcf7b4b…c82933`），第三轮修复已由 `7633e3e`/`3558666` 完整验证（92/47/3/34）；第四至第二十一轮独立 Codex CLI 复审均判 `AMEND_REQUIRED`（仅 4A-4 文档与台账；0 个 P1，第十二轮 1 P2 + 1 P3、第十三轮 1 P2 + 2 P3、第十四轮 1 P2 + 0 P3、第十五轮 1 P2 + 1 P3、第十六轮 3 P2 + 1 P3、第十七轮 2 P2 + 0 P3、第十八轮 1 P2 + 1 P3、第十九轮 1 P2 + 1 P3、第二十轮 0 P2 + 1 P3（第 19 轮 P2 与剩余第 18 轮 P2 闭合，第 19 轮 P3 部分闭合）、第二十一轮 0 P2 + 1 P3（第 20 轮 P3 部分闭合），详见 [绑定验证矩阵](AGYFLOW_AUTHORIZATION_BINDING_VALIDATION_MATRIX.md)），第十二轮强制共享密封挂载域提交 `28f961a`，第十三轮递归私有挂载传播提交 `a74860d`，第十四轮写入方缺失目录终检前移提交 `38ce42c`，第十五轮隐藏暂存树+单次原子 rename 发布点/不确定结果恢复/B39 清理失败夹具提交 `21220f2`，第十六轮单级/多级缺失暂存、明确拒绝/不确定结果分离、§3 崩溃原子发布前置条件与 B39 独立崩溃恢复夹具提交 `225f727`，第十七轮恢复/完整性夹具边界、受信预期状态断言与可观察失败关闭边界提交 `61d9e2f`，第十八轮一般恢复实际状态评估与台账措辞修订提交 `80d4cd3`，第十九轮 rename 直接效果表述与台账命名引用修订提交 `9d5bb1f`，第二十轮两处台账残留待审措辞修订提交 `fe2bdfc`，第二十一轮 role-routing 第十九轮裁决行/修复摘要与 roadmap 闭合状态修订及 `fe2bdfc` 台账补齐提交 `6c61003`；第二十二轮独立 Codex CLI 复审（`6c61003`/`7633e3e`/Slurm `3558666`）判 `ACCEPT`（0 P1/0 P2/0 开放 P3，第二十一轮 P3 闭合），批准 4A-4 方案 B、七个追加诊断码与 §13 步骤 1–5 实现，4A-4 进入实现；不接触 Runtime |
| 4A-4 | Profile 授权记录格式与迁移工具 | 4A-3 | **AgyFlow 侧步骤 1–5 已实现并验证，第十二轮复审 ACCEPT（Qwen4 Max 应用户指示于本对话执行，替代额度耗尽的 GPT-6.2）**：初始 Slurm `3561921` / revision `7983010`（104/50/3/36，binary `3612acab…f968`，manifest `859db744…a984`）；首轮复审 5 P2 + 3 P3 修复后 `3561980`/`58ac743`（105/50/3/37，binary `0c88fb27…ad68`，manifest `e3f7829b…3cca`）；第二轮修复 `3562051`/`33896f2`（105/51/3/37，binary `31302103…db0b`，manifest `69ee466d…2540`）；第三轮修复 `3562092`/`78e671d`（105/51/3/38，binary `3c69c026…12fd`，manifest `c24faea7…8c3d`）；第四轮修复 `3562134`/`59218df`（106/51/3/38，binary `9ac4e790…d15e`，manifest `e110afd4…33cf`）；第五轮修复 `3562180`/`839f940`（107/51/3/38，binary `751c4a9e…980a`，manifest `f859da29…a66f`）；第六轮修复 `3562255`/`f713afd`（110/51/3/39，binary `9e9941fa…3903`，manifest `ea6a7d08…311b`）；第七轮修复 `3562837`/`3dc4cc9`（114/51/3/42，binary `ffb43705…1b2f`，manifest `1dcd7636…c96e`）；第八轮修复 `3562843`/`619b99c`（115/51/3/44，binary `9639f6e5…eae8`，manifest `ee473f8e…5ec1`）；第九轮修复 `3562851`/`5d336d2`（118/52/3/45，binary `1fcc8c0f…dfd5`，manifest `6a98c697…ff24`）；第十轮修复 `3562858`/`8337e75`（119/54/3/46，binary `a9a94948…6143`，manifest `543883e0…1ca0`）；第十一轮复审 1 P2 + 6 P3 修复后 Slurm `3562991` / revision `00bd7af`（120 单元 / 54 CLI / 3 exit-code / 50 Python，binary `a1da1283…92b7`，manifest `e19b0ec6…2c1a`）；第十二轮复审 ACCEPT（应用户指示由 Qwen4 Max 于本对话执行、替代额度耗尽的 GPT-6.2，0 P1/0 P2/0 阻断 P3，代码无改动），4A-4 实现复审闭合；独立 `authorizations/*.toml`，绑定 Profile/策略/约束集指纹、`project_id`、可选 `worktree_id`（共享域分隔派生）、有效期与撤销列表；`AUTHORIZED` 以最终有效绑定的 `validation = PASS` 与全局合法记录集（单记录信封、无重复、无重叠/多记录歧义）为前置条件；Runtime v2 必须复核完整记录集并按唯一优先级输出单 reason；逐槽位仅替换主模型等值，不放宽 M1–M10 与 Registry 授权；七个追加诊断码已批准，不进入 Runtime v1 词表；增加强制共享密封挂载域（同一可信部署固定的挂载命名空间/有效根、整棵挂载树递归私有且无传播链、拓扑自域创建至全部锁释放不可变）与域内单路径 inode 拓扑强制校验及 B38(d3) 拒绝 bind-mount/跨挂载视图/预检后挂载注入/域外传播注入反转锁序，统一夹具与事务安全失败/回滚重试分类，并要求写入方创建缺失路径分量前先完成最终复核，任何缺失目标分量（单级/多级）先在隐藏暂存树构建完整链与目标记录再以单次原子不覆盖 rename 发布（目标路径永无部分树，发布前失败/清理失败目标路径不变仅隐藏残留，明确拒绝目标不变，不确定结果及父 fsync 错误失败关闭并重走完整协议在锁下评估实际观察到的完整状态（可为原完整旧状态、原完整新树或恢复取锁前已有合规写入方变更后的其他合法完整记录集，不强制假设必然新树；精确原旧/预期新树比较仅用于崩溃夹具受信预期状态 oracle））；§3 崩溃原子发布前置条件要求受信部署描述符验证崩溃原子不覆盖目录 rename 与目录 fsync 持久化顺序（父 fsync 未持久前崩溃允许完整旧状态或完整新树，持久化后必须新树），不可证明提前失败关闭；完整性由受信存储前置条件与崩溃夹具受信预期状态 oracle 断言，Runtime 不凭尾目录缺失推断部分状态、失败关闭限于可观察违规；强制见完整新树仅限无崩溃且无并发变更活体夹具，一般恢复在锁下评估实际观察到的完整状态（可为原完整旧状态、原完整新树或恢复取锁前已有合规写入方变更后的其他合法完整记录集，不强制假设必然新树；精确旧/新比较仅保留于 B39 崩溃夹具受信预期状态 oracle）；B38/B39 夹具含清理失败注入、单级 `authorizations/`+记录发布、声明的拒绝/不确定 rename 与独立进程崩溃/重启恢复。已批准 §13 步骤 1–5 实现并落地 AgyFlow 侧（`src/authorization.rs`、最终有效绑定 M1–M10、唯一贡献记录信封、共享 `worktree_id`、七码、黄金向量 Rust+Python；AUTH-GV-6 Runtime v2 部分 BLOCKED）；仍不创建生产记录、不改授权入口，生产激活仍禁止 |
| 4B | Runtime 契约 v2 与配置消费 | 4A-4 + OMA 授权 | 真实只读 `conformance_report` 回显有效配置指纹；`gate` 仍因租约/会话 `DENY` |
| 4C | ownership/session 原子化 | 4B 通过 | 端到端隔离测试 + 独立复审；才允许 `ALLOW` |

## 3. 现有实现、拟新增能力与依赖

| 能力 | 现状 | 目标阶段 | 依赖 |
|---|---|---|---|
| 策略四文件读取与指纹 | 已实现 | — | — |
| Registry 结构/授权/排除校验 | 已实现 | — | — |
| 六角色、四复杂度、Architect effort | 已实现（候选包） | 活动迁移 | 迁移授权 |
| 授权路径拒绝策略覆盖 | 已实现 | — | — |
| 兼容性/契约/conformance/部署身份门禁 | 已实现（Mock 验证） | — | 真实 adapter |
| 多 Profile 与角色→模型选择 | 已实现（诊断范围） | 4A-2/4A-3 完成 | 生效仍待 4A-4 与 4B |
| `config validate/show/explain`、四类 `list` | 已实现（完整流水线） | 4A-3 完成 | — |
| `--profile` / `--role-model` / `--role-effort` | 已实现（诊断命令；授权命令拒绝覆盖） | 4A-3 完成 | CLI 契约 |
| 有效配置指纹与 provenance | 已实现 | 4A-2/4A-3 完成 | — |
| Profile 授权记录 | 设计完成，未实现 | 4A-4 | 批准（含七个追加错误码与全局前置条件谓词） |
| Runtime 配置消费 | 未实现 | 4B | OMA 授权 |
| 只读 `project_status` / `conformance_report` | 未实现 | 4B | OMA 授权 |
| 原子 ownership/session | 未实现 | 4C | 4B |

## 4. 兼容性风险

| 风险 | 影响 | 处理 |
|---|---|---|
| 三份配置权威（活动目录、Runtime 快照、代码常量） | 选择与执行可能不一致 | 三层职责冻结；Runtime 快照只读 |
| 活动策略未迁移 Architect effort 加固 | 用硬化学法校验活动包会 FAIL | 迁移前保持 fail closed；迁移单独授权 |
| Profile 与 `ROUTING.yaml` 绑定不一致 | 可能成为绕过授权的通道 | 无授权记录即 `NOT_AUTHORIZED` |
| 项目级模型选择 | 可能绕过全局授权 | Profile 只能从 Registry 授权集合选择；项目只能选允许的 Profile |
| linked worktree 配置分歧 | 同项目不同有效配置 | 绑定必须含 worktree 与有效配置指纹 |
| Runtime 逐调用配置缺失 | CLI 覆盖无法生效 | 授权命令拒绝覆盖；诊断命令强制 `--dry-run` |
| OpenCode effort 未验证 | 可能伪造 reasoning 控制 | 能力三态；未验证即不得声明 |
| 旧二进制（`5984036`）读取 `schema = 2` | 静默忽略新配置 | 退出 2 的通用 JSON 错误（无 `error_code`），fail closed、不忽略新段 |

## 5. 验收条件（全局）

任何阶段放行必须同时满足：

1. Slurm 全量验证：fmt、Clippy、Rust 单元/CLI/exit-code、Python、release、smoke、artifact manifest。
2. 文档绑定「已验证 revision ↔ 验证作业 ↔ 二进制与 manifest 哈希」。
3. 独立只读复审明确绑定被审 revision；修复 diff 需再次复审或显式记录限制。
4. 隔离 fixture；不触碰生产项目、会话、Runtime 数据、全局插件、规则或凭据。
5. `Cargo.lock` 入库；仅本地 commit。
6. 生产激活、活动策略迁移、生产插件/策略修改、OMA 源码修改各自单独授权。

## 6. 当前边界

本轮授权覆盖 R2-C / 4A 的**设计与契约冻结**，以及既有 R2-B 硬化维护。OMA 源码修改范围仍为 `adapter_and_contract_only`。

在 Runtime 实现只读项目状态、原子所有权、会话绑定与 conformance 报告之前，不启用任何真实会话或调度；`gate` 保持 `DENY`，`start` / `resume` 保持 `BLOCKED`。

## Batch W — Windows 跨平台移植

分支 `feature/windows-portability`（持久化 worktree `07_agyflow-windows`，起点 `4d944c6`，已推送至现有 GitHub 仓库，未合并 `main`）：AgyFlow 侧实现完成（PAL、Windows 安全文件系统/进程/发现、`tests/windows_smoke.rs`、隔离 `scripts/verify.ps1`），W7.1 独立 Codex CLI 复审针对 `e2ecbaf` 判 `AMEND_REQUIRED`（9 项确认发现），全部在最终代码 `3e656e7` 最小修复；Slurm `3565168` Linux 回归 PASS（124/60/3/50 = 237，与基线一致）、`3565180` MSVC+GNU check/clippy PASS；交叉 release 链接为可选非必要项（历史 `3565025` 阻塞记录保留）。W7.2 从持久化副本恢复精确候选 `abc0c1f`；W7.3 在本地隔离仓库 `08_oma-runtime-windows` 提交 `d83f634` 完成只读契约最小 Windows 适配（Slurm `3565181`：152 passed / 6 skipped，Windows-only 测试 `NATIVE_TEST_PENDING`；未发布 OMA 源码，未触碰活动 Runtime，可写执行层与 Runtime v2 未授权）。状态：`WINDOWS_PORTABILITY_IMPLEMENTATION_COMPLETE` / `WINDOWS_TARGET_CHECK_VALIDATED` / `LINUX_REGRESSION_VALIDATED` / `WINDOWS_CANDIDATE_PUBLISHED` / `WINDOWS_NATIVE_ACCEPTANCE_PENDING` / `OMA_RUNTIME_SOURCE_RECOVERY_STATUS=RECOVERED_ABC0C1F` / `OMA_WINDOWS_PORTABILITY_STATUS=READONLY_CANDIDATE_LINUX_VALIDATED_NATIVE_TEST_PENDING` / `RUNTIME_V2_STATUS=RUNTIME_V2_IMPLEMENTATION_READY_FOR_APPROVAL` / `QUOTAFLOW_PILOT_PENDING` / `PRODUCTION_ACTIVATION_BLOCKED`；AgyFlow 侧停在 `READY_FOR_WINDOWS_NATIVE_ACCEPTANCE`，待用户在真实 Windows 运行 `scripts\verify.ps1` 与安全验收后启动 QuotaFlow 试点。
