# 开发决策

| 决策 | 依据 |
|---|---|
| 在正式路径新建仓库 | 规格给出 `AgyCollab/`；已提供的 `06_AgyCollab/` 为空 |
| R0 门禁允许 R1，只启用检查路径 | 已看到权威配置和源码，旧主机部署与目标路由冲突 |
| Runtime 位置验证和运行状态分别报告 | `oma_cli.py status` 未提供项目范围的无写输出，lease 也没有 project_id |
| 策略 YAML 原样读取 | 权威 Registry 已存在；Rust 只保存逻辑验收规则 |
| 本地项目身份以 canonical 路径为依据 | 用户指定 common-dir 共享身份；工作树目录单独写入元数据 |
| 使用 rustix 封装 Unix 文件与进程边界 | 描述符相对读取与原子 no-clobber 发布；独立探针进程组只清理本次子进程 |
| CLI 探针使用临时 HOME | 实测 OpenCode 即使执行版本查询也尝试创建日志目录 |
| 仅交付插件清单 | 静态本机验证可复核，专用 Agent 和实际权限链仍待证明 |
| 本地提交采用项目身份 | 主机未配置可用的 Git 作者身份，使用 `AgyCollab Development <agycollab@localhost>` |
| V4.2 候选包不覆盖全局配置 | 先做只读结构校验与差异报告，部署需用户单独授权 |
| DeepSeek Flash 仅作为 Developer fallback 2 | 目标 V4.2 明确授权；候选 Registry 删除笼统 `deepseek/*` 排除，改为显式排除其它 DeepSeek 模型 |
| 非 V4.2 模型设为 disabled | 避免未授权角色被意外选择；保留条目便于审计与迁移 |
| Registry 由脚本从权威文件派生 | 减少手抄漂移；候选文件记录源 SHA-256 与生成日期 |
| Runtime 执行层只提交补丁规范 | 现行 Dispatch 仍为 V4.0 语义；修改生产 Runtime 需单独授权 |
| 新增只读 `--policy-dir` 覆盖 | 允许在不改动全局 V4.0 配置的情况下校验候选包；相对路径直接拒绝 |
| 全局策略统一为 V4.2 | 用户明确授权 `unify_global_to_v4_2`；迁移前备份四文件，原子替换，失败自动回滚 |
| 数据文件移除 `candidate_status` | 部署后该字段会变成错误陈述；候选状态保留在 README 与迁移文档 |
| R2 仅做 adapter 与契约 | 用户明确选择 `adapter_and_contract_only`；不修改 OMA 源码、数据库、租约或运行中任务 |
| 生产默认适配器 fail closed | `UnavailableRuntime` 全部返回 `UNVERIFIED`，不打开 Runtime 数据库，不猜测项目状态 |
| Mock 适配层仅用于测试 | 证明 `ALLOW` 正向路径可达，不暴露为生产绕过开关 |
| 门禁角色来自活动 Routing | 未知或 V4.0 遗留角色返回 `ROLE_UNKNOWN` / `ROLE_NOT_AUTHORIZED` |
| 策略统一不等于派发授权 | Runtime 执行层未对齐时 `gate` 保持 `DENY`，`start` / `resume` 保持 `BLOCKED` |
| Profile 是选择，`ROUTING.yaml` 是授权 | 防止项目配置成为绕过全局授权的第二套路由权威；无授权记录只能 `NOT_AUTHORIZED` |
| 模型只能按 Registry key 引用 | 禁止伪造 `model_id`；Provider 与 Agent 由 Registry/内置表决定，配置文件不得创造新条目 |
| 无 Profile 授权记录格式前不启用绑定 | v4.2 只有默认绑定；先冻结格式（ROUTING 升版或独立授权文件），再实现 |
| 授权命令拒绝模型/effort 覆盖 | Runtime 无按请求传配置的原子接口；允许覆盖会形成不可审计的派发路径 |
| 诊断覆盖必须带 `--dry-run` | 防止覆盖结果被脚本当作稳定配置消费 |
| Effective Configuration 指纹绑定策略与约束集 | 任一输入变化都必须改变绑定，避免选择性漂移 |
| 能力采用三态且 `DECLARED` 不满足下限 | OpenCode effort 与 session/tool 权限尚无证据，不得凭声明放行 |
| linked worktree 绑定必须含 worktree | 同一项目身份可有不同有效配置，避免跨 worktree 配置串用 |
| 4A 阶段零代码改动 | 先冻结设计与契约，再实施；避免在授权未定时引入可执行路径 |
| 约束集指纹采用域前缀 + u64be 长度分帧 | 与 Profile/Effective 指纹同一构造，域为 `agyflow/constraints/v1`；4A-2 以冻结摘要自检，公式已纳入 Schema §5（4A-2 增量 2 文档提交） |
| 授权谓词冻结为四项逐槽位相等 | 模型 key、回退 key 序列、effort、agent 必须与 `ROUTING.yaml` 及 Registry 完全一致；禁止「只比模型」的宽松实现 |
| 执行参数不属于授权值 | `timeout_s`/`max_attempts`/`max_repair_rounds`/`concurrency` 只受上限钳制并参与指纹；修改它们不能获得或洗白路由 |
| 指纹 = 域前缀 + u64be 长度 + 规范化 JSON | 消除分帧歧义；Rust 与 Python 必须逐字一致，并用共享向量验证 |
| `profile_fingerprint` 对规范化内容求值 | 使键序与 `description` 不影响语义指纹；原始字节摘要只由 `sources[].sha256` 提供 |
| CLI 覆盖带 `origin=CLI_OVERRIDE` | 等值覆盖也必须产生不同 `effective_fingerprint`，防止覆盖冒充文件授权 |
| 项目文件用 dirfd 逐分量 `openat` | 整路径 `O_NOFOLLOW` 保护不到 `.agyflow` 中间分量；必须拒绝符号链接目录 |
| effort 拆为 `default_effort` 与 `effort_control` | 模型属性不等于 Agent 能力；`agy` 只能记 `DECLARED`，非默认 effort 需 `VERIFIED` |
| 排除清单唯一来源是 Registry | 约束集不复制 Provider 清单，避免第二套权威在落地首日漂移 |
| 回退数量必须精确复现策略 | 「最多 N」不等于可以少给；缺级或占位即 `FALLBACK_UNAUTHORIZED` / `FALLBACK_DUPLICATE` |
| M3 的 Agent 分离由约束集数据 pin | `[reviewer].agent`/`fallback_agent` 必须存在且不同，并与 Registry 模型 CLI 比对；不在内置 Agent 表中的 CLI 一律拒绝 |
| 排除清单必须「非空且有效」 | 校验与匹配共用同一分段归一化（`" / "` 分割后 `trim`）；空白段、`"*"`、`"a/*/"`、零宽字符等无法命中任何形状的条目在解析阶段即拒绝。`require_non_empty` 是由 `check()` 固定的不变量，消费方仍读取它 |
| `PROFILE_UNBOUND` 只在已解析 Profile 时追加 | 未选择 Profile 时 `gate.blockers` 必须逐字节不变，避免破坏既有契约 |
| v1 并发收紧为 1、timeout 上限 1800 | 未取证 Runtime `--max-concurrent` 默认值，先取更紧的声明上限；放宽需证据与复审 |
| 错误码以 Schema §8 为唯一词表 | 其他文档只能引用；Runtime v2 新码单列并同步契约，避免实现期各自发明 |
| 全局 `schema = 2` 才引入 `[profiles]` | schema 1 保持逐字节兼容；旧二进制（`5984036`）读 schema 2 以退出 2 的通用 JSON 错误 fail closed（无 `error_code`），避免静默忽略选择策略 |
| 项目选择文件只允许四个键 | 项目只能「选择」已授权 Profile，不能声明角色、默认值或策略目录；任何其它键都是 `PROFILE_UNKNOWN_FIELD` |
| 项目选择固定指纹而非接受任意版本 | 指纹变化必须伴随提交的文件变化，使 Profile 轮换在 diff 中可见 |
| 选择缺陷不被 `--profile` 掩盖 | `--profile` 只替换名称；掩盖缺陷等于把失败关闭降级为静默回退 |
| 覆盖不改变 Profile 指纹，只改变 `effective_fingerprint` | Profile 指纹描述文件；覆盖描述本次诊断运行，两者混同会让覆盖结果冒充文件授权 |
| `dry_run` 仅在请求覆盖时表达闩锁 | 未请求覆盖的诊断输出必须与 4A-3.3 逐字节一致；无条件写 `false` 会破坏既有消费者 |
| 4A-4 采用独立授权记录文件（方案 B） | AgyFlow 不修改 OMA 策略；授权生命周期（到期/撤销）不应迫使策略版本升级；记录作为只读校验输入 |
| 授权记录逐槽位替换主模型等值 | 未覆盖的槽位主模型仍必须与策略相等；回退链/强制 effort/Agent 等式仍强制执行，整体替换会让一条记录变相成为新策略 |
| 记录不放宽 M1–M10 与 Registry 授权范围 | 记录只回答「是否允许偏离 ROUTING 等值」，不回答「哪些 key 可用」；后者仍是 Registry 唯一权威 |
| 记录不新增指纹域、不含自指字段 | 记录身份是原始字节摘要，仅供审计与 TOCTOU 复核；避免自引用与伪签名 |
| 记录无签名（信任边界显式声明） | R0–R1 无密钥管理；记录的价值是可复审、可到期、可撤销，不是防篡改 |
| 授权记录错误码追加而非复用 | 七码 `AUTHORIZATION_RECORD_*`（`INVALID > DUPLICATE > AMBIGUOUS > REVOKED > NOT_YET_VALID > EXPIRED > MISMATCH`）只在批准后写入 §8.1；实现前不得出现于代码，且不加入 Runtime v1 封闭词表 |
| 记录谓词以 validation 与记录集全局前置条件为门 | `AUTHORIZED ⇔ validation(E)=PASS ∧ record_gate ∧ ∀槽位 slot_authorized`；结构错误、重复 id、重叠/多记录歧义整体失败关闭，不因主模型等于基线而短路 |
| 至多一条生效记录贡献授权 | 信封只携带一条 `authorization_record` 的 `id`/`sha256`；禁止两条不重叠记录分别授权不同偏离槽位 |
| 全局配置/Profile 打开采用 dirfd 逐分量 `NOFOLLOW` | 受信 XDG 根可 canonicalize 后打开，其下 `agyflow`/`agy-collab`/`profiles`/叶子均拒绝符号链接或错误类型 |
| 选择校验结果在解析阶段缓存复用 | 避免校验后文件被替换导致指纹与解析来自两次读取；显式同名 `--profile` 同样复用 |
| 无覆盖诊断输出保持 4A-3.3 字节兼容 | `provenance` 不注入 resolver 自有 `binding_source`；覆盖时才写入 `CLI_OVERRIDE`，并按文件原始声明生成 `shadowed` |
| 缺失 `--dry-run` 闩锁先于选择/Profile I/O 与 Clap 错误脱敏 | 只报闩锁码，不泄漏缺陷选择文件细节；文本/JSON 命令行解析错误不回显原始参数或控制字节 |
| 工作树内的记录不生效 | 项目不能给自己授权；记录目录固定在用户配置下 |
| 2026-12-16 | 第十二轮复审方式例外：GPT-6.2 额度耗尽，用户明确指示由 Qwen4 Max 在实现者对话内执行复审并 ACCEPT | 用户特批自审，不得表述为独立审查；独立 Codex 复审保留待办、不阻塞已授权隔离开发 | 审计独立性 | 批准（用户当轮指令） |
| 2026-12-16 | Phase 5.1 真实 Rust Adapter 失败路径回退 legacy 逐字节结果 | 保持前任 gate 字节兼容夹具与既有消费方零破坏；真实端点缺失时行为与旧版完全一致，端点可用时呈现真实状态 | 兼容性/fail-closed | 实现并验证（`ffbf8d0`/`3563355`） |
| 2026-12-16 | `RuntimeAdapter::project_status` 增加 `policy_fingerprint` 参数；runtime 状态结构 `reason` 改 `String` | 匹配 R2 契约请求字段；JSON 序列化形状不变；状态词表仍为封闭集合 | 接口对齐 | 实现并验证 |
| 2026-12-16 | Runtime v2 实施（GAP P1–P4）与 Batch 6 真实派发暂缓，待授权请求批复 | 现有授权仅覆盖差距分析与计划；生产激活保持禁止 | 授权边界 | 生效 |
| 2026-12-16 | Batch W Windows 移植采用单一 PAL（`platform.rs` + unix/windows 后端），不 fork；Windows 无 dirfd 时以盘符根逐分量全祖先句柄链 + reparse 句柄拒绝 + 只读/不含 DELETE 共享模式 + canonical 等式替代 | 维持一套源码与同一安全契约；无法证明的残余竞态失败关闭并列入原生验收 | 安全/可维护性 | 实现并 W7.1 复审修复（`3e656e7`） |
| 2026-12-16 | Windows 发布采用 temp `create_new`+`sync_all`+`hard_link` 无覆盖协议，替代 `rename` 替换 | 保证并发初始化不覆盖既有有效文件；目录 flush 仍记为 advisory 偏差 | 并发安全 | 实现并验证（Linux 回归/Windows 交叉检查） |
| 2026-12-16 | W7.1 独立 Codex CLI `gpt-6.2-sol` HIGH 复审隔离修复结果：对 `e2ecbaf` 判 `AMEND_REQUIRED`（9 项确认发现），全部在 `3e656e7` 最小修复，不再开启多轮设计复审 | 独立复审发现真实启动路径/并发/进程/隔离缺陷；按用户指令最小修复并 Slurm 重验 | 独立审查 | 已完成一轮独立复审与修复；修复后独立复审未执行，Windows 原生待验收 |
| 2026-12-16 | W7.2 从持久化 `oma-trackb-abc0c1f` 副本恢复精确历史候选 `abc0c1f` 至本地 `08_oma-runtime-windows`；不伪造 revision、不触碰活动 Runtime | 候选源码实际存在且 refs/objects/集成证据哈希匹配；恢复优于重建 | 源码恢复 | `OMA_RUNTIME_SOURCE_RECOVERY_STATUS=RECOVERED_ABC0C1F` |
| 2026-12-16 | W7.3 OMA 仅实施隔离只读契约的最小 Windows 平台适配（`d83f634`）；不发布 OMA 源码、不修改写状态机/lease/dispatch/预算/配额语义、不激活生产 | 既有授权仅覆盖隔离只读切片；可写执行层 Windows 化与 Runtime v2 需新授权 | 授权边界 | Linux 152 passed/6 skipped（Windows 测试 `NATIVE_TEST_PENDING`）；原生待验收 |
| 2026-12-16 | Batch W 最终交叉 release 链接改为可选非必要项（由用户 Windows 原生 MSVC 构建），保留历史真实阻塞记录；分支 `feature/windows-portability` 通过隐私扫描后仅推送该分支，无 main merge/force push/release | 用户明确指示；Linux 回归/Windows 目标检查/独立复审修复完成，生产激活与 QuotaFlow 仍未启动 | 发布边界 | AgyFlow 侧停在 `READY_FOR_WINDOWS_NATIVE_ACCEPTANCE` |

