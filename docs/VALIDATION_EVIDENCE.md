# 验证记录

| 环境 | 作业 | 证据 |
|---|---|---|
| qfree / vnode1 | 3503643 | 首轮提交通过 Rust 1.89、格式、Clippy、4 个单元与 10 个集成测试、release 构建 |
| qfree / vnode1 | 3503652 | Antigravity stderr 帮助的新回归在修复前按预期失败 |
| qfree / vnode1 | 3503682 | 修改版完成完整格式、Clippy、17 项测试和 release 构建 |
| qfree / vnode1 | 3503701 | R1 精确源码 revision `63335c121822d5e0df423358cd57498487a26250`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3503842 | V4.2 候选包与只读 `--policy-dir`，revision `40b4cc2a9008a51feedb888dd88ee826c87d900b`，Slurm COMPLETED / 0:0 |
| qfree / vnode1 | 3503931 | R2 门禁与契约（初版候选），revision `01445a0c62163b5bcbcdbbfb525c206234fe5f5f`，Slurm COMPLETED / 0:0 |
| qfree / vnode1 | 3503951 | 最终候选绑定修正与 R2 回归，精确源码 revision `765a6769a05b537282ca4d623ec24ba74f72511b`，Slurm COMPLETED / 0:0 |

验证命令为 `cargo fmt --all --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked` 和 `cargo build --release --locked`。Rust 为 1.89.0。作业 `3503701` 通过 4 个单元与 13 个 CLI 集成测试；作业 `3503842` 通过 4 个单元与 14 个 CLI 集成测试；作业 `3503931` 与 `3503951` 均通过 8 个单元与 16 个 CLI 集成测试，覆盖门禁、契约、Mock 正向路径、未知角色与 Runtime 阻断。日志分别位于 `target/slurm-3503701.log`、`target/slurm-3503842.log`、`target/slurm-3503931.log` 与 `target/slurm-3503951.log`。

`765a676` 的发布二进制为 `target/release/agy-collab`，版本 0.1.0，大小 2,831,816 字节，SHA-256 为 `d0872d381a746bd3dda88991a3b9eec03cad8ed6e9aca581f775e5b94e191068`。该二进制与 `01445a0` 的构建产物相同。

## V4.2 候选包与全局迁移

候选包通过 `agy-collab policy --policy-dir <绝对路径> --json` 返回 `version = 4.2`、`validation = PASS`、`runtime.binding = PASS`，候选指纹为 `4a4aaea35f6f7bab4c278c26977178954cafad71bc2bcb54500e7b038caeef35`。相对 `--policy-dir` 被拒绝并返回结构化 JSON 错误。

2026-12-08 执行全局迁移。迁移前 Runtime 活动租约 0、非终态任务 0、`oma_runtime.py` 未运行。只读检查使用 `mode=ro&immutable=1`；早期检查产生的 0 字节 `-wal`/`-shm` 已清理，`oma.db` 大小与 mtime 未变。备份位于 `~/.config/ai-collaboration-v4/backup-v40-20261208T055601Z/`，清单为同目录下 `MANIFEST.json`。迁移后活动策略为 `version = 4.2`、`validation = PASS`、`runtime.binding = PASS`，活动指纹为 `5c7ec2bc1b309d2583a2741a0c70b9b0034a38af9902e7bd3c9755b88d506e99`。临时副本上的 `apply -> rollback` 已验证可恢复 V4.0 指纹 `9fe98b...`。

## R2 门禁与契约（迁移后主机只读验证）

```text
agy-collab policy   : version=4.2 validation=PASS binding=PASS
agy-collab gate     : decision=DENY
blockers            : RUNTIME_PROJECT_UNVERIFIED
                      RUNTIME_OWNERSHIP_UNVERIFIED
                      RUNTIME_SESSION_UNVERIFIED
                      RUNTIME_CONFORMANCE_UNVERIFIED
agy-collab contract : agy-collab.runtime-contract v1 UNIMPLEMENTED
```

`init` 已为当前仓库创建本地 `.agycollab/project.toml`（gitignored），因此门禁不再报告 `PROJECT_NOT_INITIALIZED`。未知角色 `R9_FINAL_AUDITOR` 返回 `ROLE_UNKNOWN` 与 `ROLE_NOT_AUTHORIZED`。候选策略与真实策略下的 `start --dry-run` 均返回 `BLOCKED`，`verified_launch_arguments` 为空。

`target/host-r1-smoke.log` 记录迁移前的 R1 主机只读复验。status 返回 0，权威策略当时识别为 4.0 并拒绝 V4.2 绑定。doctor 返回 2，已知安装的 OpenCode/Codex 版本为 v2.4.4 / 0.172.0，Antigravity changelog 证据为 1.5.26、精确版本为 UNVERIFIED。start 与 resume dry-run 均返回 2 和空 argv。插件静态严格校验退出码为 0，仅有 generic icon note。

在该次冒烟前后，生产 OMA 数据库、Controller 锁和配额状态文件的 inode、大小、mtime 与 ctime 一致。冒烟未打开生产数据库或发起模型推理。该观察只覆盖测试窗口。
