# 验证记录

| 环境 | 作业 | 证据 |
|---|---|---|
| qfree / vnode1 | 3503643 | 首轮提交通过 Rust 1.89、格式、Clippy、4 个单元与 10 个集成测试、release 构建 |
| qfree / vnode1 | 3503652 | Antigravity stderr 帮助的新回归在修复前按预期失败 |
| qfree / vnode1 | 3503682 | 修改版完成完整格式、Clippy、17 项测试和 release 构建 |
| qfree / vnode1 | 3503701 | 精确源码 revision `63335c121822d5e0df423358cd57498487a26250`，Slurm COMPLETED / 0:0 |

验证命令为 `cargo fmt --all --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked` 和 `cargo build --release --locked`。17 项测试由 4 个单元与 13 个 CLI 集成测试组成，均通过。Rust 为 1.89.0。作业 `3503701` 的日志位于 `target/slurm-3503701.log`。

发布二进制为 `target/release/agy-collab`，版本 0.1.0，大小 2,741,704 字节。该节点构建产物的 SHA-256 为 `3b6410898cc964c09735dc303e2bba817773feae28754ae171a069980ac18f92`。

`target/host-r1-smoke.log` 记录主机只读复验。status 返回 0，权威策略识别为 4.0 并拒绝 V4.2 绑定。doctor 返回 2，已知安装的 OpenCode/Codex 版本为 v2.4.4 / 0.172.0，Antigravity changelog 证据为 1.5.26、精确版本为 UNVERIFIED。start 与 resume dry-run 均返回 2 和空 argv。插件静态严格校验退出码为 0，仅有 generic icon note。

在该次冒烟前后，生产 OMA 数据库、Controller 锁和配额状态文件的 inode、大小、mtime 与 ctime 一致。冒烟未打开生产数据库或发起模型推理。该观察只覆盖测试窗口。
