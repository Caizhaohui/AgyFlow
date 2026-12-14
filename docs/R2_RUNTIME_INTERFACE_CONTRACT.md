# R2 Runtime 接口契约

版本：`agy-collab.runtime-contract` v1。状态：`UNIMPLEMENTED`。本契约描述 OMA Runtime 在 `adapter_and_contract_only` 范围内需要提供的最小接口。AgyFlow 不修改 OMA 源码；在接口实现之前，真实适配器返回 `UNVERIFIED`，派发门禁 fail closed。

机器可读版本：

```bash
agyflow contract --json
```

## 1. 能力

| 能力 | 只读 | 原子 | 修改 Runtime | 用途 |
|---|---|---|---|---|
| `project_status` | 是 | 否 | 否 | 项目域内的任务、Dispatch、配额、Worker 摘要 |
| `ownership_status` | 是 | 否 | 否 | 只读 Controller 租约摘要：持有者、revision、策略指纹、fence 存在性、心跳年龄 |
| `ownership_acquire` | 否 | 是 | 是 | 原子授予项目级 Controller 租约与 fencing token |
| `ownership_release` | 否 | 是 | 是 | 仅按 fencing token 释放租约，拒绝陈旧或外部持有者 |
| `session_verify` | 是 | 否 | 否 | 验证已有 Antigravity 原生会话绑定到项目、工作树、revision、策略指纹和租约 |
| `session_bind` | 否 | 是 | 是 | 创建或替换原生会话绑定 |
| `conformance_report` | 是 | 否 | 否 | 报告 Runtime 路由、模型注册表和租约标签是否与活动策略一致 |

## 2. 请求字段

所有能力共有：

```text
schema
version
project_id
```

能力特定字段：

| 能力 | 额外请求字段 |
|---|---|
| `project_status` | `root`、`worktree`、`revision`、`policy_fingerprint` |
| `ownership_status` | `worktree`、`revision`、`policy_fingerprint` |
| `ownership_acquire` | `root`、`worktree`、`revision`、`policy_fingerprint` |
| `ownership_release` | `fencing_token` |
| `session_verify` | `worktree`、`revision`、`policy_fingerprint` |
| `session_bind` | `worktree`、`revision`、`policy_fingerprint`、`session_ref`、`fencing_token` |
| `conformance_report` | `policy_fingerprint` |

`project_id` 是 AgyFlow 的项目身份，来自 Git common dir 的规范路径；`root` 与 `worktree` 是规范化绝对路径；`revision` 是 40 或 64 位十六进制 Git revision；`policy_fingerprint` 是四份策略文档的长度定界 SHA-256。

## 3. 响应字段

| 能力 | 响应字段 |
|---|---|
| `project_status` | `state`、`reason_code`、`project_id`、`root`、`observed_revision`、`policy_fingerprint`、`tasks_total`、`tasks_active` |
| `ownership_status` | `state`、`reason_code`、`project_id`、`worktree`、`controller_cli`、`session_ref`、`lease_id`、`fencing_token_present`、`heartbeat_age_s`、`observed_revision`、`policy_fingerprint` |
| `ownership_acquire` | `state`、`reason_code`、`project_id`、`policy_fingerprint`、`fencing_token`、`lease_id`、`expires_at`、`session_ref_present` |
| `ownership_release` | `state`、`reason_code`、`project_id`、`policy_fingerprint`、`released` |
| `session_verify` | `state`、`reason_code`、`project_id`、`worktree`、`session_ref`、`lease_id`、`observed_revision`、`policy_fingerprint` |
| `session_bind` | `state`、`reason_code`、`project_id`、`worktree`、`session_ref`、`lease_id`、`observed_revision`、`policy_fingerprint` |
| `conformance_report` | `state`、`reason_code`、`project_id`、`deployed_runtime_path`、`runtime_revision`、`audited_code_revision`、`policy_fingerprint`、`issues` |

`fencing_token` 只在 `ownership_acquire` 响应中返回。只读状态只返回 `fencing_token_present`，不传输 fencing token。`ownership_status`、`session_verify` 与 `session_bind` 返回 `session_ref` 与 `lease_id`，供门禁比较；门禁 JSON 对已填充的 `session_ref` 做 `[REDACTED]` 处理。

## 4. 建议命令

以下命令是接口形态建议，当前不存在：

```text
oma-runtime contract project-status --project-id <id> --root <path> --worktree <path> --revision <rev> --policy-fingerprint <fp> --json
oma-runtime contract ownership-status --project-id <id> --worktree <path> --revision <rev> --policy-fingerprint <fp> --json
oma-runtime contract ownership-acquire --project-id <id> --root <path> --worktree <path> --revision <rev> --policy-fingerprint <fp> --json
oma-runtime contract ownership-release --project-id <id> --fencing-token <token> --policy-fingerprint <fp> --json
oma-runtime contract session-verify --project-id <id> --worktree <path> --revision <rev> --policy-fingerprint <fp> --json
oma-runtime contract session-bind --project-id <id> --worktree <path> --revision <rev> --policy-fingerprint <fp> --session-ref <ref> --fencing-token <token> --json
oma-runtime contract conformance --project-id <id> --policy-fingerprint <fp> --json
```

如果 OMA 选择 JSON-RPC 或 Python API，字段语义保持不变。AgyFlow 只依赖稳定的结构化结果，不解析自由文本。

## 5. 状态

| 能力 | 允许状态 |
|---|---|
| `project_status` | `AVAILABLE`、`NOT_REGISTERED`、`MISMATCH`、`UNVERIFIED` |
| `ownership` | `HELD`、`NOT_HELD`、`STALE`、`MISMATCH`、`UNVERIFIED` |
| `session` | `BOUND`、`NOT_BOUND`、`REVISION_MISMATCH`、`UNVERIFIED` |
| `conformance` | `CONFORMANT`、`DRIFT`、`UNVERIFIED` |

## 6. 保证

- `project_status` 不执行 schema migration。
- `project_status` 不写日志或事件。
- `project_status` 不获取 Controller 锁，不改变租约所有权。
- `project_status` 不启动 Worker，不发起模型调用。
- `ownership_status` 只读，不修改租约。
- `session_verify` 只读，不创建绑定。
- `conformance_report` 只读，不创建绑定，并必须绑定部署路径、release revision、audited revision 与策略指纹。`state = CONFORMANT` 时 `issues` 必须为空；非空 `issues` 必须被消费方视为阻断，不得只当作注记。`audited_code_revision` 必须等于 `RUNTIME_BINDING.yaml` 的 `audited_code_revision`，不是「本次审计所依据的 revision」。
- 只读 ownership 状态返回 `fencing_token_present`，不返回可用的 fencing token。
- 所有权交接是原子的，并由 fencing token 约束。
- 陈旧持有者必须被拒绝，不能隐式接管。
- 每个响应都绑定项目与策略指纹。
- 未知或未验证状态一律 fail closed。

## 7. 错误码

```text
PROJECT_NOT_REGISTERED
PROJECT_MISMATCH
OWNERSHIP_NOT_HELD
OWNERSHIP_STALE
OWNERSHIP_MISMATCH
SESSION_NOT_BOUND
REVISION_MISMATCH
POLICY_FINGERPRINT_MISMATCH
CONFORMANCE_UNVERIFIED
CONFORMANCE_DRIFT
UNSUPPORTED
```

### 7.1 契约 v2 计划追加（未生效）

以下 reason code 与字段属于契约 v2。v1 的 `error_codes` 是封闭列表，因此它们**不得**在 v1 中出现；v2 落地时必须显式追加并同步 [Schema §8.2](AGYFLOW_PROFILE_SCHEMA_SPEC.md#82-runtime-契约-v2-新增码4b)。

| 新增 | 类型 | 说明 |
|---|---|---|
| `EFFECTIVE_CONFIG_MISMATCH` | reason code | 回显的有效配置指纹与 AgyFlow 解析结果不一致 |
| `WORKTREE_CONFIG_MISMATCH` | reason code | 同一 `project_id` 下 worktree 与有效配置绑定不一致 |
| `ROUTE_UNAUTHORIZED` | reason code | 收到未授权角色、模型或回退 |
| `effective_config_fingerprint` | 响应字段 | 逐角色绑定所依据的有效配置指纹 |
| `worktree` | 响应字段 | 有效配置绑定的 worktree |

对应 AgyFlow 门禁阻断码为 `RUNTIME_EFFECTIVE_CONFIG_MISMATCH`、`RUNTIME_WORKTREE_CONFIG_MISMATCH`、`RUNTIME_ROUTE_UNAUTHORIZED`，只在 v2 生效后使用；Runtime reason code 不带 `RUNTIME_` 前缀，两者不得混用。

## 8. AgyFlow 侧适配

`src/runtime_adapter.rs` 定义 `RuntimeAdapter` trait：

```rust
pub trait RuntimeAdapter {
    fn project_status(&self, project: &Project) -> ProjectStatus;
    fn ownership_status(&self, project: &Project, policy_fingerprint: Option<&str>) -> OwnershipStatus;
    fn session_status(&self, project: &Project, policy_fingerprint: Option<&str>) -> SessionStatus;
    fn conformance_status(&self, project: &Project, policy_fingerprint: Option<&str>) -> ConformanceStatus;
    fn compatibility_status(&self) -> CompatibilityStatus;
    fn contract_status(&self) -> ContractStatus;
}
```

- `UnavailableRuntime` 是生产默认实现，所有能力返回 `UNVERIFIED`，不打开 Runtime 数据库，不猜测状态。
- `RUNTIME_BINDING.yaml` 的 `deployed_runtime_path` 必须是绝对规范路径：不得包含符号链接组件或 `..`。AgyFlow 对 binding root 与迁移工具采用同一拒绝语义；符号链接式发布需要改用独立 provision 的期望 root 比对，而不是放宽本检查。
- binding 失败原因可区分：缺失、格式非法、root 非规范、config 覆盖不一致、入口文件缺失，分别给出不同 `blocked_reason`，避免运维只看到单一通用原因。
- `MockRuntime` 是测试用适配层，覆盖 `AVAILABLE`、`NOT_REGISTERED`、`NOT_HELD`、`HELD` 且心跳过旧、外部 Controller、缺失 fence、session 引用不一致、lease 不一致、worktree 不一致、revision 不一致、conformance 指纹/root/release/audit revision 不一致、`CONFORMANT` 携带 issues 等状态。单元测试证明：只有 Mock 全部满足时门禁才会返回 `ALLOW`，因此门禁逻辑本身不是永久拒绝。

## 9. 门禁映射

`agyflow gate` 将适配器状态映射为稳定阻断码：

| 条件 | 阻断码 |
|---|---|
| 策略校验失败 | `POLICY_VALIDATION_FAILED` |
| 策略版本不是 4.2 | `POLICY_VERSION_NOT_V4_2` |
| 策略指纹不可用 | `POLICY_FINGERPRINT_UNAVAILABLE` |
| Runtime 绑定失败 | `RUNTIME_BINDING_FAILED` |
| 项目未初始化 | `PROJECT_NOT_INITIALIZED` |
| 无 Git revision | `PROJECT_REVISION_UNAVAILABLE` |
| revision 非 40/64 位十六进制 | `REVISION_INVALID` |
| revision 与当前 HEAD 不同 | `REVISION_NOT_CURRENT` |
| 角色未知或未授权 | `ROLE_UNKNOWN`、`ROLE_NOT_AUTHORIZED` |
| 项目未验证/未注册/ID 不匹配/root 不匹配 | `RUNTIME_PROJECT_UNVERIFIED`、`RUNTIME_PROJECT_NOT_REGISTERED`、`RUNTIME_PROJECT_MISMATCH`、`RUNTIME_PROJECT_ROOT_MISMATCH` |
| 所有权未验证/未持有/陈旧/不匹配 | `RUNTIME_OWNERSHIP_UNVERIFIED`、`RUNTIME_OWNERSHIP_NOT_HELD`、`RUNTIME_OWNERSHIP_STALE`、`RUNTIME_OWNERSHIP_MISMATCH` |
| Controller 不是 Antigravity | `CONTROLLER_NOT_ANTIGRAVITY` |
| fencing token 缺失 | `RUNTIME_OWNERSHIP_FENCE_MISSING` |
| 所有权缺少 session 引用 | `RUNTIME_OWNERSHIP_SESSION_REFERENCE_MISSING` |
| 所有权 revision 与当前 revision 不一致 | `RUNTIME_OWNERSHIP_REVISION_MISMATCH` |
| 所有权策略指纹不匹配 | `RUNTIME_OWNERSHIP_POLICY_MISMATCH` |
| 心跳缺失或超过 180 秒 | `RUNTIME_OWNERSHIP_HEARTBEAT_STALE` |
| 所有权 worktree 与当前工作树不一致 | `RUNTIME_OWNERSHIP_WORKTREE_MISMATCH` |
| 所有权 lease ID 缺失 | `RUNTIME_OWNERSHIP_LEASE_MISSING` |
| 所有权与 session 引用不一致 | `RUNTIME_OWNERSHIP_SESSION_MISMATCH` |
| 所有权与 session lease ID 不一致 | `RUNTIME_OWNERSHIP_LEASE_MISMATCH` |
| 会话未验证/未绑定/项目或 revision 不匹配 | `RUNTIME_SESSION_UNVERIFIED`、`RUNTIME_SESSION_NOT_BOUND`、`RUNTIME_SESSION_PROJECT_MISMATCH`、`RUNTIME_SESSION_REVISION_MISMATCH` |
| 会话缺少原生引用 | `RUNTIME_SESSION_REFERENCE_MISSING` |
| 会话 worktree 与当前工作树不一致 | `RUNTIME_SESSION_WORKTREE_MISMATCH` |
| 会话 lease ID 缺失 | `RUNTIME_SESSION_LEASE_MISSING` |
| 会话策略指纹不匹配 | `RUNTIME_SESSION_POLICY_MISMATCH` |
| 执行层未验证/漂移 | `RUNTIME_CONFORMANCE_UNVERIFIED`、`RUNTIME_CONFORMANCE_DRIFT` |
| 执行层策略指纹不匹配 | `RUNTIME_CONFORMANCE_POLICY_MISMATCH` |
| 执行层项目不一致 | `RUNTIME_CONFORMANCE_PROJECT_MISMATCH` |
| 执行层部署路径不一致 | `RUNTIME_CONFORMANCE_ROOT_MISMATCH` |
| 执行层 `CONFORMANT` 但携带 issues | `RUNTIME_CONFORMANCE_ISSUES_REPORTED` |
| 执行层 release revision 不匹配或不可用 | `RUNTIME_CONFORMANCE_REVISION_MISMATCH`、`RUNTIME_CONFORMANCE_REVISION_UNAVAILABLE` |
| 执行层 audit revision 不匹配或不可用 | `RUNTIME_CONFORMANCE_AUDIT_REVISION_MISMATCH`、`RUNTIME_CONFORMANCE_AUDIT_REVISION_UNAVAILABLE` |
| Controller 兼容性未协商/失败 | `RUNTIME_COMPATIBILITY_UNVERIFIED`、`RUNTIME_COMPATIBILITY_FAILED` |
| Runtime 契约未实现/版本不匹配 | `RUNTIME_CONTRACT_UNIMPLEMENTED`、`RUNTIME_CONTRACT_VERSION_MISMATCH` |
| Runtime 契约能力缺失 | `RUNTIME_CONTRACT_PROJECT_STATUS_MISSING` 等能力级阻断码 |

`decision = ALLOW` 仅当阻断列表为空。门禁正常输出返回 0，拒绝返回 2。`ALLOW` 不代表已经派发，它只表示前置契约全部满足。
