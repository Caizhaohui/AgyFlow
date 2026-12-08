# Runtime Reuse Matrix

[主审计表](R0_AUDIT_AND_ARCHITECTURE.md#runtime-reuse-matrix) 记录各权威组件的源码入口、复用决策与风险。R1 只接通 `REUSE_DIRECTLY` 的只读配置；`REUSE_VIA_ADAPTER` 保留 Runtime 的 writer，待接口版本明确再接通。以下是必须由现有组件回答的验收问题。

| 路径 | 接通验证 |
|---|---|
| 读取状态 | 以项目、工作树为范围，准确区分未初始化、无活跃任务和不可读，并证明整个命令没有写路径 |
| 租约与恢复 | 原生会话拿到本次授予的 fencing token，旧所有权无法由其他项目或调用者误释放 |
| Dispatch 与预算 | 权威拒绝未授权 provider、错误 fallback 顺序和预算不明的请求 |
| Reviewer 与证据 | 包含独立上下文和 revision，实质修改后先前审查不适用于新 revision |
