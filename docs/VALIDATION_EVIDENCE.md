# 验证记录

| 环境 | 作业 | 证据 |
|---|---|---|
| qfree / vnode1 | 3503643 | 首轮提交通过 Rust 1.89、格式、Clippy、4 个单元与 10 个集成测试、release 构建 |
| qfree / vnode1 | 3503652 | Antigravity stderr 帮助的新回归在修复前按预期失败 |
| qfree / vnode1 | 3503682 | 修改版完成完整格式、Clippy、17 项测试和 release 构建 |
| qfree / vnode1 | 3503701 | 精确源码 revision `63335c121822d5e0df423358cd57498487a26250`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3503842 | V4.2 候选包与只读 `--policy-dir`，精确源码 revision `40b4cc2a9008a51feedb888dd88ee826c87d900b`，Slurm COMPLETED / 0:0 |

验证命令为 `cargo fmt --all --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked` 和 `cargo build --release --locked`。Rust 为 1.89.0。作业 `3503701` 通过 4 个单元与 13 个 CLI 集成测试；作业 `3503842` 通过 4 个单元与 14 个 CLI 集成测试，新增候选包校验与相对路径拒绝用例。日志分别位于 `target/slurm-3503701.log` 与 `target/slurm-3503842.log`。

`40b4cc2` 的发布二进制 SHA-256 为 `d444f2031ab0d6ad85f75e44364b712ff2e50f586e4d5430291624211ecf7c1a`。候选包通过 `agy-collab policy --policy-dir <绝对路径> --json` 返回 `version = 4.2`、`validation = PASS`、`runtime.binding = PASS`，指纹为 `94cf7cf918d279aab2160b65c83a990b374434d660030dffaebcb498dd98008b`。未指定 `--policy-dir` 时，现行全局 V4.0 配置仍返回 `validation = FAIL` 和退出码 2。候选策略下的 `start --dry-run` 仍返回 `BLOCKED`，`verified_launch_arguments` 为空。相对 `--policy-dir` 被拒绝并返回结构化 JSON 错误。

发布二进制为 `target/release/agy-collab`，版本 0.1.0。`40b4cc2` 构建产物大小为 2,762,184 字节，SHA-256 为 `d444f2031ab0d6ad85f75e44364b712ff2e50f586e4d5430291624211ecf7c1a`。

`target/host-r1-smoke.log` 记录主机只读复验。status 返回 0，权威策略识别为 4.0 并拒绝 V4.2 绑定。doctor 返回 2，已知安装的 OpenCode/Codex 版本为 v2.4.4 / 0.172.0，Antigravity changelog 证据为 1.5.26、精确版本为 UNVERIFIED。start 与 resume dry-run 均返回 2 和空 argv。插件静态严格校验退出码为 0，仅有 generic icon note。

在该次冒烟前后，生产 OMA 数据库、Controller 锁和配额状态文件的 inode、大小、mtime 与 ctime 一致。冒烟未打开生产数据库或发起模型推理。该观察只覆盖测试窗口。
