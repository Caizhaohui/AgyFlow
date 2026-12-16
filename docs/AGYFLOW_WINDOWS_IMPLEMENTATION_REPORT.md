# AgyFlow Windows Implementation Report (Batch W + W7 finalization)

- AgyFlow 最终验证代码 revision：`3e656e78185c8d8d6f8f7fe431406c73b9115014`（分支 `feature/windows-portability`，持久化 worktree `07_agyflow-windows`）
- Linux 完整回归：Slurm `3565168`（124 单元 + 60 CLI + 3 exit-code + 50 Python = 237 passed；release/smoke/manifest 通过）
- Windows 目标检查：Slurm `3565180`（MSVC/GNU `cargo check --locked --all-targets` 与 `cargo clippy -- -D warnings` 全部通过）
- OMA 只读候选：`08_oma-runtime-windows` 分支 `feature/windows-portability` revision `d83f634a4845924d6ddb2cbee43c4a326e35ab16`；Linux Slurm `3565181`：152 passed / 6 skipped（Windows-only 测试标记 `NATIVE_TEST_PENDING`）
- 状态：`READY_FOR_WINDOWS_NATIVE_ACCEPTANCE`（AgyFlow 侧）；生产激活保持 `PRODUCTION_ACTIVATION_BLOCKED`

## 1. 结构

```text
src/platform.rs            PAL 公开接口（目录/文件句柄、发布、进程、发现、路径规范化）
src/platform_unix.rs       Unix 后端（保持既有 rustix openat/O_NOFOLLOW/fd 语义）
src/platform_windows.rs    Windows 后端（std-only 安全 API，零 unsafe）
src/process.rs             Git/probe 用有界进程捕获（unlinked 临时文件，避免 pipe 阻塞）
```

- `unsafe_code = "forbid"` 保持；无新增依赖；`Cargo.lock` 不变；`rustix` 保持在
  `[target.'cfg(unix)'.dependencies]`。
- Platform 无关逻辑与期望值未改；Linux 测试计数与基线 `3563355` 一致
  （124 / 60 / 3 / 50）。

## 2. W7.1 独立复审与最小修复

独立 Codex CLI `gpt-6.2-sol` HIGH（只读沙箱，`e2ecbaf` 基线）结论为
`AMEND_REQUIRED`，确认 9 项问题；以下最小修复已纳入 `3e656e7`：

1. **启动路径 canonicalize `\\?\` 误拒**：新增 `platform::canonicalize`
   仅剥离内部盘符 verbatim 前缀并拒绝 UNC/外部扩展输入；`config.rs`、
   `project.rs`、`runtime.rs`、`probe.rs` 全部迁移；profile/authorization 的
   pinned/custom 路径改用 `open_absolute_dir`/`open_dir` 从盘符根逐分量打开，
   不再写死 `/`；路径比较改为 `same_path`/`path_within`（Windows 大小写不敏感、
   保留盘符）；`has_dangling_symlink` 跨平台处理盘符 Prefix。
2. **父目录替换/TOCTOU**：Windows `DirHandle` 保留从盘符根到自身的完整祖先
   句柄链；目录句柄共享模式 `FILE_SHARE_READ|WRITE`（不含 DELETE），文件句柄
   `FILE_SHARE_READ`；逐分量 reparse/类型检查 + canonical 复核；残留窗口按失败
   关闭并列入原生验收。没有使用不安全 Job Object/FFI；不扩大重写范围。
3. **并发初始化覆盖**：Windows 发布改为 `create_new` 临时文件 + `sync_all` +
   `std::fs::hard_link` 无覆盖发布；`AlreadyExists` 永不覆盖既有文件；写入/同步
   失败清理 temp，仅移除本调用成功创建的目标。新增并发 init 原生测试。
4. **Runtime Adapter 阻塞/残留**：改用 unlinked 临时文件捕获 stdout，不再
   wait-before-drain，也无 detach 管道读线程；统一 5s 截止时间与 1MiB 上限，
   超时/超限经 `platform::kill_probe_tree` 清理并仅回收一次；Python 以 `-I`
   隔离调用，并同时排除 Runtime root 与项目根内解释器。
5. **verify.ps1 隔离与退出码**：release smoke 改在一次性 fixture
   project/home/xdg/APPDATA/LOCALAPPDATA/TEMP 中执行，明确受信 Git PATH 与
   `GIT_CONFIG_GLOBAL=NUL`、`GIT_CONFIG_NOSYSTEM=1`、
   `AGYFLOW_TEST_ISOLATE_GIT_CONFIG=1`；校验 `status` 根不逃逸、`gate --json`
   为 `DENY/NOT_BOUND/UNIMPLEMENTED` 且退出 2、`start --dry-run` 为
   `BLOCKED` 且验证参数为空；用显式 `$global:LASTEXITCODE` 修复 PowerShell
   作用域问题；测试 fixture 同步 Git 隔离环境。
6. **路径验证缺口**：Windows 分量校验拒绝 ADS 冒号、嵌入分隔符、原始 `.`/`..`
   段、保留设备名（含 `COM¹`/`LPT²` 等上标）、尾点/尾空格、控制字符和超长分量；
   `read_file_at_path` 经完整受检根链打开；Runtime 入口改用 `open_file_path`。
7. **授权路径分类**：包含判断改用 `path_within`（保留盘符/大小写不敏感），
   大小写不敏感文件系统上 `REVOKED.TOML` 等变体记录集失败关闭；dangling
   XDG reparse 走平台检测。
8. **taskkill 清理边界**：字面 `C:\Windows\System32\taskkill.exe` + 固定参数、
   清空环境、System32 工作目录、辅助进程与子进程均有界等待；失败回退直接杀子
   进程；清理不确定返回 `None` 并失败关闭；doctor 输出改临时文件捕获消除残余读线程。
9. **可执行信任边界**：Git/Python/explicit doctor 程序经 `resolve_program`
   要求绝对非重解析路径、canonical 等值、原生 `.exe`（Windows 拒绝 `.bat` 包装），
   返回并 spawn 已验证 canonical 路径；项目内解析拒绝；Git `project.rs` 与
   probe 内的 Git 调用均改为受控 5s/4s 有界捕获。

**复审性质**：这是对 `e2ecbaf` 的独立 Codex CLI 复审；修复后按用户指示未开启第二轮
设计复审。此前第十二轮 Qwen4 Max 对话内自查不是独立审查，不得混淆。独立复审
本身的最终重审（若未来要求）与原生验收仍为领取项。

## 3. W7.2 OMA Runtime 源码恢复

- 在持久化 `06_agyflow/target/oma-trackb-abc0c1f` 找到完整候选克隆，HEAD 精确为
  `abc0c1f14bd59030ad6515ed5afbb642e2ec64e1`，工作树干净，分支
  `feature/v4.2-readonly-contract`，证据文件 `int-evidence-3559390.json`
  SHA-256 `f4d25d78466e4ed562549d112907fe29e4342cf2a5cf0e1a9288f27446151ea1`。
- 已克隆到独立持久化仓库 `08_oma-runtime-windows` 新分支
  `feature/windows-portability`；未重建/伪造历史 revision；未修改活动 Runtime。
- 状态：`OMA_RUNTIME_SOURCE_RECOVERY_STATUS=RECOVERED_ABC0C1F`。

## 4. W7.3 OMA Runtime Windows portability（最小只读切片）

在 `08_oma-runtime-windows` 的隔离分支提交 `d83f634`：

- 新增 `src/oma/readonly_platform.py`（仅标准库）：Windows 盘符路径/raw 分量校验、
  Win32 `ctypes` 安全打开（`FILE_FLAG_OPEN_REPARSE_POINT|BACKUP_SEMANTICS`、
  reparse 拒绝、只读共享模式、canonical 复核）、策略/数据库快照有界只读、
  Windows Git 固定候选与 `NUL` 隔离、线程有界 stdout + `taskkill /T /F` 清理；
  Linux 分支保持原 fd/dirfd/select/O_NOFOLLOW 语义。
- `readonly_contract.py` 委托平台层；保留 `project_status` / `conformance_report`
  两个只读能力与封闭词表；NTFS 无可执行位，`100755` 有效输入按 dirty 失败关闭。
- 冻结范围：未修改 OMA 状态机、lease、dispatch、任务/预算/配额执行语义；未创建
  第二套 Runtime/Controller；未激活生产；OMA 源码不发布到 GitHub。
- 验证：Linux Slurm `3565181` 152 passed / 6 skipped（6 项 Windows-only 原生测试
  标记 `NATIVE_TEST_PENDING`）；`py_compile` 通过；Windows 原生执行待用户验收。
- 状态：`OMA_WINDOWS_PORTABILITY_STATUS=READONLY_CANDIDATE_LINUX_VALIDATED_NATIVE_TEST_PENDING`。
  可写执行层 Windows 化需独立授权与最小实现计划（见 §6）。

## 5. 最终状态与验证证据（§W7.4）

| 状态 | 结果 |
|---|---|
| `WINDOWS_PORTABILITY_IMPLEMENTATION_COMPLETE` | 是（AgyFlow 侧；含 W7.1 复审最小修复） |
| `WINDOWS_TARGET_CHECK_VALIDATED` | 是（Slurm `3565180`：MSVC+GNU check + clippy） |
| `WINDOWS_CROSS_BUILD_VALIDATED` | 可选非必要项（用户确认 MSVC 原生构建由 Windows 完成）；历史真实阻塞记录保留：Slurm `3565025` 主机缺 MinGW-w64 与 MSVC linker/Windows SDK，未安装系统工具链 |
| `LINUX_REGRESSION_VALIDATED` | 是（Slurm `3565168`：`3e656e7`；124/60/3/50；binary `0b91e3507ead93c91cac956bc61b109027b0e1abfe7b4e88364d2fb00155bcf0`；manifest `b6184f6c3c1bacf70a413e584577e63e21158b617a8dbe8c0a2b6b8f2ec7288f`） |
| `WINDOWS_NATIVE_ACCEPTANCE_PENDING` | 是（尚未在真实 Windows 原生运行；交叉编译不等于原生测试） |
| `OMA_RUNTIME_SOURCE_RECOVERY_STATUS` | `RECOVERED_ABC0C1F` |
| `OMA_WINDOWS_PORTABILITY_STATUS` | `READONLY_CANDIDATE_LINUX_VALIDATED_NATIVE_TEST_PENDING` |
| `RUNTIME_V2_STATUS` | `RUNTIME_V2_IMPLEMENTATION_READY_FOR_APPROVAL` / 未授权实施；生产激活禁止 |
| `QUOTAFLOW_PILOT_PENDING` | 是（未启动 QuotaFlow 开发） |
| `PRODUCTION_ACTIVATION_BLOCKED` | 保持 |

最终节点：AgyFlow 侧停在 **`READY_FOR_WINDOWS_NATIVE_ACCEPTANCE`**。这不等于整个
多模型开发系统可在 Windows 使用；OMA 可写执行层与 Runtime v2 仍未实现/未激活。

## 6. 需要新授权的后续范围（不阻塞 AgyFlow Windows 原生验收）

1. OMA 可写 Runtime Windows 化（进程组/信号、Job Object、文件锁、SQLite 写/
   WAL、lease、dispatch、worker/Slurm、预算配额执行）——需逐项授权设计与实现。
2. Runtime v2 消费、dispatch 正向放行、任务状态机等生产执行能力——保持禁止，
   依 `AGYFLOW_RUNTIME_AUTHORIZATION_REQUEST.md` 审批。
3. OMA 源码的 Windows 原生验收与后续发布需单独授权；本批次仅本地隔离候选。
4. QuotaFlow 试点在 Windows 原生验收通过后另行启动。

## 7. 文档与交接

四份交付物：`AGYFLOW_WINDOWS_PORTABILITY_AUDIT.md`、
`AGYFLOW_WINDOWS_IMPLEMENTATION_REPORT.md`（本文件）、
`AGYFLOW_CROSS_PLATFORM_VALIDATION_REPORT.md`、
`AGYFLOW_WINDOWS_ACCEPTANCE_GUIDE.md`；同步更新 README、AGENTS、
DEVELOPMENT_STATE、VALIDATION_EVIDENCE、ROADMAP 与 DECISION_LOG。
GitHub 分支发布与隐私扫描结果见 `AGYFLOW_CROSS_PLATFORM_VALIDATION_REPORT.md`。
