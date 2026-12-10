# R2 策略执行与派发门禁

日期：2026-12-08。状态：`HOST_VALIDATED`（确定性门禁与契约），真实派发 `BLOCKED`。基线 R1 实现 `63335c1`，报告 `38d1de5`。

## 1. 目标与边界

R2 将 AgyFlow 从只读诊断推进到确定性策略执行层：

- 读取活动权威策略，校验版本、结构、指纹与角色集合。
- 提供 `gate` 命令，在任何真实派发之前给出 `ALLOW` / `DENY` 与稳定阻断码。
- 提供 `contract` 命令，输出 OMA Runtime 需要实现的最小接口契约。
- 为缺失的项目级只读状态、原子所有权和会话绑定提供 Mock 适配层，证明门禁的正向路径。
- 不修改 OMA 源码，不打开 Runtime 数据库，不启动 Controller、Worker 或模型调用。

Antigravity 仍是唯一智能 Controller。AgyFlow 只做确定性校验与门禁，不制定开发计划，不选择模型，不编辑代码。

## 2. 新增命令

```bash
agyflow gate --json
agyflow gate --role developer --json
agyflow gate --role reviewer --revision <git-revision> --json
agyflow contract --json
```

角色别名：

| 别名 | V4.2 角色 |
|---|---|
| `controller` | `R0_CONTROLLER` |
| `architect` | `R2_ARCHITECT` |
| `developer` / `complex_developer` | `R3_PRIMARY_DEVELOPER` |
| `routine_developer` | `R4_SECONDARY_DEVELOPER` |
| `reviewer` / `independent_reviewer` | `R8_INDEPENDENT_REVIEWER` |
| `scientist` / `scientific_analyst` | `R7_SCIENTIFIC_ANALYST` |

未知角色返回 `ROLE_UNKNOWN` 和 `ROLE_NOT_AUTHORIZED`。`R9_FINAL_AUDITOR`、`R5_UTILITY_WORKER`、`R6_ADVANCED_DEVELOPER` 等 V4.0 角色不在 V4.2 路由中，因此被拒绝。

## 3. 门禁判定

`gate` 按顺序检查：

1. 策略 `validation = PASS`、`version = 4.2`、指纹存在。
2. Runtime 绑定为 `PASS`。
3. 项目元数据已初始化，Git revision 可用且为 40/64 位十六进制，并与当前 HEAD 一致。
4. 请求角色在活动 `ROUTING.yaml` 的六个授权角色内。
5. Runtime 项目状态为 `AVAILABLE`，`project_id` 与 AgyFlow 项目身份一致，`root` 与当前工作树一致。
6. Controller 所有权为 `HELD`，项目匹配，worktree 匹配，Controller CLI 为 `agy`，fencing token 与 lease ID 非空，心跳不超过 180 秒。
7. 会话为 `BOUND`，项目、worktree、revision、策略指纹均匹配，且 session 引用与 lease ID 非空。
8. 所有权 session 引用与会话 session 引用一致，所有权 lease ID 与会话 lease ID 一致。
9. Runtime 执行层 conformance 为 `CONFORMANT`，策略指纹匹配，runtime revision 非空。

任一条件不满足即 `DENY`，退出码 2。阻断码是稳定的 ASCII 标识，便于 CI 和 Runtime 日志消费。完整映射见 [Runtime 接口契约](R2_RUNTIME_INTERFACE_CONTRACT.md)。门禁 JSON 不原样回显未知角色或非法 revision，并对已填充的 session 引用做 `[REDACTED]` 处理。

`gate`、`start` 和 `resume` 是授权路径，拒绝 `--policy-dir`。候选包只能用 `policy`、`status`、`doctor` 和 `contract` 等诊断命令校验；诊断输出用 `source = OVERRIDE` 标明来源。生产授权始终读取全局权威目录。

## 4. 当前真实环境结果

全局策略已于 2026-12-08 迁移到 V4.2，活动指纹 `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2`。`policy` 返回 `PASS`，`runtime.binding` 返回 `PASS`。迁移记录见 [R2-A 全局策略迁移](R2A_GLOBAL_POLICY_MIGRATION.md)。

真实 `gate` 结果：

```text
decision = DENY
role     = R3_PRIMARY_DEVELOPER
blockers = RUNTIME_PROJECT_UNVERIFIED
           RUNTIME_OWNERSHIP_UNVERIFIED
           RUNTIME_SESSION_UNVERIFIED
           RUNTIME_CONFORMANCE_UNVERIFIED
```

原因：

- Runtime 没有项目级、无副作用的只读状态接口。`oma_cli.py status` 使用可写连接，不能作为 AgyFlow 的数据源。
- `ControllerLease` 没有 `project_id`，不能安全绑定 Antigravity 原生会话。
- Runtime `routes.py` 仍使用 V4.0 路由，`registry/models.json` 仍是 2026-11-22 旧语义，`oma_runtime.py` 租约标签仍写 `glm-5.3`。conformance 未实现，因此不能报告 `CONFORMANT`。
- 专用 Antigravity Agent 与权限链仍未验证。

这些阻断是预期结果。策略文件统一不等于运行时授权。

## 5. 契约与 Mock

`contract --json` 输出 `agy-collab.runtime-contract` v1，包含七个能力：

- `project_status`
- `ownership_status`
- `ownership_acquire`
- `ownership_release`
- `session_verify`
- `session_bind`
- `conformance_report`

契约明确要求：项目作用域、无 schema migration、无日志写入、无锁所有权变更、无 Worker 启动、原子 fencing、陈旧持有者拒绝、未知状态 fail closed。`ownership_status` 与 `session_verify` 是只读能力，`ownership_acquire`、`ownership_release`、`session_bind` 是修改 Runtime 的原子能力，契约对两者分开描述。

`src/runtime_adapter.rs` 的 `UnavailableRuntime` 是生产默认实现，全部返回 `UNVERIFIED`。测试用 `MockRuntime` 覆盖：

- 全部满足：`ALLOW`。
- 项目未注册：`RUNTIME_PROJECT_NOT_REGISTERED`。
- 所有权未持有：`RUNTIME_OWNERSHIP_NOT_HELD`。
- 外部 Controller：`CONTROLLER_NOT_ANTIGRAVITY`。
- 心跳过旧：`RUNTIME_OWNERSHIP_HEARTBEAT_STALE`。
- fencing token 缺失：`RUNTIME_OWNERSHIP_FENCE_MISSING`。
- 所有权与会话引用不一致：`RUNTIME_OWNERSHIP_SESSION_MISMATCH`。
- 所有权缺少 session 引用：`RUNTIME_OWNERSHIP_SESSION_REFERENCE_MISSING`。
- 所有权 revision 与当前 HEAD 不一致：`RUNTIME_OWNERSHIP_REVISION_MISMATCH`。
- 所有权策略指纹不匹配：`RUNTIME_OWNERSHIP_POLICY_MISMATCH`。
- 所有权与会话 lease 不一致：`RUNTIME_OWNERSHIP_LEASE_MISMATCH`。
- 所有权或会话 worktree 不一致：`RUNTIME_OWNERSHIP_WORKTREE_MISMATCH`、`RUNTIME_SESSION_WORKTREE_MISMATCH`。
- 所有权缺少 session 引用、revision 或策略指纹不匹配：`RUNTIME_OWNERSHIP_SESSION_REFERENCE_MISSING`、`RUNTIME_OWNERSHIP_REVISION_MISMATCH`、`RUNTIME_OWNERSHIP_POLICY_MISMATCH`。
- revision 不匹配：`RUNTIME_SESSION_REVISION_MISMATCH`。
- 执行层漂移：`RUNTIME_CONFORMANCE_DRIFT`。
- 执行层指纹不匹配：`RUNTIME_CONFORMANCE_POLICY_MISMATCH`。
- 非法或非当前 revision：`REVISION_INVALID`、`REVISION_NOT_CURRENT`。
- 未知角色：`ROLE_UNKNOWN`、`ROLE_NOT_AUTHORIZED`。

单元测试 `mock_available_reaches_allow` 证明门禁在契约全部满足时能返回 `ALLOW`，不是因为逻辑写死而永久拒绝。

## 6. 验证证据

Slurm `qfree` 作业 `3504329` 在 revision `e28733a128385e4b453a122de8af45baf6a70225` 上通过：

- `cargo fmt --all --check`
- `cargo clippy --all-targets --locked -- -D warnings`
- 10 个单元测试
- 16 个 CLI 集成测试
- release 构建

主机只读验证：

```text
policy   : version=4.2 validation=PASS fingerprint=16b73f3e... binding=PASS
gate     : DENY (4 个 Runtime 契约阻断)
contract : agy-collab.runtime-contract v1 UNIMPLEMENTED
```

`init` 已为当前仓库创建本地 `.agyflow/project.toml`（gitignored），因此 `gate` 不再报告 `PROJECT_NOT_INITIALIZED`。

## 7. 剩余工作

1. OMA Runtime 实现 `project_status` 的只读、项目级、无副作用接口。
2. 实现只读 `ownership_status`，并扩展 `ControllerLease` 或新增原子交接接口，加入 `project_id`、fencing token、策略指纹和 revision。
3. 实现 `session_verify` 与 `session_bind`，把 Antigravity 原生会话引用绑定到项目与 revision。
4. 实现 `conformance_report`，对齐 `routes.py`、`registry/models.json` 和租约标签。
5. 验证专用 Antigravity Agent、规则加载和权限约束。
6. 在上述证据齐全后，重新运行 `gate`，只有 `ALLOW` 才允许真实 `start` / `resume`。

在完成这些工作前，`start` 与 `resume` 继续保持 `BLOCKED`，`verified_launch_arguments` 为空。

## 8. 独立审查

R2 第一次独立审查由 Codex GPT-6.2 Sol HIGH 在独立只读会话执行，绑定 revision `765a676` 与文档 `433fe92`，结论为 `AMEND_REQUIRED`。审查发现并推动修正了：

- 迁移活动检查在 binding/DB 不可读时仍放行，`--force` 可绕过，SQLite URI 未转义；
- 多文件替换可能留下混合策略，回滚在校验备份前覆盖活动文件；
- 迁移写入存在路径替换与符号链接风险；
- 门禁缺少 root、fence、心跳、session 引用、conformance 指纹和 revision 一致性校验；
- 契约缺少 `ownership_status`、`session_verify`、`session_bind` 与能力特定字段；
- `--policy-dir` 跟随目录符号链接，门禁回显未校验输入；
- 迁移历史首个指纹错误，活动策略仍含 `CANDIDATE_NOT_DEPLOYED`。

最终 Codex GPT-6.2 Sol HIGH 第十轮结论为 `PASS_WITH_LIMITATIONS`，绑定 code `e28733a` 与 docs `b613b61`。剩余限制为 OMA writer TOCTOU、真实 Runtime 静默与独立 scheduler accounting，均为 `UNVERIFIED`。详见 [R2 独立审查](AGYCOLLAB_R2_INDEPENDENT_REVIEW.md)。
