# 开发状态

| 项目 | 状态 |
|---|---|
| R0 | PARTIALLY_VALIDATED |
| R1 | HOST_VALIDATED（只读能力），MOCK_VALIDATED（策略正例与隔离），真实启动 BLOCKED |
| R2-A 全局策略 | V4.2 已激活，指纹 `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2`，备份与回滚已验证 |
| R2-B 策略执行 | HOST_VALIDATED（`gate` / `contract` / Mock 适配层），独立审查 `PASS_WITH_LIMITATIONS`，真实派发 DENY |
| 实现及验证 Git revision | `e28733a128385e4b453a122de8af45baf6a70225` |
| Independent Review | R1 `PASS`；R2 Codex GPT-6.2 Sol HIGH `PASS_WITH_LIMITATIONS`，绑定 `e28733a` / docs `b613b61` |
| Production Activation | NOT_AUTHORIZED |
| Next Phase | R2 Runtime 接口实现（需要 `allow_oma_patch` 或独立 OMA 分支） |

已完成 R0 审计、R1 Rust CLI、V4.2 候选包与全局迁移、R2 确定性派发门禁和 Runtime 接口契约。全局活动策略现在是唯一的 V4.2 数据配置，`agy-collab policy` 返回 `PASS`。`gate` 在真实环境返回 `DENY`，因为 Runtime 仍未提供项目级只读状态、原子所有权、会话绑定和 conformance 报告。

剩余工作是 OMA Runtime 按 [接口契约](R2_RUNTIME_INTERFACE_CONTRACT.md) 实现只读项目状态与原子交接，并对齐 `routes.py`、`registry/models.json` 和租约标签。专用 Antigravity Agent 与权限链仍需验证。

在 Runtime 契约通过前，`start` / `resume` 保持 `BLOCKED`，`verified_launch_arguments` 为空。生产激活与 OMA 源码修改等待单独授权。参见 [路线图](AGYCOLLAB_ROADMAP_R1_R6.md) 与 [R2 策略执行](R2_POLICY_ENFORCEMENT.md)。
