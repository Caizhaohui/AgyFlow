# 安装与回退

源码构建最低经验证工具链为 Rust 1.89，当前实测平台为 Linux x86_64 与 Git。HPC 构建、测试和 Clippy 在已授权 Slurm 计算节点执行。Windows、macOS、其他架构和非本机文件系统尚未验证。文件身份依赖规范路径与 Git common directory，移动仓库或在不同挂载路径访问可能产生不同项目 ID；跨主机 ID 映射未实现。目录描述符、symlink 拒绝、原子发布和锁语义也需在目标文件系统单独验证。默认 Cargo 配置下可直接试用仓库的 `target/release/agyflow`；如配置了其他 target directory，应使用 Cargo 实际输出路径。

```bash
cargo build --release --locked
cargo install --path . --locked --root "$HOME/.local/agyflow"
"$HOME/.local/agyflow/bin/agyflow" --version
```

`scripts/slurm_verify.sh` 通过 `scripts/submit_slurm_verify.sh` 提交：包装脚本自动 pin 当前 `HEAD`，并从该 revision 提取 verifier 字节与其 SHA-256 一并交给 `sbatch`。验证只覆盖**已提交**的内容：工作树中未提交的修改和 untracked 文件都不会进入 pinned archive，因此提交前须先 commit，并在作业日志中核对 `source_revision` 与预期 commit 一致。需要分配账户或 QoS 时，可把 `sbatch` 选项传给包装脚本，例如 `scripts/submit_slurm_verify.sh --account <account> --qos <qos>`；`--export`、`--chdir` 和目标脚本仍由包装脚本控制。不要直接 `sbatch scripts/slurm_verify.sh`；它需要包装脚本提供的 revision 与 verifier digest 环境变量。授权的 policy-migration wrapper 不做 PATH 查找：默认只接受 `/usr/bin/python3` 或 `/usr/local/bin/python3`；其他环境必须显式设置绝对路径 `AGYFLOW_PYTHON`，且解释器不得位于 checkout 内。验证作业始终在 job-private 的 Cargo target 目录中构建并 smoke-test release binary，不会把产物写入共享 target。成功日志输出 `verified_binary_for_AGYFLOW_BIN=...`，指向保留的、job-specific 验证产物；该路径是验证 provenance 的权威二进制，不是共享 `release/agyflow` alias。任何单独授权的 policy-migration 命令都必须显式选择此日志中的路径，例如：

```bash
AGYFLOW_BIN="/absolute/path/from/verified_binary_for_AGYFLOW_BIN" \
AGYFLOW_BIN_SHA256="<published_verified_sha256>" \
  python3 scripts/policy_migration.py plan
```

`AGYFLOW_BIN_SHA256` 必须与 Slurm 日志中的 `published_verified_sha256` 一致；脚本会重新计算所选可执行文件的哈希并拒绝不匹配的输入。

不要在 Slurm 验证后依赖未绑定 revision 的默认 `target/release/agyflow`。本轮未执行 policy migration 或生产操作；apply、rollback 与 verify 仍须遵循各自授权和 Runtime 保全要求。

可选全局配置示例位于 `config/agyflow.example.toml`。仅把已核实的 CLI 与配置路径填入该示例，再由用户放入 XDG 配置目录。全局配置优先读取 `$XDG_CONFIG_HOME/agyflow/config.toml`；如其不存在，会只读兼容旧的 `agy-collab/config.toml`。现有 Runtime 和官方 CLI 保持其独立安装。插件目录是本地静态校验工件。安装 AgyFlow 可执行文件不会激活 Antigravity 插件。

回退时停止使用该二进制或依原安装方式卸载 `agyflow`。如需清理，先保存自建全局配置和各工作树的 `project.toml`。这些路径只含 AgyFlow 配置；Runtime 的归档、数据库与租约仍由原有运维契约处理。
