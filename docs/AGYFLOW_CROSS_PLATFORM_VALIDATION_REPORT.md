# AgyFlow Cross-Platform Validation Report (Batch W final)

## 1. 最终证据（AgyFlow）

- 代码 revision：`3e656e78185c8d8d6f8f7fe431406c73b9115014`（分支 `feature/windows-portability`）
- **Linux 完整回归**：Slurm `3565168`（`scripts/submit_slurm_verify.sh`，从提交归档构建）
  - `cargo fmt --all -- --check`、`cargo clippy --all-targets --locked -- -D warnings`：PASS
  - Rust 单元：**124 passed**；CLI 集成：**60 passed**；exit-code：**3 passed**；
    `windows_smoke` 在 Linux 为 `#![cfg(windows)]`，**0 tests**；Python 黄金向量：**50 passed**
  - 总计 **237 passed**，与基线 `3563355` 计数一致，Linux 零回归
  - release build、隔离 policy/Runtime/Git smoke、blocked-launch、artifact manifest：PASS
  - 二进制 SHA-256：`0b91e3507ead93c91cac956bc61b109027b0e1abfe7b4e88364d2fb00155bcf0`
  - manifest SHA-256：`b6184f6c3c1bacf70a413e584577e63e21158b617a8dbe8c0a2b6b8f2ec7288f`
  - 日志：`target/slurm-3565168.log`
- **Windows 目标交叉检查**：Slurm `3565180`（同一 `3e656e7`）
  - `x86_64-pc-windows-msvc`：`cargo check --locked --all-targets` PASS；
    `cargo clippy --locked --all-targets -- -D warnings` PASS
  - `x86_64-pc-windows-gnu`：同上 PASS
  - 包含 `tests/windows_smoke.rs` 与 `platform_windows` Windows 单测的编译/CLI lint 检查
  - 日志：`target/windows-cross-3565180.log`
- **交叉 release 链接**：按用户最终指示为可选非必要项（Windows 原生 MSVC 构建由用户在
  Windows 上完成）；历史真实阻塞记录保留：Slurm `3565025` 因主机缺
  `x86_64-w64-mingw32-gcc` 与 `link.exe`/Windows SDK 而 `GNU_BUILD_BLOCKED_NO_MINGW` /
  `MSVC_BUILD_BLOCKED_NO_LINKER`，未安装 MinGW/MSVC 工具链。
- **独立聚焦复审**：Codex CLI `gpt-6.2-sol` HIGH（只读沙箱，对 `e2ecbaf`）判
  `AMEND_REQUIRED`（9 项确认发现 + 原生覆盖缺口）；全部确认发现已在 `3e656e7` 最小修复。
  按用户指示未再开启多轮设计复审；修复后独立二次复审未执行，Windows 原生执行未执行。

## 2. OMA Runtime 只读候选证据（W7.2/W7.3）

- 源码恢复：从持久化副本 `06_agyflow/target/oma-trackb-abc0c1f` 恢复精确 revision
  `abc0c1f14bd59030ad6515ed5afbb642e2ec64e1`（工作树干净；历史集成证据
  `int-evidence-3559390.json` SHA-256
  `f4d25d78466e4ed562549d112907fe29e4342cf2a5cf0e1a9288f27446151ea1`）。
- 隔离候选仓库 `08_oma-runtime-windows`，分支 `feature/windows-portability`，
  commit `d83f634a4845924d6ddb2cbee43c4a326e35ab16`。
- Linux 验证：Slurm `3565181`
  - `pytest tests/test_v42_readonly_contract.py tests/test_v42_readonly_windows.py`：
    **152 passed, 6 skipped**；跳过项为 Windows-only 原生安全测试，reason
    `NATIVE_TEST_PENDING`
  - `py_compile` 通过；活动 Runtime 未触碰；源码未发布到 GitHub
- 状态：`OMA_RUNTIME_SOURCE_RECOVERY_STATUS=RECOVERED_ABC0C1F`；
  `OMA_WINDOWS_PORTABILITY_STATUS=READONLY_CANDIDATE_LINUX_VALIDATED_NATIVE_TEST_PENDING`。

## 3. 测试追溯与兼容性

- 原有 Linux 断言与 expected 输出未修改；测试计数与已发布基线 `3563355` 一致。
- 重新分类/门控的单元测试模块仅因 fixture 使用 Unix symlink/权限位/FIFO/setsid：
  `authorization.rs`/`config.rs`/`profile.rs`/`project.rs` 单测模块保持
  `#[cfg(all(test, unix))]`；Linux 上仍全部运行；Windows 目标通过
  `tests/windows_smoke.rs` 与 `platform_windows` 内 Windows 单测补充负例/正常例。
- `tests/cli.rs`/`tests/cli_exit_codes.rs` 保留 Unix 套件；Linux 原有 CLI 输出/退出码
  与安全边界未变。
- Rust/Python 黄金向量保持相同期望值；Python 判据跨平台并由 `verify.ps1` 调用。
- `unsafe_code = "forbid"`、零新增依赖、`Cargo.lock` 未变；M1–M10、授权记录、
  指纹、Runtime contract v1 封闭词表、legacy fail-closed 行为保持。

## 4. 公开发布前隐私扫描与分支推送

- 扫描范围：`4d944c6..feature/windows-portability` 新增/修改内容、提交元数据、
  密钥/令牌/凭据模式、内部 HPC 路径与真实部署配置。
- 处理结果：
  - 新增代码/测试/脚本/文档不包含内部 HPC 绝对路径、用户名、真实部署配置、
    凭证或会话信息；测试中仅使用已存在的合成负例标记（非真实密钥）。
  - 新提交使用中性作者 `AgyFlow Developer <agyflow-dev@users.noreply.github.com>`；
    未改写已发布基线 `4d944c6` 及其历史。
  - 基线 `4d944c6` 已有旧文档/候选策略文件包含历史内部路径或部署路径；它们不属于
    本分支新增改动。参与指纹验证的策略文件未脱敏修改，避免破坏既有证据绑定。
    结论：新增 diff 无未解决泄漏；按授权仅推送 `feature/windows-portability`。
- 推送：`git push github feature/windows-portability:feature/windows-portability`
  （无 force、无 main merge、未改远端 main）；`main`/其他分支未更新。
- `WINDOWS_CANDIDATE_PUBLISHED` 状态：以实际推送结果见本节与最终交付报告（分支
  `feature/windows-portability` 已发布到 `https://github.com/Caizhaohui/AgyFlow`）。

## 5. 最终状态标记

| 状态 | 值 |
|---|---|
| `WINDOWS_PORTABILITY_IMPLEMENTATION_COMPLETE` | 是（AgyFlow 侧） |
| `WINDOWS_TARGET_CHECK_VALIDATED` | 是（Slurm `3565180`） |
| `WINDOWS_CROSS_BUILD_VALIDATED` | 可选非必要项（历史阻塞记录保留；未在 HPC 生成 EXE） |
| `LINUX_REGRESSION_VALIDATED` | 是（Slurm `3565168`，124/60/3/50 = 237） |
| `WINDOWS_CANDIDATE_PUBLISHED` | 是 — 仅推送 `feature/windows-portability` 至现有 GitHub 仓库；无 main merge/force push/release |
| `WINDOWS_NATIVE_ACCEPTANCE_PENDING` | 是（真实 Windows 原生构建/测试/安全验收待用户执行） |
| `OMA_RUNTIME_SOURCE_RECOVERY_STATUS` | `RECOVERED_ABC0C1F` |
| `OMA_WINDOWS_PORTABILITY_STATUS` | `READONLY_CANDIDATE_LINUX_VALIDATED_NATIVE_TEST_PENDING` |
| `RUNTIME_V2_STATUS` | `RUNTIME_V2_IMPLEMENTATION_READY_FOR_APPROVAL`（未授权实施） |
| `QUOTAFLOW_PILOT_PENDING` | 是（未启动 QuotaFlow 开发） |
| `PRODUCTION_ACTIVATION_BLOCKED` | 保持 |

AgyFlow 侧停在 **`READY_FOR_WINDOWS_NATIVE_ACCEPTANCE`**。
