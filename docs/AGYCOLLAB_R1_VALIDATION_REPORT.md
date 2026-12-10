# R1 验证报告

| 验收项 | 结果 | 证据范围 |
|---|---|---|
| 格式、Clippy、编译、release | PASS | Slurm qfree 作业 3507629，干净 revision `ea2b1ab97b9e1365a4fc966a114d8b489474390a`，Rust 1.89.0 |
| 单元、集成 | PASS | 11 单元 + 18 CLI + 2 exit-code 测试；旧 metadata、XDG fallback 与隔离 fixture 使用临时目录 |
| 合法路由、非法 fallback、指纹 | MOCK_VALIDATED | 合成 V4.2 正例与错误变体；主机的 V4.0 策略正确被拒绝 |
| 缺失 Runtime、异常输入、只读状态 | MOCK_VALIDATED / HOST_VALIDATED | 缺失/非法绑定与未验证状态分开报告 |
| 工作树、同名项目、symlink、隔离 | MOCK_VALIDATED | 临时本地 Git 和文件系统 |
| Dry-run 与阻断 | MOCK_VALIDATED / HOST_VALIDATED | 真实 CLI 候选不被拉起。两条入口均返回 2 和空 argv |
| 原生 CLI 的覆盖 | PARTIALLY_VALIDATED（诊断） | 2026-12-08 只读复核 OpenCode v2.4.5、Codex 0.172.0 与 Antigravity changelog 1.5.26；OpenCode 超出代码审计基线 v2.4.4，`doctor` 因此报 `UNVERIFIED`。无推理或真实 session |
| Health、专用 Agent、会话与所有权 | BLOCKED | 缺少可信的项目级只读状态、原子会话绑定和权限证据 |
| Runtime 保全 | HOST_VALIDATED（只读冒烟） | 关键状态元数据的一致性，见原始证据 |
| 独立审查 | PASS（代码 revision `dfca42e`；`81b7d97` 待复审） | 多轮只读复审的 P1/P2 已修复；独立只读会话对 `dfca42e` 给出 0 P1 / 0 P2，其 P3 一致性建议随后采纳并形成 `81b7d9731b7926604160500b58e7713d0f5ddd5b`，该修订由 Slurm 作业 `3518435` 验证。文档 revision 复审见[审查记录](AGYCOLLAB_R1_INDEPENDENT_REVIEW.md) |
| 生产验证 | 未执行 | 生产激活未授权 |

本轮开发未修改生产项目、生产插件或全局策略，未使用生产 Dispatch，也未执行 Git push。已有生产状态保持由原 Runtime 管理。具体命令、日志路径和产物校验值见 [验证记录](VALIDATION_EVIDENCE.md)。
