# AgyFlow

AgyFlow 是基于官方 Antigravity CLI 的轻量、可迁移、可配置多模型协同持续开发系统的 Rust 命令行入口：Antigravity 保持唯一 Controller 决策，OMA Runtime 保留任务、Worker、quota/budget、持久任务状态与恢复的执行所有权。AgyFlow 提供 Project Profile 配置、最终有效配置解析与授权判定、确定性派发门禁、以及对 Runtime 只读状态的真实 Rust 适配器。

## 当前状态

| 状态 | 含义 |
|---|---|
| `BATCH4_CLOSED_WITH_USER_REVIEW_EXCEPTION` | 配置与授权体系（Profile → Effective Configuration → 授权记录 → 门禁）冻结收口 |
| `RUNTIME_READONLY_ADAPTER_VALIDATED` | AgyFlow Rust 侧对 Runtime 只读契约的真实适配器已实现并通过 Slurm 全量验证 |
| `RUNTIME_V2_IMPLEMENTATION_READY_FOR_APPROVAL` | Runtime v2 事务内复核的差距分析与最小补丁计划完成，待授权 |
| `PRODUCTION_ACTIVATION_BLOCKED` | 生产激活保持禁止：`gate` 恒 `DENY`、`start`/`resume` 恒 `BLOCKED`、`binding = NOT_BOUND` |
| `WINDOWS_PORTABILITY_IMPLEMENTATION_COMPLETE` / `WINDOWS_TARGET_CHECK_VALIDATED` / `WINDOWS_CANDIDATE_PUBLISHED` | Windows 跨平台移植（Batch W，分支 `feature/windows-portability` 已发布）：PAL + Windows 安全文件系统/进程/发现适配；W7.1 独立 Codex 复审 9 项发现已最小修复；Linux Slurm `3565168`（124/60/3/50）与 MSVC/GNU 检查/Clippy `3565180` 通过；交叉 release 链接为可选非必要项（历史阻塞记录保留）；原生验收待用户在 Windows 运行 `scripts\verify.ps1`（`WINDOWS_NATIVE_ACCEPTANCE_PENDING`）；OMA 只读候选已恢复并本地隔离适配（未发布），可写 Runtime 未激活 |

`gate` 返回 `DENY`、启动命令返回 `BLOCKED` 是**设计使然的安全默认**：Runtime v2 契约与生产授权记录尚未被授权启用，所有未验证状态一律 fail closed。详见 [Batch 4 收口报告](docs/AGYFLOW_BATCH4_CLOSURE_REPORT.md)。

## 核心特性

- **Profile → Effective Configuration**：项目 Profile（角色 → Agent/Provider/Model/effort）解析为规范化 Effective Configuration `E` 并计算 `effective_fingerprint`；支持 `--role-model` / `--role-effort` 覆盖（`--dry-run` 闩锁）与项目级 Profile 选择。
- **授权记录（方案 B）**：独立 `authorizations/*.toml` 记录绑定 Profile/策略/约束集指纹、`project_id`、可选共享派生 `worktree_id`、有效期与撤销列表；偏离基线的主模型可由唯一有效记录逐槽位覆盖，七种 `AUTHORIZATION_RECORD_*` 诊断码按冻结优先级输出，跨语言（Rust + 独立 Python 判据）黄金向量 `AUTH-GV-1…6` 全量比对。
- **强制安全语义 M1–M10**：Controller 独占、强制 effort、Reviewer/Developer 独立、回退链恰好且有序、Registry 授权范围、Provider 排除、Scientist 升级禁止、执行参数钳制等——授权记录只能替换主模型等值，**不能放宽**任何 M 门。
- **确定性门禁与真实 Runtime 适配器**：`gate` 输出 `ALLOW`/`DENY` 与稳定阻断码；`DeployedRuntime` 适配器按冻结契约调用部署 Runtime 的只读 `contract` 端点（严格 JSON 校验、5s 超时、零副作用），端点缺失/异常时逐字节回退 legacy fail-closed 结果。
- **脱敏与防泄漏**：未知键、凭据形态值、未注册模型/Agent 一律脱敏；授权记录 `id` 形似凭据即拒绝且诊断路径回落 `[REDACTED_ID]`。
- **全量 Slurm 验证**：fmt + Clippy（`unwrap_used=deny`、`unsafe_code=forbid`）+ 124 单元 + 60 CLI + 3 exit-code + 50 Python 判据，release/隔离 smoke/artifact manifest 全部通过并绑定 revision 与二进制哈希。

## 快速开始

```bash
# 构建
cargo build --release

# HPC：完整验证（fmt/Clippy/全部测试/release/隔离 smoke/产物 manifest）
./scripts/submit_slurm_verify.sh

# 初始化项目元数据（写入 .agyflow/project.toml；worktree 共享项目 ID）
agyflow init

# 诊断
agyflow status --json
agyflow doctor --json
agyflow policy --json

# 配置与授权
agyflow config validate --profile standard --json
agyflow config show --profile standard --json
agyflow profiles list --json

# 派发门禁与 Runtime 契约（当前恒 DENY / 契约 v1 未实现）
agyflow gate --json
agyflow contract --json

# 候选策略只读校验
agyflow policy --policy-dir "$PWD/policy/v4.2-candidate" --json

# Windows 原生验证（来自仓库根目录）
# powershell -ExecutionPolicy Bypass -File scripts\verify.ps1
```

全局配置读取 `$XDG_CONFIG_HOME/agyflow/config.toml`（兼容旧 `agy-collab/config.toml` 只读回退），权威策略默认位于 `~/.config/ai-collaboration-v4`。示例见 [config/agyflow.example.toml](config/agyflow.example.toml)。

## 架构与安全模型

```text
Project Profile ──► Effective Configuration (E + fingerprint)
        │                     │
        ▼                     ▼
 Authorization Records ──► Authorization Verification (M1–M10 + 记录集全局门)
        │                     │
        ▼                     ▼
 Runtime Execution Plan ──► Worker Dispatch (OMA Runtime 所有权；v2 复核待授权)
```

- **Antigravity 唯一 Controller**；AgyFlow 不做派发决策，只做配置解析、授权判定与 fail-closed 门禁。
- **Runtime 所有权**：quota/budget/dispatch/持久任务状态/recovery 属 OMA Runtime；AgyFlow 仅通过只读契约探测状态。
- 派发前置契约与阻断码清单见 [Runtime 接口契约](docs/R2_RUNTIME_INTERFACE_CONTRACT.md)。

## 验证证据

- 最新全量验证：Slurm `3563355` @ revision `ffbf8d0`（binary `55a5c3af…478245`、manifest `52636dc7…4c92b6`）。
- 逐轮独立复审台账（1–11 轮 Codex CLI `AMEND_REQUIRED` → 修复闭环；第 22 轮设计复审 `ACCEPT`）、第 12 轮用户特批自审例外、以及 Batch 4 收口见 [验证证据](docs/VALIDATION_EVIDENCE.md) 与 [Batch 4 收口报告](docs/AGYFLOW_BATCH4_CLOSURE_REPORT.md)。
- 测试策略：单元 + CLI 集成 + 退出码 + 跨语言黄金向量 + 迁移边界；`unsafe_code = forbid`。

## 文档索引

配置与授权
- [Profile Schema 规范](docs/AGYFLOW_PROFILE_SCHEMA_SPEC.md)（E/指纹/M1–M10/词表）
- [授权记录规范](docs/AGYFLOW_AUTHORIZATION_RECORD_SPEC.md)（方案 B/七码/事务边界）
- [CLI 覆盖契约](docs/AGYFLOW_CLI_OVERRIDE_CONTRACT.md)
- [绑定验证矩阵](docs/AGYFLOW_AUTHORIZATION_BINDING_VALIDATION_MATRIX.md)

Runtime
- [Runtime 接口契约](docs/R2_RUNTIME_INTERFACE_CONTRACT.md)
- [Runtime v2 差距分析](docs/AGYFLOW_RUNTIME_V2_GAP_ANALYSIS.md)
- [真实 Runtime Adapter 验证报告](docs/AGYFLOW_REAL_RUNTIME_ADAPTER_VALIDATION_REPORT.md)

计划与治理
- [Batch 4 收口报告](docs/AGYFLOW_BATCH4_CLOSURE_REPORT.md)
- [Batch 5 最小实现计划](docs/AGYFLOW_BATCH5_MINIMAL_IMPLEMENTATION_PLAN.md)
- [Profile-aware 路由计划](docs/AGYFLOW_PROFILE_AWARE_ROUTING_PLAN.md)
- [Batch 6 MVP 验收计划](docs/AGYFLOW_BATCH6_MVP_ACCEPTANCE_PLAN.md)
- [Runtime 授权请求](docs/AGYFLOW_RUNTIME_AUTHORIZATION_REQUEST.md)

Windows 移植（Batch W）
- [Windows 平台审计](docs/AGYFLOW_WINDOWS_PORTABILITY_AUDIT.md)
- [Windows 实现报告](docs/AGYFLOW_WINDOWS_IMPLEMENTATION_REPORT.md)
- [跨平台验证报告](docs/AGYFLOW_CROSS_PLATFORM_VALIDATION_REPORT.md)
- [Windows 原生验收指南](docs/AGYFLOW_WINDOWS_ACCEPTANCE_GUIDE.md)

历史与审计
- [R0 审计与架构](docs/R0_AUDIT_AND_ARCHITECTURE.md) · [R2 策略执行](docs/R2_POLICY_ENFORCEMENT.md) · [R2-A 全局策略迁移](docs/R2A_GLOBAL_POLICY_MIGRATION.md) · [V4.2 策略对齐](docs/V4.2_POLICY_ALIGNMENT.md) · [V4.2 Runtime 执行层差异](docs/V4.2_RUNTIME_CONFORMANCE_GAP.md) · [安装与回退](docs/INSTALLATION_AND_ROLLBACK.md) · [决策日志](docs/DECISION_LOG.md) · [开发状态](docs/DEVELOPMENT_STATE.md)

## 仓库结构与边界

```text
src/                 Rust CLI（profile/effective/authorization/gate/runtime_adapter/contract/…）
config/              示例与候选配置
constraints/         v4.2 嵌入约束集（指纹冻结）
policy/              v4.2 候选策略包（ROUTING / MODEL_REGISTRY / POLICY / RUNTIME_BINDING）
scripts/             Slurm 提交与全量验证脚本、策略迁移工具
tests/               Rust 集成测试 + 跨语言黄金向量 + Python 独立判据
docs/                规范、验证矩阵、证据与计划文档
native-plugin/       Antigravity 原生插件清单
```

安全边界：不创建生产授权记录、不变更生产授权入口、不改生产 Runtime 状态、不做生产 Worker dispatch、不进行活动策略迁移；二进制发布仅经 Slurm 验证产物；`Cargo.lock` 入库。
