# 安装与回退

源码构建最低经验证工具链为 Rust 1.89，当前实测平台为 Linux x86_64 与 Git。HPC 构建、测试和 Clippy 在已授权 Slurm 计算节点执行。Windows、macOS、其他架构和非本机文件系统尚未验证。文件身份依赖规范路径与 Git common directory，移动仓库或在不同挂载路径访问可能产生不同项目 ID；跨主机 ID 映射未实现。目录描述符、symlink 拒绝、原子发布和锁语义也需在目标文件系统单独验证。直接试用仓库的 `target/release/agyflow`，或从计算节点安装到单独目录。

```bash
cargo build --release --locked
cargo install --path . --locked --root "$HOME/.local/agyflow"
"$HOME/.local/agyflow/bin/agyflow" --version
```

可选全局配置示例位于 `config/agyflow.example.toml`。仅把已核实的 CLI 与配置路径填入该示例，再由用户放入 XDG 配置目录。全局配置优先读取 `$XDG_CONFIG_HOME/agyflow/config.toml`；如其不存在，会只读兼容旧的 `agy-collab/config.toml`。现有 Runtime 和官方 CLI 保持其独立安装。插件目录是本地静态校验工件。安装 AgyFlow 可执行文件不会激活 Antigravity 插件。

回退时停止使用该二进制或依原安装方式卸载 `agyflow`。如需清理，先保存自建全局配置和各工作树的 `project.toml`。这些路径只含 AgyFlow 配置；Runtime 的归档、数据库与租约仍由原有运维契约处理。
