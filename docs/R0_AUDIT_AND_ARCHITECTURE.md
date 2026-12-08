# R0 审计与架构

审计日期为 2026-12-08（Asia/Shanghai）。目标目录原先不存在。当前会话所在的 `06_AgyCollab/` 为空，且不在 Git 工作树里。按指定路径创建了独立仓库，分支为 `feature/r0-r1-native-rust-cli`。在候选配置、部署和开发目录中未定位到 AgyCollab C0/C1 产物。检查范围之外的历史产物为 UNVERIFIED。后续将既有 checkout 作为 shared-common-dir linked worktree 迁入 `06_agyflow` 的记录见 [rename 报告](AGYFLOW_RENAME_MIGRATION_REPORT.md)。

**R0 为 PARTIALLY_VALIDATED，R1 门禁通过。** 已定位权威配置和部署源码，允许实现只读绑定、项目身份、状态摘要和隔离验证。真实启动与恢复仍为 BLOCKED。

## CLI 能力与官方文档

| 能力 | Antigravity | OpenCode | Codex |
|---|---|---|---|
| 安装路径 | `~/.local/bin/agy` | `~/.opencode/bin/opencode` | `~/.local/bin/codex` |
| 版本证据 | 本地 `changelog` 首项为 1.5.26。帮助未公布独立版本参数，精确二进制版本 UNVERIFIED | `--version` 为 v2.4.5（2026-12-08 复核） | `--version` 为 codex-cli 0.172.0 |
| 模型目录 | `models` 列出 `gemini-4-hydrogen-medium`、`gemini-4-neon-high` | `models` 列出 `zhipuai-coding-plan/glm-5.4`、`zhipuai-coding-plan/glm-5.3-flash`、`google/gemini-4-hydrogen`、`deepseek/deepseek-flash` | `debug models --bundled` 列出 `gpt-6.2-sol` 与 `gpt-6.2-astra`，二者均声明 high |
| 选择与推理 | `--model`、`--effort` 的帮助已确认，模型与 effort 同时应用尚未实测 | `run --model provider/model#variant`，具体变体 UNVERIFIED | `--model` 与 `-c`，实际运行 high UNVERIFIED |
| 原生与无头 | 原生入口及 `--print`；print 支持 JSON、stream-json，NDJSON 输入须配合 stream-json 输出 | 原生入口，`run --format json`；流式输入 UNVERIFIED | 原生入口，`exec --json`；流式输入 UNVERIFIED |
| 恢复 | `--conversation` 和 `--resume` 按 ID，`--continue` 最近会话；列表帮助无 JSON | `--session` 可能创建新会话；`session list/export` 帮助可见 | `resume`、`exec resume` 帮助可见 |
| Agent 与插件 | `--agent`，`agent` 列表，`plugin list --json` 返回空数组，`plugin validate --strict --json` 可用 | `run --agent` 与 `plugin list` 帮助 | `agents`、`plugin` 帮助 |
| 沙箱与执行 | `--sandbox`、`--mode`、临时 `--settings`；跨工具约束 UNVERIFIED | `--auto` 仅声明自动批准逻辑；进程隔离 UNVERIFIED | sandbox 与审批参数可见；未启动模型 |
| 认证 | 无已确认的零推理 readiness 契约 | 认证列表帮助存在，凭据读取未执行 | `login status` 返回 0（仅本地登录记录） |
| Rules、Hooks、内置命令 | 文档与本地 changelog 提供证据；实际发现、执行与 `/goal`、`/schedule` 集成 UNVERIFIED | 官方文档描述 Instructions、Plugins、Permissions；实际行为 UNVERIFIED | 本地帮助暴露 hook trust，项目级执行行为 UNVERIFIED |

本机只读兼容性复核见 [CLI Compatibility Matrix](AGYCOLLAB_CLI_COMPATIBILITY_MATRIX.md)。跨平台和跨文件系统边界见 [安装与回退](INSTALLATION_AND_ROLLBACK.md)。HPC 当前验证仅覆盖 Linux x86_64；项目身份包含规范路径，因此迁移挂载路径后的身份连续性不作保证。

资料访问于 2026-12-08。Google 文档描述插件组件、从工作目录向上发现规则、子代理能力和 Hooks 事件。本地帮助可确认插件验证，无法单靠帮助确认 Controller 规则生效。OpenCode 文档提供 CLI、Models、Instructions 和 Permissions；以安装版帮助作为 argv 依据。所给 Codex 官方入口重定向到通用文档，具体命令以本地帮助为准。[Antigravity 文档](https://antigravity.google/docs/) [插件](https://antigravity.google/docs/build-plugins/) [发现范围](https://antigravity.google/docs/customization-discovery/) [Hooks](https://antigravity.google/docs/hooks/) [子代理](https://antigravity.google/docs/subagents/) [Rules](https://antigravity.google/docs/rules/) [OpenCode](https://opencode.ai/docs/) [Codex](https://developers.openai.com/codex/)

## Runtime Reuse Matrix

活动绑定文件为 `~/.config/ai-collaboration-v4/RUNTIME_BINDING.yaml`，schema `v4.runtime-binding` 版本 1。它指向 `~/.local/share/ai-routing/oma-v4-runtime`，声明部署 revision `ed805827c724970ebcbe987ca653609979ca7c95` 与审计 revision `5492a60ca691b39a474afd36d743f21c65b5225b`。这些是部署声明，源码一致性未做全量校验。策略标题为 V4.0，含 V4.1 监测条款，路由及 Registry YAML schema 版本均为 2。尚无已确认的同契约 V4.2 活动部署。

| 权威组件 | 接口与语义 | 决策 | 限制 |
|---|---|---|---|
| Policy / Registry | `POLICY_V4.md`、`ROUTING.yaml`、`MODEL_REGISTRY.yaml`；只读 YAML/文档 | REUSE_DIRECTLY | 路由表与代码有漂移；历史 smoke 记录不等于现时授权 |
| Dispatch / repair | `src/oma/{routes,dispatch,statemachine,failover}.py`；内部 Route、角色/任务/连接；有持久化事件和 `UNIQUE(task_id, attempt)` | REUSE_VIA_ADAPTER | 代码含静态 route，`tick` 和 runtime 主循环都会写状态及可能分派 |
| 配额 / provider | `quota_manager.py` 有 `locked_state`、`route`、`record_event`；`src/oma/{quota,providers}.py` 另有软路由和数据库事件 | REUSE_VIA_ADAPTER | 文件锁及原子写入状态，状态读取的无写契约未证实 |
| API 预算 | `claude_budget_manager.py` 有预算锁、`authorize_task`、`record_task_spend`；状态目录另有 DeepSeek 预算文件 | REUSE_VIA_ADAPTER | DeepSeek 预算写入者/并发契约 UNVERIFIED；未读取预算值 |
| 所有权 | `ControllerLease.acquire/heartbeat/release`；DB 一份租约域，flock + immediate transaction，争用抛 `LeaseHeldError`；接管可能 fence 现有行 | EXTEND_EXISTING_INTERFACE | 租约表无 project_id，锁生命周期与持有者 FD 绑定；无法安全绑定 Antigravity TUI |
| 项目状态 / Worker | `oma_cli.py status` 输出租约文本和跨项目任务。它调用写打开的 `db.connect`，后者建父目录并设置 WAL。任务按项目关联，dispatch 按 task/attempt 关联 | EXTEND_EXISTING_INTERFACE | R1 不能调用 status 后解析混合输出；禁止把 WAL 源文件当独立快照 |
| Worktree / 安全 | 任务有 `worktree`，权限声明与 worker adapters 指定工作目录；验证模块检查路径与文件摘要 | REUSE_VIA_ADAPTER | containment 有检查后打开竞态；sandbox 的强制性未实测 |
| 证据 / reviewer | `verify.py` 的文件 SHA-256 和审查记录、`audit_results`、authorization/events 表 | REUSE_VIA_ADAPTER | 端到端独立 session 和 revision 绑定 UNVERIFIED |
| 恢复 / Slurm | `oma_runtime.py` 持租约并心跳；`failover.py` 输出 handoff，Slurm adapter 可 reconciliation | EXTEND_EXISTING_INTERFACE | 调度循环有副作用；缺少项目、会话、revision、指纹的原子恢复契约 |
| 专用 Controller 生命周期 | 现有 CLI 能选 agent、resume 和静态验插件 | MISSING_CAPABILITY | 未找到原子租约与原生会话绑定或可证明的隔离约束 |
| 已有验证 | `tests/test_m1_durability.py`、`test_v4_hardening.py`、`test_p0_quota_failover.py`、`test_m6_slurm.py` 等 | REUSE_VIA_ADAPTER | 本轮只读发现，未对生产部署执行测试 |

当前路由冲突包括 Controller 有 Neon fallback，Architect 为 Claude 主、Astra fallback，开发包含兼容 GLM、原生 Hydrogen、Claude escalation 与高级开发链，常规工程映射 GLM-5.4 而非 Flash，Reviewer routine 为 Medium，Analyst 有 Claude escalation。Registry 对 DeepSeek Flash 的条目和 provider 排除说明相互冲突。实际 runtime 代码的 R3/R4 仍有 GLM-5.3 路径。任何单个模型出现在列表，均不能消除这些阻断项。

## R1 设计与威胁边界

AgyCollab 以只读绑定为默认入口。Git common dir 的规范路径标识仓库，canonical worktree root 用于本地元数据；非 Git 目录以其规范路径标识。项目配置不赋予权限。策略来自已发现的文档与 Registry，逻辑角色契约检查已知结构，指纹包含策略、路由、Registry、Runtime 绑定的原始字节。R1 不执行生产 dispatch、锁文件探测、接管、原生启动或续接。项目内状态缺少稳定接口时明确 UNVERIFIED。

本地 1.5.25 changelog 记载用户和工作区 PreToolUse hook 的执行错误默认放行。即使某 hook 返回显式拒绝，也没有取得 shell、外部 MCP、插件与工具全部入口受限的证据。SessionStart 的真实触发、PreInvocation 的本机支持和规则合并的实际行为待验证。R1 不安装插件，也不依靠 hook 跨越权限边界。

R2 的最小接口应由现有 Runtime 提供，并以 schema version、project_id、worktree、revision、policy fingerprint 和结构化拒绝码为输入输出。只读状态接口应保证无迁移、无日志写入、无锁所有权变更，并返回项目域内的租约、会话、任务和 Worker 摘要。真实启动需要权威原子租约授予与 fencing、专用 agent/规则证据和权限约束。R3 恢复复用这条边界，R4 验证流式交互与调度互斥，R5 做隔离长稳验证，R6 做发布兼容性与迁移。
