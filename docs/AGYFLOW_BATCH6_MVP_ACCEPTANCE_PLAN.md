# AgyFlow Batch 6 — Minimum Viable Orchestration Acceptance Plan

状态：计划（真实派发未授权，本计划不含任何生产启用动作）
原则：隔离小型 Rust 项目 + 隔离 fixture Runtime + 隔离测试授权记录；Controller = 官方 Antigravity CLI；所有模型 ID/参数/effort 以 Registry 验证结果为准；Worker-first、独立审查、Slurm 构建/测试、quota/recovery 全部走 OMA 既有所有权。

## 1. 被测项目（隔离）

`/tmp/opencode/agyflow-b6-target`：微型 Rust crate（`cargo new`），含 1 个通过测试 + 1 个可注入失败测试（`B6_FAIL=1` 环境开关），用于验证“失败 → 修复 → 重验”。

## 2. 两个 Project Profile（内容受 M1–M10 约束，仅关键差异列出）

| | Profile A | Profile B |
|---|---|---|
| 名称 | `b6-glm` | `b6-deepseek` |
| R3 Developer | `opencode` / `zhipuai-coding-plan` / `opencode_glm_5_4` | `opencode` / `deepseek` / Registry 验证的 DeepSeek 非 flash 模型（以部署时 `MODEL_REGISTRY.yaml` 为准；flash 仅限次级回退） |
| R0 Controller | agy / antigravity（固定） | 同 |
| R8 Reviewer | 符合独立审查策略（非 Developer 家族、非 GPT 回退规则同 M3） | 同 |
| 回退链 | ROUTING 固定两级（M4），两 Profile 相同 | 同 |
| effort | R2=high、R7=high、R0=medium（M2） | 同 |

验收要求“不同 Profile 实际产生不同 Worker 路由”即由 R3 主模型差异承载；两 Profile 其余字段一致，排除混杂变量。

## 3. 前置授权矩阵（缺一不可启动）

| 授权 | 用途 |
|---|---|
| Runtime v2 判定器实施（GAP P1–P4） | dispatch 前独立复核 `effective_config_fingerprint`/`worktree`/记录集 |
| OMA contract 端点部署到隔离 runtime 实例 | Adapter 真实探测（非 fixture） |
| 隔离测试授权记录创建 | 覆盖两 Profile 的偏离主模型（仅 `/tmp` 测试目录；生产目录禁触） |
| 隔离 Worker dispatch（真模型调用） | 证明路由/实际调用一致性；额度消耗用最小任务（两次模型调用级别） |

## 4. 验收用例矩阵（每例记录：gate JSON、runtime 判定 reason、实际 Worker argv/模型、任务状态、Slurm 证据）

| # | 场景 | 期望 |
|---|---|---|
| A1 | Profile A + 测试授权记录 → gate → dispatch | `effective.roles.R3.model = opencode_glm_5_4`；Worker 实际 CLI/模型 = glm；任务完成 |
| A2 | Profile B + 测试授权记录 → gate → dispatch | `…= deepseek <验证模型>`；Worker 实际 = deepseek；A/B 路由差异证明 |
| A3 | 同 Profile 重复 dispatch | 幂等路由；quota/budget 由 OMA 记账（Worker-first 保持） |
| B1 | 独立审查 | Reviewer 角色实际调用独立模型；审查输出绑定 Git revision；M3 断言 |
| B2 | 目标测试失败（`B6_FAIL=1`）→ 修复 → 重验 | 任务状态持久化 + recovery；二次派发路由一致 |
| C1 | 额度不足 | OMA 在授权回退链内降级（恰两级顺序）；禁止未授权付费切换（`FALLBACK_EXHAUSTED`→DENY 兜底） |
| C2 | dispatch 中断（kill） | 重启后 recovery 恢复任务状态，不重复计费调用 |
| D1 | `/goal` 持续开发 | 官方 /goal 驱动 N 轮 B6 循环，全部经 gate |
| D2 | `/schedule` 监控 | 定时 `gate --json` 采样，全部 DENY/ALLOW 与预期一致，无副作用 |
| E1 | 负例：撤销测试授权记录 | dispatch 前拒绝，唯一 reason（v2 `ROUTE_UNAUTHORIZED` 或撤销映射） |
| E2 | 负例：篡改 `effective_config_fingerprint` | `EFFECTIVE_CONFIG_MISMATCH` |
| E3 | 负例：worktree 换绑定 | `WORKTREE_CONFIG_MISMATCH` |

## 5. 通过标准（全部满足才可声明 MVP 验收）

1. A1/A2 路由差异 + 实际调用一致性由 dispatch 日志与 gate JSON 双向印证。
2. 所有负例恰一 reason、全部 DENY，无部分执行。
3. B/C/D 组在 Slurm 或官方 CLI 会话内留有不可抵赖证据（命令 + 退出码 + 时间）。
4. 全程零生产目录写入、零活动策略迁移、零 main merge/远程 push；二进制经 Slurm verified 产物启动。
5. 独立审查记录（第 9 节规则）随附。

## 6. 明确不做

不启用生产 Worker dispatch；不创建生产授权记录；不改授权入口；不做活动策略迁移；不安装二进制。以上任何一项都需要新的显式授权记录于 `AGYFLOW_RUNTIME_AUTHORIZATION_REQUEST.md` 的批复栏。
