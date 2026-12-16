# AgyFlow Profile-aware Routing Plan

目标链路：**Project Profile → Effective Configuration → Authorization Verification → Runtime Execution Plan → Worker Dispatch**
状态：计划（授权边界不变；方案 B 语义不扩大）。

## 1. 链路各站（现状 → 动作）

| 站 | 现状（已验证） | 到 Batch 6 所需 |
|---|---|---|
| Project Profile | `config validate/show/explain` + 项目选择 + 全局默认；`AUTHORIZED` 由 M1–M10 + 记录集门判定 | 无代码改动；Batch 6 只需两个新 Profile 文档（隔离 fixture） |
| Effective Configuration | `E` 规范化 + `effective_fingerprint`；CLI 覆盖（role-model/effort，dry-run 闩锁） | 无改动 |
| Authorization Verification | 基线等值 或 唯一授权记录（`00bd7af` 语义冻结）；gate 独立比对（5.1 已接线真实 Adapter） | Batch 6 验收需生成两条**隔离测试授权记录**（仅测试目录，非生产）；生产记录创建仍禁止 |
| Runtime Execution Plan | v2 差距 = GAP_ANALYSIS P1–P4（`effective_config_fingerprint`/`worktree` + 全记录集复核 + 唯一 reason） | 需 Runtime 授权后实施 |
| Worker Dispatch | OMA 既有 dispatch/quota/recovery 所有权不变 | 需 Batch 6 派发授权 |

## 2. 用户可见能力（全部经既有机制）

- 选 Profile：`--profile` / 项目选择 / `[profiles] default`（优先级已冻结）。
- 选 Agent/Provider/Model/effort：Profile 文档字段（已受 M1–M10 + Registry scope 约束）。
- 授权范围内临时调整：`--role-model`/`--role-effort` + `--dry-run` 闩锁（CLI_OVERRIDE，指纹必然区分）。
- 策略自动加载：权威策略目录四文档 + 嵌入约束集（M 系列），无需用户长 Prompt。

## 3. 灵活候选集/回退链的版本化边界

现冻结语义：Developer 回退恰好两级且顺序固定（M4）、Reviewer 回退非 GPT（M3）、保留 `opencode_deepseek_flash` 仅次级回退、记录只能替换主模型 ROUTING 等值。若未来需要“更灵活的候选集合/回退链”：

1. 必须先升版 Profile `version`（v2）并同步 Schema/授权记录规范（新指纹域或字段 = 一次独立复审 + 新黄金向量）。
2. 授权记录仍只能**收紧**不得放宽 M1–M10；任何放宽语义 = 需要新的授权记录机制 = 明确禁止，除非用户重开设计授权。
3. 兼容性：旧 v1 Profile/记录永久按 v1 判定，禁止“按最新版猜测解析”。

## 4. 到 Worker Dispatch 的责任划分

- AgyFlow：产出 `E`、`effective_fingerprint`、授权判定与信封（`authorization_record.id`+`sha256`），经 gate 传递给 Runtime 请求。
- OMA Runtime：事务内独立复核（GAP_ANALYSIS §2 六条），输出唯一 v2 reason；通过后按自身 dispatch/quota/recovery 执行。
- Antigravity：唯一 Controller（gate `CONTROLLER_NOT_ANTIGRAVITY` 等保持）。

## 5. 验收挂钩

每站的自动化证据已就绪：`config validate/show/explain` 回归、AUTH-GV-1…6、gate 契约测试（5.1 新增 6 例）、覆盖回归、记录生命周期 CLI 用例。Batch 6 验收计划在此之上只新增“真实派发”层（见 BATCH6 计划），不重复既有测试。
