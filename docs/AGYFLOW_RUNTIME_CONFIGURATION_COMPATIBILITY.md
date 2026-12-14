# AgyFlow Runtime 配置兼容性评估

状态：`DESIGN_FROZEN_4A`（只读审计 + 兼容性评估，未修改 Runtime）。

本文件回答三个问题：

1. 现有 OMA Runtime 的配置权威在哪里，谁拥有什么。
2. 可配置角色路由与现部署 Runtime 的差距是什么。
3. 在不修改 Runtime 的前提下，AgyFlow 能安全做到哪一步；启用端到端 Profile 需要哪些被授权的前置条件。

审计方式：只读文件检查与源码阅读。未运行 Runtime，未调用 `oma_cli.py status`/`tick`，未打开数据库，未读取凭据，未提交任何修改。

配套：[架构](AGYFLOW_ROLE_CONFIGURATION_ARCHITECTURE.md)、[Schema](AGYFLOW_PROFILE_SCHEMA_SPEC.md)、[CLI 契约](AGYFLOW_CLI_OVERRIDE_CONTRACT.md)、[验证矩阵](AGYFLOW_ROLE_ROUTING_VALIDATION_MATRIX.md)。

## 1. 只读审计证据

审计对象：`~/.local/share/ai-routing/oma-v4-runtime`（绑定 release `ed805827…`、audited `5492a60c…`）。

### 1.1 权威策略目录

| 文件 | SHA-256 |
|---|---|
| `~/.config/ai-collaboration-v4/MODEL_REGISTRY.yaml` | `5ab003bb279165107bc08659f7b7298f9bce17f6a7db6f7fde8ca8c38641bc53` |
| `~/.config/ai-collaboration-v4/POLICY_V4.md` | `3c62e9e84fb980d45a012ee33f7dbadd99b3872b6364604b1ed06f215a3ef617` |
| `~/.config/ai-collaboration-v4/ROUTING.yaml` | `604334c9fb7b342b4d2ed86d3ca7ac1c2dce4ea1284d6e1df827787fd57490c8` |
| `~/.config/ai-collaboration-v4/RUNTIME_BINDING.yaml` | `52e13f1e1ad1416b1677b14ec3e8ad6fa79f94c445567c8f8aec947681e536db` |

### 1.2 Runtime 仓库内的第二份配置副本

| 文件 | SHA-256 | 与权威副本 |
|---|---|---|
| `config/ai-collaboration-v4/MODEL_REGISTRY.yaml` | `55540c6fb2b25d63ddfe48bc7f91ca5e11209ababf6d2b00a9499313014b00c2` | 不同 |
| `config/ai-collaboration-v4/POLICY_V4.md` | `c611f0c3bc54055d19db555180eb8c09b4ef40428ae7dd8bc758e0c23d29574d` | 不同 |

### 1.3 Runtime 实际执行路由

`src/oma/routes.py`（264 行）同时维护三套静态表：

- `ROUTES`：V4.0/历史角色（含 `cursor-pro`、`ADVANCED_RUST_DEVELOPER`、`FALLBACK_CONTROLLER`）。
- `V4_ROUTES`：`R0`–`R10` 的代码常量，含 `R0_CONTROLLER_FALLBACK`、`R2_ARCHITECT`、`R6_ADVANCED_DEVELOPER_CONDITIONAL`、`R9_FINAL_AUDITOR_XHIGH`。
- `V4_AUTHORIZED_FALLBACKS`：角色到回退角色的映射，包含 `R0_CONTROLLER → R0_CONTROLLER_FALLBACK`。

调度入口：`src/oma/scheduler.py:181` 依据 `v4` 标志选择 `v4_route_for` 或 `route_for`；`:211`/`:220` 处理回退。`src/oma/dispatch.py` 持久化 `provider`/`model_id`，`src/oma/executor.py` 用 `[invocation, model_id]` 构造命令。

### 1.4 Runtime 是否读取权威 YAML

对 `src/oma`、`scripts/oma_runtime.py`、`scripts/oma_cli.py` 的检索未发现任何 `MODEL_REGISTRY.yaml` / `ROUTING.yaml` 读取路径。`routes.py:70` 仅有一条注释指向 `config/ai-collaboration-v4/ROUTING.yaml`。

结论：**权威 YAML 目前不参与执行期路由。** 执行期路由来自代码常量。

### 1.5 Runtime 的第二套模型注册表

`registry/models.json`：`schema = oma.model-registry`、`version = 1`、生成于 `2026-11-22`。角色词汇为 `CONTROLLER`、`LIGHTWEIGHT_ANALYST`、`PRIMARY_DEVELOPER`、`ADVANCED_RUST_DEVELOPER`、`INDEPENDENT_REVIEWER`、`CHIEF_ARCHITECT`、`GEMINI_SPECIALIST`、`CLAUDE_SPECIALIST`，与 V4.2 的 `R*` 槽位不是同一词汇。

### 1.6 Runtime 配置入口

| 入口 | 参数 | 是否可配置路由 |
|---|---|---|
| `scripts/oma_runtime.py` | `--interval`、`--slurm-interval`、`--idle-backoff`、`--max-ticks`、`--once`、`--max-concurrent`、`--mock` | 否 |
| `scripts/oma_cli.py` | `status`、`tick`（`--max-concurrent`、`--events --limit`） | 否 |

不存在 Profile、模型、Agent、effort 或 Provider 的运行时配置入口。

## 2. 配置所有权矩阵

| 配置对象 | 唯一属主 | 存储位置 | 读取方 | 写入方 |
|---|---|---|---|---|
| 角色授权（哪些槽位存在） | 策略 | `ROUTING.yaml` + `POLICY_V4.md` | AgyFlow | 迁移工具（需授权） |
| 模型目录与授权范围 | 策略 | `MODEL_REGISTRY.yaml` | AgyFlow | 迁移工具（需授权） |
| Provider 排除 | 策略 | `MODEL_REGISTRY.yaml` | AgyFlow | 迁移工具（需授权） |
| 执行期路由表 | **Runtime** | `src/oma/routes.py` | Runtime | Runtime 维护方 |
| 执行期模型注册表 | **Runtime** | `registry/models.json` | Runtime 脚本 | Runtime 维护方 |
| 配额阈值与冷却 | **Runtime** | `src/oma/providers.py` | Runtime | Runtime 维护方 |
| 任务状态、attempt 预算 | **Runtime** | 数据库 | Runtime | Runtime |
| 并发上限 | **Runtime** | `scheduler.py` 与 CLI 参数 | Runtime | Runtime |
| 外部成本预算 | 外部状态 | `~/.local/state/ai-routing/claude-budget.json` 等 | Runtime | 既有预算流程 |
| Profile 与 Effective Configuration | **AgyFlow（拟）** | 用户 XDG + 项目仓库 | AgyFlow | 用户 |

原则：**配置属主与配置副本分离。** Runtime 拥有执行与配额；AgyFlow 拥有选择与校验。Runtime 仓库内的配置副本只能作为只读部署快照，不得成为第三套权威。

## 3. 路由漂移清单

以 `config/v4.2-contract.toml` 为目标，对 `V4_ROUTES` 逐项比较。

| 槽位 | V4.2 要求 | Runtime `V4_ROUTES` | 结果 |
|---|---|---|---|
| `R0_CONTROLLER` | `agy` / `gemini-4-hydrogen-medium` / `medium` | 同 | MATCH |
| `R0_CONTROLLER_FALLBACK` | 策略禁止 Controller 回退 | `agy` / `gemini-4-neon-high` / `high` | DRIFT（多余回退） |
| `R2_ARCHITECT` | `codex` / `gpt-6.2-astra` / `high` | `agy` / `claude-opus-5-5-high` / `high` | DRIFT（Agent 与模型均不符） |
| `R2_ARCHITECT_FALLBACK` | 未授权 | `codex` / `gpt-6.2-astra` | DRIFT（未授权回退） |
| `R3_PRIMARY_DEVELOPER` | `opencode` / `glm-5.4` | `opencode` / `glm-5.3` | DRIFT（模型落后） |
| `R3_PRIMARY_DEVELOPER_FALLBACK` | `opencode` / `gemini-4-hydrogen` | `agy` / `claude-sonnet-5-5-high` | DRIFT（Provider 与 Agent 均不符） |
| `R4_SECONDARY_DEVELOPER` | `opencode` / `glm-5.3-flash` | `opencode` / `glm-5.3` | DRIFT |
| `R4_SECONDARY_DEVELOPER_FALLBACK` | 同上 | `agy` / `claude-sonnet-5-5-high` | DRIFT |
| `R7_SCIENTIFIC_ANALYST` | `agy` / `gemini-4-neon-high` / `high` | 同 | MATCH |
| `R7_SCIENTIFIC_ANALYST_ESCALATION` | 未授权升级 | `agy` / `claude-opus-5-5-high` | DRIFT（未授权升级） |
| `R8_INDEPENDENT_REVIEWER` | `codex` / `gpt-6.2-sol` / `high` | 同 | MATCH |
| `R8_INDEPENDENT_REVIEWER_ROUTINE` | `high` | `medium` | DRIFT（effort 低于强制值） |
| `R8_INDEPENDENT_REVIEWER_FALLBACK` | `agy` / `gemini-4-neon-high` / `high` | 同 | MATCH |
| `R1` / `R5` / `R6` / `R9` / `R10` | V4.2 未授权（`R10` 非模型角色） | 存在 | DRIFT（多余槽位） |

附加漂移：

- `R3`/`R4` 使用的 `zhipuai-coding-plan/glm-5.3` 在权威 Registry 中 `enabled: false`，Runtime 仍可派发。
- `R6_ADVANCED_DEVELOPER_CONDITIONAL` 依赖「显式记录授权」，但授权记录不在可机器验证的位置。
- `V4_AUTHORIZED_FALLBACKS` 含 `R0`，与 V4.2 严格 Controller 互斥。

结论：即使不考虑 Profile，现有 Runtime 执行层对 V4.2 也是 `DRIFT`。这与 `gate` 的 `DENY` 一致，且是迁移前预期状态。

## 4. 项目 Profile 兼容性评估

| 项 | 现状 | 影响 | 结论 |
|---|---|---|---|
| 项目身份 | `.agyflow/project.toml`（schema 1）位于**每个 worktree 根**；`project_id` 由 git common dir 派生并在 linked worktree 间共享 | 身份稳定，worktree 可区分 | 兼容 |
| Profile 选择位置 | 新增 `.agyflow/profile.toml`，同样按 worktree 存放 | 不触碰身份文件 | 兼容 |
| linked worktree 选择 | 每个 worktree 有独立 `.agyflow/`，同一 `project_id` 下可选择不同 Profile | 同一项目不同有效配置 | 需 Runtime 按 worktree 绑定有效配置指纹 |
| 项目元数据写入 | `init` 原子创建 | 新文件不参与 `init` | 兼容，但 `config validate` 必须先存在 |
| 策略覆盖 | `.agyflow/profile.toml` 不能含 `policy_dir` | 防止项目改变策略来源 | 强制 |
| 单调性 | 项目只能选择全局允许的 Profile | 项目不能创造授权 | 强制 |

`linked worktree` 的差异是真实风险：`project_id` 相同，但有效配置可能不同。缓解措施：Effective Configuration 绑定必须包含 worktree；Runtime 的 `session/binding` 响应必须同时回显 `worktree` 与 `effective_config_fingerprint`。在契约支持之前，Profile 不得进入 `AUTHORIZED`。

## 5. 启用端到端 Profile 的 Runtime 前置条件

以下全部属于 Runtime 修改，需要 `allow_oma_patch` 或维护方独立分支，且必须独立复审。当前一项都未实施。

| ID | 前置条件 | 目的 |
|---|---|---|
| C1 | 只读 `conformance_report` 契约（无 WAL、无迁移、无日志写） | 让 AgyFlow 获得可信 conformance |
| C2 | 契约 v2 增加 `effective_config_fingerprint` 与逐角色 `binding` 回显 | 证明 Runtime 使用同一配置 |
| C3 | Runtime 从 Effective Configuration 构造路由，而非 `routes.py` 常量 | 让 Profile 真正生效 |
| C4 | 未知角色/模型/Agent/effort 一律 fail closed | 防止静默回退 |
| C5 | dispatch 记录持久化 `policy_fingerprint` 与 `effective_config_fingerprint` | 审计可追溯 |
| C6 | claim 事务内复核策略指纹、有效配置指纹、租约、revision | 防 TOCTOU |
| C7 | 移除或禁用 `R0` 回退、`R2` 回退、`R7` 升级、未授权槽位 | 对齐 V4.2 |
| C8 | 统一 `registry/models.json` 与权威 Registry，或标记为历史来源 | 消除第二套模型权威 |
| C9 | 项目级只读状态接口（含 `project_id`、`worktree`、`observed_revision`） | 解除 `RUNTIME_PROJECT_UNVERIFIED` |
| C10 | Controller lease 增加 `project_id` 与 `worktree` | 解除 `RUNTIME_OWNERSHIP_*` 阻断 |

C1–C6 是 Profile 生效的最小集合；C7–C8 是 conformance `CONFORMANT` 的必要条件；C9–C10 是 `ALLOW` 的必要条件。

## 6. 兼容性风险与缓解

| 风险 | 等级 | 说明 | 缓解 |
|---|---|---|---|
| 三份配置权威 | 高 | 活动目录、Runtime 快照、代码常量并存 | 冻结「策略授权 + AgyFlow 选择 + Runtime 执行」三层；Runtime 快照标记只读 |
| 模型 ID 漂移 | 高 | `glm-5.3` 已 disabled，执行层仍可派发 | conformance 逐角色比对，任何不一致即 `DRIFT` |
| Controller 回退 | 高 | `R0_CONTROLLER_FALLBACK` 存在 | 门禁与 Profile 双重禁止；conformance 显式报告 |
| 未授权槽位 | 高 | `R1/R5/R6/R9` 可达 | Profile 槽位表标记 `KNOWN_NOT_AUTHORIZED` |
| `registry/models.json` 词汇不一致 | 中 | 角色名与 V4.2 不同 | 禁止生产路径读取；迁移或标记历史 |
| OpenCode effort 未验证 | 中 | 无 effort 控制证据 | 不得声明显式 effort；能力为 `UNVERIFIED` |
| 逐次调用覆盖无绑定 | 中 | Runtime 无按请求传配置的接口 | 授权命令拒绝覆盖，直到 C2/C3 完成 |
| linked worktree 配置分歧 | 中 | 同项目不同有效配置 | 绑定必须含 worktree 与有效配置指纹 |
| `oma_cli.py status` 可写打开 | 高 | 会建目录、设 WAL | AgyFlow 永不调用；只用契约端点 |
| dispatch 缺指纹 | 中 | 无法回溯当时配置 | C5 |
| 配置热加载语义 | 低 | 未来可能需重启 | 已冻结「进程启动时加载一次；`gate` 与 `start` 各自解析并要求同一有效配置指纹」；重启交接仍待契约 |
| 配置泄露 | 低 | Profile 可能含路径 | Schema 禁止凭据；输出脱敏 |

## 7. 验收条件（4B 入口）

启用任何真实 Profile 绑定前，必须同时满足：

1. C1–C6 实现并经独立复审；C7–C8 用于 `CONFORMANT`。
2. `gate` 在 `CONFORMANT` 之外仍保持 `DENY`（缺 C9/C10），且阻断码可解释。
3. `start` / `resume` 仍为 `BLOCKED`；不构造 launch argv。
4. 隔离 fixture 使用合成 SQLite 与临时目录；不触碰生产数据库。
5. Slurm 全量验证通过（fmt、Clippy、Rust 单元/CLI、Python、release、smoke、manifest）。
6. 文档记录「已验证 revision ↔ 验证作业 ↔ 二进制哈希」的绑定。

任何一项不满足，Profile 只能停留在 `NOT_AUTHORIZED` / `NOT_BOUND`。

## 8. 仍未验证（UNVERIFIED）

- Runtime 部署目录与 `release_revision`/`audited_code_revision` 的源码一致性（部署目录无 Git 元数据）。
- Runtime 在真实租约、真实项目、真实会话下的行为。
- `registry/models.json` 是否仍被任何生产路径读取（仅确认 `m2_live_dispatch.py` 读取）。
- 外部成本预算文件的当前状态与归属细节。
- OpenCode / Antigravity 的 effort 控制与权限链证据（`agy` 只能记为 `DECLARED`）。
- `oma_runtime.py --max-concurrent` 的实际默认值；因此 v1 把声明并发收紧为 1。
- 跨节点 `/proc` 静默检查（迁移限制，见 [R2-A](R2A_GLOBAL_POLICY_MIGRATION.md)）。

这些限制不因本文件冻结而消失；它们必须在 4B 的真实纵切片中逐项关闭或明确记录。
