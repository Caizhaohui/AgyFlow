# 安装与回退

源码构建最低经验证工具链为 Rust 1.89，当前验证范围为 Linux 与 Git。HPC 使用已授权 Slurm 计算节点。直接试用仓库的 `target/release/agyflow`，或从计算节点安装到单独目录。

```bash
cargo build --release --locked
cargo install --path . --locked --root "$HOME/.local/agyflow"
"$HOME/.local/agyflow/bin/agyflow" --version
```

可选全局配置示例位于 `config/agyflow.example.toml`。仅把已核实的 CLI 与配置路径填入该示例，再由用户放入 XDG 配置目录。全局配置优先读取 `$XDG_CONFIG_HOME/agyflow/config.toml`；如其不存在，会只读兼容旧的 `agy-collab/config.toml`。现有 Runtime 和官方 CLI 保持其独立安装。插件目录是本地静态校验工件。安装 AgyFlow 可执行文件不会激活 Antigravity 插件。

回退时停止使用该二进制或依原安装方式卸载 `agyflow`。如需清理，先保存自建全局配置和各工作树的 `project.toml`。这些路径只含 AgyFlow 配置；Runtime 的归档、数据库与租约仍由原有运维契约处理。
