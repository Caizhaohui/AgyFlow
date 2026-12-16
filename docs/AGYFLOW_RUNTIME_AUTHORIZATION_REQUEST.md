# AgyFlow Runtime Authorization Request

状态：`REQUESTED / NOT_YET_APPROVED`
请求人：AgyFlow 开发线（Branch `feature/r2-hardening`）
日期：2026-12-16
基线：Batch 4 冻结 `ffbf8d0`（Slurm `3563355`）；状态 `BATCH4_CLOSED_WITH_USER_REVIEW_EXCEPTION`、`RUNTIME_READONLY_ADAPTER_VALIDATED`、`PRODUCTION_ACTIVATION_BLOCKED`

## 1. 已完成并已验证（无需新授权，仅供上下文）

- Phase 5.1 最小真实 Rust Adapter（`DeployedRuntime`）已接线 `gate` 并通过 Slurm 全量验证（124/60/3/50；只读、fail-closed、零副作用、前任字节兼容保持）。
- Runtime v2 差距分析与最小补丁计划（`AGYFLOW_RUNTIME_V2_GAP_ANALYSIS.md`）。
- Batch 5/6 计划与 Profile-aware 路由计划文档。

## 2. 请求授权项

| # | 授权内容 | 范围/边界 | 理由 |
|---|---|---|---|
| RQ-1 | Runtime v2 判定器与 contract v2 字段实施（GAP_ANALYSIS P1/P2） | 仅 OMA 隔离候选分支 `feature/v4.2-readonly-contract`（自 `abc0c1f` 重建或恢复）；不改 db schema、不改 dispatch 状态机 | 消费 `effective_config_fingerprint`/`worktree`/授权记录集是 Batch 6 的安全前置 |
| RQ-2 | `dispatch.py` 单点接入判定器（P3） | 仅派发前拒绝路径；quota/budget/状态机不动 | 未授权路由必须在派发前失败关闭 |
| RQ-3 | AUTH-GV-6 跨语言扩展向量（P4） | AgyFlow tests + Runtime tests 双判定器比对；含 sha256 替换/省略贡献/仅 worktree 三组新子向量 | 契约冻结的跨语言验证要求 |
| RQ-4 | 隔离 contract 端点实例部署（非生产目录） | 隔离 fixture runtime + Track B 候选运行时，仅供 Batch 6 验收 | Adapter 真实探测需可用端点 |
| RQ-5 | Batch 6 MVP 真实派发（BATCH6 计划 §3 授权矩阵） | 隔离目标项目 + `/tmp` 测试授权记录 + 最小真模型调用（两次调用级额度）；生产目录/活动策略/生产记录禁触 | 验证 Profile→路由→Worker-first→独立审查→Slurm→降级→恢复→/goal、/schedule 全链 |

## 3. 维持禁止（本请求不涉及）

生产授权记录创建；生产授权入口变更；生产 Runtime 状态修改；生产 Worker dispatch；活动策略迁移（V4.0→V4.2 active migration 单独立项）；二进制安装；远程 push / main merge；修改 `~/.config/ai-collaboration-v4/`。

## 4. 安全性质说明

- RQ-1/RQ-2/RQ-3 属**收紧方向**：让未授权路由更早失败关闭，不新增任何放行路径。
- RQ-4/RQ-5 全部隔离物在 `/tmp` 测试区，验证后销毁；真模型调用额度最小化。
- 关键安全变更仍按第 9 节规则提交独立复审；独立 Reviewer 不可用时如实报告阻塞，绝不以自审冒充独立审查。

## 5. 批复栏（由授权方填写）

| 项 | 决定 | 日期 | 附加条件 |
|---|---|---|---|
| RQ-1 | ☐ 批准 ☐ 拒绝 ☐ 有条件 | | |
| RQ-2 | ☐ 批准 ☐ 拒绝 ☐ 有条件 | | |
| RQ-3 | ☐ 批准 ☐ 拒绝 ☐ 有条件 | | |
| RQ-4 | ☐ 批准 ☐ 拒绝 ☐ 有条件 | | |
| RQ-5 | ☐ 批准 ☐ 拒绝 ☐ 有条件 | | |
