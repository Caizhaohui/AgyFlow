# AgyFlow

AgyFlow 是官方 Antigravity 与现有协作 Runtime 的 Rust 命令行入口。Antigravity 负责 Controller 决策，Runtime 管理任务、Worker 和所有权。当前版本提供 R1 只读诊断、R2 策略门禁与 Runtime 契约输出。

```bash
agyflow
agyflow doctor --json
agyflow init
agyflow status --json
agyflow policy --json
agyflow gate --json
agyflow contract --json
agyflow policy --policy-dir "$PWD/policy/v4.2-candidate" --json
agyflow start --dry-run
agyflow resume --dry-run
```

无参入口打印状态和可用的检查命令。项目初始化将元数据写入当前工作树根目录的 `.agyflow/project.toml`，在非 Git 目录则写入当前规范化目录下。同一仓库的 Worktree 共享项目 ID，各自保存工作目录。全局配置优先读取 `$XDG_CONFIG_HOME/agyflow/config.toml` 或 `~/.config/agyflow/config.toml`；新配置不存在时，会只读兼容旧的 `agy-collab/config.toml`。

默认策略仍读取本机发现的 `~/.config/ai-collaboration-v4`；这是现有 Runtime 的外部权威目录，不随产品改名。CLI 默认查找常见用户与系统安装目录。其他安装目录可通过全局配置的绝对可执行路径显式绑定。项目元数据仅支持身份和局部测试/HPC 声明。参见 [配置示例](config/agyflow.example.toml)。

`--policy-dir` 是只读覆盖，用于在不改动全局权威配置的情况下校验候选策略包。`policy/v4.2-candidate/` 已于 2026-12-08 安全迁移为全局活动策略（活动指纹 `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2`），迁移、备份与回滚见 [R2-A 全局策略迁移](docs/R2A_GLOBAL_POLICY_MIGRATION.md)。

`gate` 是确定性派发门禁，输出 `ALLOW` / `DENY` 与稳定阻断码；`contract` 输出 OMA Runtime 需要实现的最小只读状态、原子所有权和会话绑定接口。当前真实 Runtime 尚未实现这些接口，因此 `gate` 返回 `DENY`，`start` / `resume` 继续返回 `BLOCKED`。改名保留了 `agy-collab.*` 项目标识、策略指纹算法和 V4.2 Runtime 绑定格式，避免破坏已记录的契约。参见 [R2 策略执行](docs/R2_POLICY_ENFORCEMENT.md) 与 [Runtime 接口契约](docs/R2_RUNTIME_INTERFACE_CONTRACT.md)。

`status` 的正常输出返回 0，启动就绪度由摘要字段表示。策略或诊断有已确认失败时返回 2。当前 `start` 和 `resume`（含 dry-run）返回 2。dry-run 的 `verified_launch_arguments` 是空列表，Runtime 尚无已验证的原子会话绑定与所有权接口。只读状态接口未验证的字段显示 `UNVERIFIED`。

[重命名迁移记录](docs/AGYFLOW_RENAME_MIGRATION_REPORT.md) · [R0 审计与架构](docs/R0_AUDIT_AND_ARCHITECTURE.md) · [V4.2 策略对齐](docs/V4.2_POLICY_ALIGNMENT.md) · [R2-A 全局迁移](docs/R2A_GLOBAL_POLICY_MIGRATION.md) · [R2 策略执行](docs/R2_POLICY_ENFORCEMENT.md) · [Runtime 接口契约](docs/R2_RUNTIME_INTERFACE_CONTRACT.md) · [Runtime 执行层差异](docs/V4.2_RUNTIME_CONFORMANCE_GAP.md) · [R1 实现](docs/AGYCOLLAB_R1_IMPLEMENTATION_REPORT.md) · [R1 验证](docs/AGYCOLLAB_R1_VALIDATION_REPORT.md) · [安装与回退](docs/INSTALLATION_AND_ROLLBACK.md)
