# R1 验证报告

| 验收项 | 结果 | 证据范围 |
|---|---|---|
| 格式、Clippy、编译、release | PASS | Slurm qfree 作业 3503701，Rust 1.89.0 |
| 单元、集成 | PASS | 4 单元 + 13 集成，临时目录 |
| 合法路由、非法 fallback、指纹 | MOCK_VALIDATED | 合成 V4.2 正例与错误变体；主机的 V4.0 策略正确被拒绝 |
| 缺失 Runtime、异常输入、只读状态 | MOCK_VALIDATED / HOST_VALIDATED | 缺失/非法绑定与未验证状态分开报告 |
| 工作树、同名项目、symlink、隔离 | MOCK_VALIDATED | 临时本地 Git 和文件系统 |
| Dry-run 与阻断 | MOCK_VALIDATED / HOST_VALIDATED | 真实 CLI 候选不被拉起。两条入口均返回 2 和空 argv |
| 原生 CLI 的覆盖 | HOST_VALIDATED（诊断） | OpenCode、Codex 版本实测。Antigravity 帮助已确认，changelog 版本证据限定 |
| Health、专用 Agent、会话与所有权 | BLOCKED | 缺少可信的项目级只读状态、原子会话绑定和权限证据 |
| Runtime 保全 | HOST_VALIDATED（只读冒烟） | 关键状态元数据的一致性，见原始证据 |
| 独立审查 | [独立审查记录](AGYCOLLAB_R1_INDEPENDENT_REVIEW.md) | 固定实现 revision |
| 生产验证 | 未执行 | 生产激活未授权 |

本轮开发未修改生产项目、生产插件或全局策略，未使用生产 Dispatch，也未执行 Git push。已有生产状态保持由原 Runtime 管理。具体命令、日志路径和产物校验值见 [验证记录](VALIDATION_EVIDENCE.md)。
