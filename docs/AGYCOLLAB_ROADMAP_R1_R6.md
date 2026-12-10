# 阶段路线图

| 阶段 | 交付门槛 |
|---|---|
| R1 | 封闭式 Rust CLI、项目标识、策略与 Runtime 绑定检查、隔离验证 |
| R2 | 在现有 Runtime 上发布版本化只读项目状态及授权 Dispatch 契约。仓库门禁已硬化：授权路径禁止策略覆盖，gate 必须协商契约、兼容性并绑定部署身份。全局活动包尚未迁移显式 Architect effort 加固；真实 Runtime 契约仍为 `UNIMPLEMENTED`，派发保持 `DENY` |
| R3 | 会话引用与项目、Worktree、revision、策略绑定。进程与 Slurm reconciliation、单写锁、租约代际和幂等恢复 |
| R4 | 验证真实 headless 流式事件与停止条件。原生 TUI 同时只允许单个持有者，调度职责必须互斥 |
| R5 | 授权后的隔离长稳和跨项目测试，包括退出、重复分派、恢复、配额和修订 |
| R6 | 二进制、依赖检查、插件资源、升级、回退、迁移与运行手册 |

本轮授权覆盖 R2-A 全局策略统一与 R2-B 策略执行门禁。OMA 源码修改范围仍为 `adapter_and_contract_only`。在 Runtime 实现只读项目状态、原子所有权、会话绑定和 conformance 报告之前，不启用任何真实会话或调度。
