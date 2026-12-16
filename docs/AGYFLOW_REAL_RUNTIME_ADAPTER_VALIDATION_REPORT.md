# AgyFlow Real Runtime Adapter Validation Report

状态：`RUNTIME_READONLY_ADAPTER_VALIDATED`
Revision：`ffbf8d0`（Slurm `3563355`，binary `55a5c3af…478245`，manifest `52636dc7…4c92b6`）
范围：只读查询与 fail-closed；无任何 Runtime v2 行为修改、无生产状态副作用。

## 1. 三项连接状态审计结论（Phase 5.1 起点）

| 项 | 审计结论 |
|---|---|
| 1. OMA 真实只读接口 | **已实现但未可用**：Track B 隔离候选 `feature/v4.2-readonly-contract`（`abc0c1f`，Slurm 测试 `3559389` 151/151、集成 `3559390` PASS）在 OMA 仓库实现了只读契约，但状态为 `CANDIDATE / ISOLATED_ONLY / NOT_ACTIVATED`；其隔离工作区 `/tmp/opencode/oma-trackb` 已随服务器重启丢失，且从未部署。现部署 `~/.local/share/ai-routing/oma-v4-runtime` 为 V4.0（`oma_cli.py` 仅有可写 `status`/`tick`，无 `contract` 子命令）。 |
| 2. AgyFlow Rust Adapter | **此前未实现**：仅 `UnavailableRuntime`（fail-closed）与测试专用 `MockRuntime`。 |
| 3. CLI 对真实 Adapter 的实际调用 | **此前未接线**：`gate` 固定传 `UnavailableRuntime`。 |

结论：外部 Python 集成脚本 PASS 不等于 Rust Adapter 接线；在现有“隔离候选代码 + 只读接口开发”授权下，本轮实现了最小真实 Adapter 并由 CLI gate 实际调用。

## 2. 实现摘要（`src/runtime_adapter.rs`）

- 新增 `DeployedRuntime`：以 `policy.runtime.root`（RUNTIME_BINDING.yaml 的 canonical `deployed_runtime_path`）为唯一信任锚。
- 按 R2 契约冻结命令形态调用 `<root>/scripts/oma_cli.py contract <capability> --json …`，**仅四个只读能力**：`project-status`、`ownership-status`、`session-verify`、`conformance`；三个写能力（`ownership_acquire/release`、`session_bind`）永不调用，恒报 missing。
- 字面解释器候选 `/usr/bin/python3`、`/usr/local/bin/python3`、`/bin/python3`；`env_clear` + `PATH=/usr/bin:/bin` + `LC_ALL=C`；stdin/stderr 关闭，stdout 管道；固定 5s 超时（到时 kill + wait 收割）；输出 ≤1 MiB。
- 严格 JSON 校验：精确键集（未知字段拒绝）、状态词表、40/64 hex 标识符、绝对无 `..` 路径、无控制字符的 reason_code/issues、布尔/数值类型；`AVAILABLE`/`CONFORMANT` 的身份绑定字段缺失即拒绝；`project_id`/`root` 与当前 project 不一致即拒绝。
- **字节兼容策略**：任何失败（无 root/入口/解释器、spawn 失败、超时、非零退出、畸形输出、schema 不符）一律回退到既有 `UnavailableRuntime` 的逐字节相同 legacy 结果——前任 gate 字节兼容夹具（`predecessor_gate_5984036.json.tmpl`）继续原样通过。
- `contract_status`：四个只读能力全部观察到才给 `negotiated_version = 1`，写能力恒 missing → `state = UNIMPLEMENTED` → gate `RUNTIME_CONTRACT_UNIMPLEMENTED`；`compatibility_status` 恒 `UNVERIFIED`（契约 v1 无此能力）——**gate 无论如何 DENY**。
- `reason` 字段类型 `&'static str` → `String`（JSON 序列化形状不变，字节兼容不受影响）；trait `project_status` 增加 `policy_fingerprint` 参数以匹配契约请求字段（AgyFlow 内部接口调整，gate 调用点同步）。

## 3. Slurm 验证结果（`ffbf8d0`，job `3563355`；判定用例另见 `3563306`/`3563326`/`3563349` 调试链）

| 要求 | 用例（`tests/cli.rs`） | 结果 |
|---|---|---|
| project_status | `real_runtime_adapter_reports_contract_states…`：合规 fixture 返回全部四能力，gate JSON 呈 `AVAILABLE`/`HELD`/`BOUND`/`CONFORMANT` 且 `reason=CONTRACT_OK` | PASS |
| conformance_report | 同上（`CONFORMANT` + issues 空）；`…surfaces_conformance_policy_mismatch`：fp 不一致 → `RUNTIME_CONFORMANCE_POLICY_MISMATCH` | PASS |
| Runtime revision binding | binding 校验（canonical root + 入口文件）继续生效；`…surfaces_revision_and_policy_mismatches`：runtime 自报 `BOUND` 但 revision 不同 → gate **独立**比对并阻断 `RUNTIME_SESSION_REVISION_MISMATCH` | PASS |
| Project/worktree identity | 响应 `project_id`/`root` 与 project 不一致 → 解析拒绝回退 UNVERIFIED（单测）；gate 身份比对不变 | PASS |
| Policy consistency | `RUNTIME_CONFORMANCE_POLICY_MISMATCH` / `RUNTIME_OWNERSHIP_POLICY_MISMATCH` / `RUNTIME_SESSION_POLICY_MISMATCH` 路径由 gate 独立比对 | PASS |
| Malformed response | 截断 JSON fixture → UNVERIFIED + `PROJECT_SCOPED_READ_ONLY_CONTRACT_MISSING`，gate `RUNTIME_PROJECT_UNVERIFIED`；单测覆盖未知字段/错类型/坏状态/控制字符/遍历路径/非对象 | PASS |
| Timeout/unavailable | `sleep 60` fixture → 5s 超时 kill+reap → UNVERIFIED；无 root/入口/解释器 → 同 fail-closed | PASS |
| Revision mismatch | 见上 `RUNTIME_SESSION_REVISION_MISMATCH`（含 `decision=DENY`） | PASS |
| 只读无生产状态副作用 | fixture 脚本对任何非 `contract` 调用写 `state/WROTE_<cmd>` 标记；断言 `state/` 恒为空（adapter 从不调 `status`/`tick`，从不写库） | PASS |
| 保持 fail-closed | 完美只读响应下 gate 仍 `DENY`（`RUNTIME_CONTRACT_UNIMPLEMENTED` + `RUNTIME_COMPATIBILITY_UNVERIFIED`）；owner/session/conformance/contract 全链阻断码不变 | PASS |
| 字节兼容（既有保证） | 前任 gate 夹具在新 adapter 下逐字节通过（端点缺失路径 legacy 输出） | PASS |

单测新增：`runtime_adapter::deployed_runtime_tests`（合法四能力映射、畸形全谱拒绝、写能力恒 missing）。

## 4. 边界与诚实声明

- 本验证证明 **AgyFlow 侧 Adapter 与 gate 独立校验职责**已接线并通过契约合规 fixture；**OMA 侧 `contract` 端点本身仍未部署**（V4.0 部署只回 `usage` 退出 2；Track B 候选未激活且工作区丢失）。对现部署的每次 gate 调用都会真实探测并 fail-closed——这正是期望行为。
- 契约合规 fixture 是隔离测试装置，不是生产端点；OMA 侧端点激活/部署属 Runtime 侧授权（见 `AGYFLOW_RUNTIME_AUTHORIZATION_REQUEST.md`）。
- 无生产状态修改、无 Worker dispatch、无授权入口变更；`~/.config/ai-collaboration-v4/` 未触碰。
