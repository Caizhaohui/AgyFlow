# AgyFlow Windows Acceptance Guide (Batch W Handoff)

状态：**`READY_FOR_WINDOWS_NATIVE_ACCEPTANCE`**（AgyFlow 侧尚未在真实 Windows 原生执行）。
候选分支：`feature/windows-portability`（已推送至 `https://github.com/Caizhaohui/AgyFlow`，未合并 `main`）。
目标：在用户的 Windows 电脑上完成原生构建、测试、隔离验证与安全契约验收；验收通过后再启动
QuotaFlow 试点。本文不假设已安装全部工具，先检查再安装。

> 重要边界：AgyFlow Windows CLI 可测试 ≠ 整个多模型开发系统可用。`gate` 仍为 `DENY`、
> `start`/`resume` 仍为 `BLOCKED`、Runtime v2 未激活、OMA 可写执行层未 Windows 化；
> 本机仅做验证，不安装系统服务、不进行生产激活。

## 1. 获取源码（PowerShell / Git Bash 均可）

```powershell
git clone https://github.com/Caizhaohui/AgyFlow.git
cd AgyFlow
git fetch origin
git switch feature/windows-portability
git rev-parse --verify HEAD
```

验收绑定代码 revision 应为 `3e656e78185c8d8d6f8f7fe431406c73b9115014`（分支 HEAD 若包含
后续文档提交，以 `git log --oneline` 中代码提交为准；文档提交不改变二进制源码）。
不要 `git checkout main` 或合并分支。

## 2. Rust MSVC 环境检查与前置要求

在 PowerShell 中检查：

```powershell
where.exe cargo
where.exe rustc
rustc --version
rustc -vV
cargo --version
```

要求 Rust 1.89+ 稳定工具链，host 推荐 `x86_64-pc-windows-msvc`。若未安装：

1. 安装 **Visual Studio Build Tools 2022**（Microsoft C++ Build Tools 工作负载），
   勾选 “Desktop development with C++” / MSVC v143 与 Windows 10/11 SDK。
   官方入口：<https://visualstudio.microsoft.com/visual-cpp-build-tools/>。
2. 安装 Rust（`rustup` 默认 MSVC host）：<https://rustup.rs/> 或
   `winget install Rustlang.Rustup`。
3. 重新打开 PowerShell，确认 `rustc -vV` 的 host 为 `x86_64-pc-windows-msvc`，且
   `cargo build` 可链接（若 `link.exe` 缺失，打开 “Developer PowerShell for VS” 或运行
   `vcvars64.bat` 后再执行）。
4. 不需要管理员权限安装服务；HPC 侧不生成 Windows EXE，交叉链接工具链（MinGW/MSVC linker）
   不是验收必需项。

## 3. Git 与 Python 环境检查

```powershell
where.exe git
git --version
python --version
py -3 --version
```

- **Git for Windows**：建议默认安装在 `C:\Program Files\Git`（提供
  `C:\Program Files\Git\cmd\git.exe`）。AgyFlow 只接受绝对可信的 Git `.exe`，并拒绝项目目录内
  同名程序；若使用便携版，确保其目录在 `PATH` 中且不是项目目录。
- **Python 3.11+**：黄金向量与 OMA 只读契约需要 Python 3.11+（`sqlite3.deserialize`）。
  安装位置建议 `C:\Program Files\Python311` 或
  `%LOCALAPPDATA%\Programs\Python\Python311`（AgyFlow Runtime Adapter 候选目录会查找
  `Program Files\Python3xx` 与 `%LOCALAPPDATA%\Programs\Python\Python3xx`）。若 `where python`
  指向 Microsoft Store 占位符，请在“设置 → 应用执行别名”关闭或安装真实 Python 后重试。

## 4. 执行 `scripts\verify.ps1`

在仓库根目录运行（PowerShell 5.1 或 PowerShell 7 均可）：

```powershell
powershell -ExecutionPolicy Bypass -File scripts\verify.ps1
```

脚本依次执行，任一步失败即非零退出：

1. `cargo fmt --all -- --check`
2. `cargo clippy --locked --all-targets -- -D warnings`
3. `cargo test --locked`（单元 + CLI + 退出码 + `tests/windows_smoke.rs` Windows 原生安全测试）
4. `cargo build --release --locked`
5. Python 黄金向量：`python -I -m unittest discover -s tests -p "test_*.py"`
6. **隔离发布 CLI smoke**：在一次性 fixture 的 `project/home/xdg/APPDATA/LOCALAPPDATA/TEMP`
   中运行 `status --json`（根不逃逸）、`gate --json`（退出 2 且 `DENY/NOT_BOUND/UNIMPLEMENTED`）、
   `start --dry-run`（退出 2、`BLOCKED`、空验证参数）；Git 配置使用 `NUL` 隔离。
7. 输出并保存证据：`source_revision`、`target_triple`、`rustc`、`cargo_lock_sha256`、
   `binary_sha256`、`manifest` 与 `manifest_sha256`（位于
   `target\windows-verify-artifacts\MANIFEST.json`）。

手动等价命令：

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python -I -m unittest discover -s tests -p "test_*.py"
.\target\release\agyflow.exe status --json
.\target\release\agyflow.exe gate --json   # 预期退出码 2，decision=DENY
```

记录输出中的 revision 与 SHA-256，回填到 `docs/VALIDATION_EVIDENCE.md`（或验收记录文件），
但不要把本机用户名/绝对路径提交回公开仓库。

## 5. 配置目录与独立 Windows 配置模板

目录优先级：

- 用户目录：`HOME`（若设置、绝对且存在）→ `USERPROFILE`。
- 配置根：`XDG_CONFIG_HOME` → `APPDATA` → `%USERPROFILE%\AppData\Roaming`；
  `agyflow\` 位于其下，默认 `profiles\`、`authorizations\` 也在其下。
- 默认策略目录（外部权威目录，保持外部语义）：
  `%USERPROFILE%\.config\ai-collaboration-v4`。
- 项目元数据：在项目根运行 `agyflow init` 写入 `<project>\.agyflow\project.toml`（幂等）。
- Windows 旧 `agy-collab\` 回退已禁用；不要从 Linux 复制授权记录（`project_id`/`worktree_id`
  由规范化路径派生，跨平台会变化；Windows 上需重新准备隔离验收记录）。

独立验收用配置模板（先创建目录）：

```powershell
$Xdg = Join-Path $env:TEMP "agyflow-acceptance-xdg"
New-Item -ItemType Directory -Force -Path (Join-Path $Xdg "agyflow\profiles") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $env:USERPROFILE ".config\ai-collaboration-v4") | Out-Null
```

放到 `<配置根>\agyflow\config.toml` 的示例（`schema = 2`）：

```toml
schema = 2

[profiles]
default = "standard"
project_selection = "DENY"

[authorizations]
# 留空使用默认 <config root>\agyflow\authorizations；
# 自定义目录必须是盘符绝对路径（如 C:\agyflow-fixtures\authorizations），
# 不接受相对路径、含 . / .. 的分量、UNC、\\?\、ADS 冒号、保留设备名或尾点/尾空格。
```

Profile 文件放入 `<配置根>\agyflow\profiles\standard.toml`，内容按团队策略与 Registry 要求；
不要伪造模型/Provider/effort/capability。默认策略目录缺失/未授权时 `config validate` 与
`gate` 仍应失败关闭，这是预期行为。

## 6. Agent / CLI 探测步骤

```powershell
.\target\release\agyflow.exe contract --json
.\target\release\agyflow.exe doctor --json
.\target\release\agyflow.exe doctor --profile standard --json
```

- 候选目录：`%USERPROFILE%\.local\bin`、`%USERPROFILE%\.opencode\bin`、
  `%LOCALAPPDATA%\Programs`、`Program Files`、`Program Files (x86)`（自动补 `.exe`）。
- `agy` / `codex` / `opencode` 可执行文件必须位于上述可信目录或显式绝对路径，且解析结果在项目
  目录内一律拒绝；Windows 仅接受原生 `.exe`（拒绝 `.bat`/`.cmd` 隐式 `cmd.exe` 启动）。
- `doctor` 在一次性隔离临时 HOME/scratch 中执行固定元数据参数（`--help`/`--version`/
  `changelog`），4s 超时、2MiB 上限、清空环境变量；超时/超限/格式不符都失败关闭。
- **注意**：`doctor` 只探测元数据与参数兼容性，不证明模型推理、权限链、session 绑定或
  生产可派发；`gate` 仍预期 `DENY`。

## 7. Windows 安全验收步骤（建议逐项复测并记录）

在隔离 fixture 目录（不要使用生产配置或唯一真实授权目录）执行：

1. **Reparse point 拒绝**：在 `<配置根>\agyflow\profiles\` 或自定义 profiles 目录创建
   junction/symlink 指向外部目录或文件；`profiles list --json` / `config validate` 必须以
   `PROFILE_PATH_INVALID` 失败关闭。授权目录同理报 `AUTHORIZATION_RECORD_INVALID`。
2. **外部命名空间拒绝**：`[authorizations] dir` 或 `[profiles] dir` 使用相对路径、含 `..`、
   UNC（`\\server\share\...`）、扩展路径（`\\?\C:\...`）、ADS（`C:\...\file:stream`）、
   保留设备名（`CON`、`NUL.txt`、`COM¹`、`LPT²` 等）、尾点/尾空格 → 必须失败关闭。
3. **项目内拒绝**：把授权目录/可执行文件指向当前项目工作树内路径 → 必须
   `AUTHORIZATION_RECORD_INVALID` 或执行解析失败关闭。
4. **大小写变体撤销**：在授权目录放置 `REVOKED.TOML`（非精确 `revoked.toml`）→ 记录集必须
   失败关闭，不得静默忽略撤销。
5. **并发初始化不覆盖**：同一项目并行运行多个 `agyflow init` → 全部成功或安全退出，最终只有
   一份 `project.toml`，既有有效字节不被覆盖，无 `.tmp` 临时文件残留；已有损坏文件必须
   原样保留并退出 2。
6. **Unicode/空格路径**：在中文与空格路径项目运行 `status --json`、`init`、`config`；
   输出 `project.root` 不得带 `\\?\` 前缀且应指向项目根。
7. **进程生命周期**：`doctor` 探测挂起 CLI 时 4s 超时并清理子进程树（`taskkill /T /F`）；
   无残留探针进程；Runtime Adapter 只读 `contract` 能力且 5s 超时、≤1MiB、失败回退 legacy；
   不调用可写 `status`/`tick`。
8. **字节兼容**：无 Profile 时 `gate --json`/旧诊断路径保持既有输出与退出码；`gate` 必须
   返回 `DENY`、`binding = NOT_BOUND`、contract `UNIMPLEMENTED`；`start --dry-run` 必须
   `BLOCKED` 且 `verified_launch_arguments = []`，不得启动 Antigravity/Codex/OpenCode。
9. **隔离性**：`scripts\verify.ps1` 的 release smoke 不得读取真实宿主配置、Runtime 或会话
   状态；用 fixture 标记确认未触碰真实 `%APPDATA%`/`%USERPROFILE%` 配置。

记录系统版本、Rust 版本、`verify.ps1` 输出的 revision/SHA-256、每项测试结果。任何一项不能证明
Windows 等效安全时按失败关闭处理，不绕过检查。

## 8. OMA Runtime 部署与集成前置要求

- OMA 只读候选源码在本地隔离仓库 `08_oma-runtime-windows`（分支
  `feature/windows-portability`，commit `d83f634`），**未发布到 GitHub**；活动 Runtime 未修改。
  如需在 Windows 验收，请从本地隔离副本获取源码（不要从活动 Runtime 复制状态）。
- Windows 原生测试（需 Python 3.11+）：

```powershell
cd <oma-runtime-windows checkout>
python -B -m pytest -q tests/test_v42_readonly_contract.py tests/test_v42_readonly_windows.py
```

Linux 上已验证 152 passed / 6 skipped（6 项 `NATIVE_TEST_PENDING`）；Windows 原生运行结果需
单独回填。OMA 只读候选未实现 `ownership_*`/`session_*`，Windows 100755 模式按 dirty 失败关闭。
- **集成前置条件**：部署并激活 Windows Runtime 前，必须先获新授权完成 OMA 可写执行层 Windows
  化（状态机/lease/dispatch/SQLite 写与 WAL/worker/Slurm/预算与配额）并重新验收；不得创建第二套
  Runtime/Controller，不得未经许可发布 OMA 源码；当前 `gate` 保持 `DENY`、`start`/`resume`
  保持 `BLOCKED`。仅部署只读 `contract` 候选不足以让多模型系统可用。

## 9. 故障排查

| 症状 | 排查 |
|---|---|
| `cargo` 找不到 `link.exe` | 使用 Visual Studio Installer 安装 C++ Build Tools + Windows SDK；在 Developer PowerShell 中重试 |
| `PROFILE_PATH_INVALID` / `AUTHORIZATION_RECORD_INVALID` | 检查 junction/symlink、相对/UNC/`\\?\`、ADS、保留设备名、尾点空格、大小写变体 `REVOKED.TOML`、项目内路径、文件大小/BOM/UTF-8 |
| `GLOBAL_CONFIG_SCHEMA_UNSUPPORTED` | 全局配置 `schema` 只能为 1 或 2；按模板修正 |
| Git 解析失败 | 确认 Git for Windows 位于默认路径或受信 PATH；拒绝项目目录内 `git.exe` |
| `PROJECT_SCOPED_READ_ONLY_CONTRACT_MISSING` / `gate` DENY | 预期：尚无 Windows Runtime 只读契约部署；不要修改/绕过检查 |
| Python 黄金向量失败 | `python --version` 确认 ≥3.11；`verify.ps1` 打印实际解释器路径 |
| `verify.ps1` 的 `gate` 报退出码非 2 | 查看 fixture 输出；确认未读取真实宿主配置（脚本应已隔离环境）；不要禁用隔离 |
| `scripts\verify.ps1` 无法执行 | 使用 `powershell -ExecutionPolicy Bypass -File ...`；确认 PowerShell 5.1+ 与 `cargo`/`rustc`/`git`/Python 在 PATH |
| 期望交叉链接 EXE | 本批次不要求 HPC 生成 EXE；按本指南在 Windows 原生 MSVC 构建即可 |

## 10. 使用 Codex CLI 辅助执行（可选）

若希望由 Codex 在 Windows 上代为跑验收，可在已 checkout `feature/windows-portability` 的仓库根目录
启动 `codex`，并粘贴以下约束清晰的提示（前提是已安装 Git for Windows、Rust MSVC 工具链与
Python 3.11+）：

```text
You are on a Windows host in the AgyFlow repository checkout on branch
feature/windows-portability. Perform the native acceptance steps documented in
docs/AGYFLOW_WINDOWS_ACCEPTANCE_GUIDE.md:
1. Run scripts\verify.ps1 with PowerShell and report source_revision,
   target_triple, cargo_lock_sha256, binary_sha256 and manifest manifest_sha256.
2. Run isolated security checks from section 7 using disposable fixture
   directories only; do not modify production config, %USERPROFILE% policy,
   policy/* files, Cargo.lock, or source code.
3. Report failures with exact output; do not bypass checks or merge branches.
Do not push, do not modify remote main, do not create releases, and do not
activate production Runtime or start QuotaFlow.
```

若 Codex 发现环境缺失（例如 MSVC linker 或 Python），让它先报告缺失项与对应安装步骤，再按
§2/§3 安装后重跑；不要让它修改安全测试或策略文件来“通过”验证。

## 11. 交接检查单

- [ ] `git switch feature/windows-portability` 后运行 `scripts\verify.ps1` 全绿，保存 manifest 与 SHA-256。
- [ ] 按 §7 完成安全验收 1–9 并保存独立 fixture 记录（不提交真实用户名/内部路径）。
- [ ] 回填 `WINDOWS_NATIVE_*` 状态、revision、binary/manifest SHA-256 到验证记录。
- [ ] 如需 OMA Windows 验收：在本地隔离副本运行 §8 原生测试并记录；未获新授权前不部署/不激活可写 Runtime。
- [ ] 验收通过后才启动 QuotaFlow 试点；生产激活保持禁止。
