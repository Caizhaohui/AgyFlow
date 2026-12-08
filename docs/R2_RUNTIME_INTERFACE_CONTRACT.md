# R2 Runtime 接口契约

版本：`agy-collab.runtime-contract` v1。状态：`UNIMPLEMENTED`。本契约描述 OMA Runtime 在 `adapter_and_contract_only` 范围内需要提供的最小接口。AgyCollab 不修改 OMA 源码；在接口实现之前，真实适配器返回 `UNVERIFIED`，派发门禁 fail closed。

可通过以下命令查看机器可读版本：

```bash
agy-collab contract --json
```

## 1. 能力

| 能力 | 只读 | 原子 | 修改 Runtime | 用途 |
|---|---|---|---|---|
| `project_status` | 是 | 否 | 否 | 项目域内的任务、Dispatch、配额、Worker 摘要 |
| `ownership_acquire` | 否 | 是 | 是 | 原子授予项目级 Controller 租约与 fencing token |
| `ownership_release` | 否 | 是 | 是 | 仅按 fencing token 释放租约，拒绝陈旧或外部持有者 |
| `session_binding` | 是 | 是 | 否 | 将 Antigravity 原生会话绑定到项目、工作树、revision、策略指纹和租约 |
| `conformance_report` | 是 | 否 | 否 | 报告 Runtime 路由、模型注册表和租约标签是否与活动策略一致 |

## 2. 请求字段

所有能力必须接受以下字段：

```text
schema
version
project_id
root
worktree
revision
policy_fingerprint
```

`project_id` 是 AgyCollab 的项目身份，来自 Git common dir 的规范路径；`root` 和 `worktree` 是规范化绝对路径；`revision` 是 40 或 64 位十六进制 Git revision；`policy_fingerprint` 是四份策略文档的长度定界 SHA-256。

## 3. 响应字段

```text
state
reason_code
project_id
observed_revision
policy_fingerprint
fencing_token
heartbeat_at
```

`state` 必须是第 5 节列出的值之一。未实现或无法验证时必须返回 `UNVERIFIED` 或 `UNSUPPORTED`，不得返回推测值。

## 4. 建议命令

以下命令是接口形态建议，当前不存在：

```text
oma-runtime contract project-status --project-id <id> --root <path> --json
oma-runtime contract ownership-acquire --project-id <id> --revision <rev> --policy-fingerprint <fp> --json
oma-runtime contract ownership-release --fencing-token <token> --json
oma-runtime contract session-bind --project-id <id> --revision <rev> --policy-fingerprint <fp> --json
oma-runtime contract conformance --policy-fingerprint <fp> --json
```

如果 OMA 选择 JSON-RPC 或 Python API，字段语义保持不变。AgyCollab 只依赖稳定的结构化结果，不解析自由文本。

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

## 8. AgyCollab 侧适配

`src/runtime_adapter.rs` 定义 `RuntimeAdapter` trait：

```rust
pub trait RuntimeAdapter {
    fn project_status(&self, project: &Project) -> ProjectStatus;
    fn ownership_status(&self, project: &Project) -> OwnershipStatus;
    fn session_status(&self, project: &Project, policy_fingerprint: Option<&str>) -> SessionStatus;
    fn conformance_status(&self, policy_fingerprint: Option<&str>) -> ConformanceStatus;
}
```

- `UnavailableRuntime` 是生产默认实现，所有能力返回 `UNVERIFIED`，不打开 Runtime 数据库，不猜测状态。
- `MockRuntime` 是测试用适配层，覆盖 `AVAILABLE`、`NOT_HELD`、`REVISION_MISMATCH`、`DRIFT`、外部 Controller 等状态。单元测试证明：只有 Mock 全部满足时门禁才会返回 `ALLOW`，因此门禁逻辑本身不是永久拒绝。

## 9. 门禁映射

`agy-collab gate` 将适配器状态映射为稳定阻断码：

| 条件 | 阻断码 |
|---|---|
| 策略校验失败 | `POLICY_VALIDATION_FAILED` |
| 策略版本不是 4.2 | `POLICY_VERSION_NOT_V4_2` |
| 项目未初始化 | `PROJECT_NOT_INITIALIZED` |
| 无 Git revision | `PROJECT_REVISION_UNAVAILABLE` |
| 角色未知或未授权 | `ROLE_UNKNOWN`、`ROLE_NOT_AUTHORIZED` |
| 项目状态未验证/未注册/不匹配 | `RUNTIME_PROJECT_UNVERIFIED`、`RUNTIME_PROJECT_NOT_REGISTERED`、`RUNTIME_PROJECT_MISMATCH` |
| 所有权未验证/未持有/陈旧/不匹配 | `RUNTIME_OWNERSHIP_UNVERIFIED`、`RUNTIME_OWNERSHIP_NOT_HELD`、`RUNTIME_OWNERSHIP_STALE`、`RUNTIME_OWNERSHIP_MISMATCH` |
| Controller 不是 Antigravity | `CONTROLLER_NOT_ANTIGRAVITY` |
| 会话未验证/未绑定/revision 或指纹不匹配 | `RUNTIME_SESSION_UNVERIFIED`、`RUNTIME_SESSION_NOT_BOUND`、`RUNTIME_SESSION_REVISION_MISMATCH`、`RUNTIME_SESSION_POLICY_MISMATCH` |
| 执行层未验证或漂移 | `RUNTIME_CONFORMANCE_UNVERIFIED`、`RUNTIME_CONFORMANCE_DRIFT` |

`decision = ALLOW` 仅当阻断列表为空。门禁正常输出返回 0，拒绝返回 2。`ALLOW` 不代表已经派发，它只表示前置契约全部满足。
