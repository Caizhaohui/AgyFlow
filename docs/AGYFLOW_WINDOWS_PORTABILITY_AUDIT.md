# AgyFlow Windows Portability Audit (Batch W / W0 + W7.1 review)

代码基线：`4d944c6`（继承自 Batch 4 收口）；最终验证代码：`3e656e78185c8d8d6f8f7fe431406c73b9115014`（分支 `feature/windows-portability`）。

## 1. 审计范围与结论

平台相关逻辑集中在 AgyFlow 的以下模块，均已收纳到最小平台抽象层（PAL）：
`src/platform.rs`（公共接口）、`src/platform_unix.rs`（Unix 既有 rustix
`openat`/`O_NOFOLLOW` 语义零行为变化）、`src/platform_windows.rs`（仅 std
安全 API，`unsafe_code = "forbid"` 保持）。平台无关逻辑（Profile Schema、
Effective Configuration、Registry、Authorization、M1–M10、指纹、Golden
Vectors、CLI Override、Gate 语义、Runtime contract v1 只读适配）语义不变。

W7.1 聚焦式独立复审由 Codex CLI `gpt-6.2-sol` HIGH 在只读沙箱中对 `e2ecbaf`
完成：结论 **`AMEND_REQUIRED`**（9 项确认发现 + 缺失原生覆盖清单）。所有确认
发现已在最终代码 `3e656e7` 中最小修复，未扩大设计范围；按工作单未开启多轮设计
复审。Windows 原生执行验收仍为 `WINDOWS_NATIVE_ACCEPTANCE_PENDING`。

## 2. 平台依赖矩阵

| # | 源码位置 | 平台依赖 | 安全不变量 | Windows 等效实现 | 测试/状态 |
|---|---|---|---|---|---|
| 1 | `authorization.rs` `RecordSnapshot::load`/`enumerate_directory` | `openat`+`O_DIRECTORY|O_NOFOLLOW` 逐分量 | 信任根确定性、拒绝符号链接/项目内路径、只处理 `.toml`、16KiB/UTF-8/BOM/普通文件 | PAL 逐分量从盘符根打开、句柄级 reparse 拒绝、拒绝 UNC/外部 `\\?\`、大小写不敏感文件名下 `REVOKED.TOML` 等大小写变体失败关闭 | Linux 124 单测 + 60 CLI；Windows 交叉 check/clippy + 原生 `windows_smoke`（待验收） |
| 2 | `authorization.rs` 路径分量与包含判断 | `OsStrExt` 原始字节 `/` | 原始 `.`/`..`/NUL 先于 I/O 拒绝；项目包含 | PAL 盘符绝对、原始段校验、ADS 冒号/保留设备名（含上标）/尾点尾空格/分隔符拒绝；`path_within` 保留盘符且大小写不敏感 | 同上 + Windows 单测（待原生运行） |
| 3 | `authorization.rs`/`profile.rs`/`selection.rs` 文件读取 | `O_NOFOLLOW|O_NONBLOCK`、大小上限 | 非常规文件/符号链接/FIFO 失败关闭 | `OpenOptions` reparse flags + 句柄元数据检查 + canonical 复核 + 读前后长度校验；Windows 文件共享只读，拒绝并发写/删 | 单测覆盖 FIFO/超限/BOM/非 UTF-8（Linux）；Windows 待原生 |
| 4 | `profile.rs` `open_profiles`/`list_in` | `openat`/`Dir` | 缺失 vs 路径缺陷区分、受信根固定 | PAL `open_absolute_dir` 逐分量从盘符根；pinned XDG/custom dir 均可用 | 60 CLI + 单测；Windows 待原生 |
| 5 | `selection.rs` `.agyflow/profile.toml` | `openat`+`O_NOFOLLOW` | 不逃逸工作树 | PAL 同上 | 单测 + CLI；Windows 待原生 |
| 6 | `project_metadata.rs` configured/init/publish | `openat`/`mkdirat`/`linkat`/`fsync` 无覆盖发布 | 元数据身份绑定、幂等、并发不覆盖、清理临时文件 | PAL 全祖先句柄链 + temp `create_new`+`sync_all`+**`hard_link` 无覆盖发布**+清理 temp；目录 sync 为 advisory 偏差 | 单测 + CLI；Windows 并发 init 原生测试待验收 |
| 7 | `config.rs` HOME/XDG/配置读取 | `env`、`openat` | 受信 XDG 根固定、配置根内 NOFOLLOW、遗留 `agy-collab/` 仅 Unix | `HOME`→`USERPROFILE`；`XDG_CONFIG_HOME`→`APPDATA`→`%USERPROFILE%\AppData\Roaming`；legacy 禁用；dangling reparse 检测跨平台 | 单测 + CLI；Windows 待原生 |
| 8 | `project.rs` Git 发现/捕获 | 固定 `/usr/bin/git`、`PATH=/usr/bin:/bin`、`GIT_CONFIG_GLOBAL=/dev/null`、`.output()` | 不从项目目录执行同名程序、环境清空、有限输出/时间 | 固定 Git for Windows 候选 + PATH 扫描（拒绝相对/重解析/项目内解析，返回已验证绝对 `.exe`）；`GIT_CONFIG_GLOBAL=NUL`；受控 5s/2MiB 临时文件捕获 | 单测 + CLI linked worktree/身份（Linux）；Windows 原生待验收 |
| 9 | `probe.rs` Agent 发现/doctor | 硬编码路径、`geteuid`/mode、进程组、`waitid`、pipe 读取 | 可信可执行、拒绝项目内、4s 超时、2MiB 上限、树清理、隔离 scratch | `resolve_program` 拒绝 `.bat`/重解析别名/相对/扩展/UNC；候选目录+`.exe`；输出写 unlinked 临时文件避免 pipe 阻塞；有界等待+`taskkill /T /F` 清理 | Linux 单测 + CLI doctor；Windows 原生待验收 |
| 10 | `runtime_adapter.rs` Python 发现/只读契约 | 固定 Python 候选/PATH、pipe 读取 | 拒绝项目内解释器、5s 超时、≤1MiB、树清理、`-I` 隔离、失败逐字节回退 legacy | Windows Python 候选 `Program Files`/`%LOCALAPPDATA%\Programs`；拒绝项目/运行时内解析；临时文件有界捕获；`-I`；tree kill | Linux 适配器/CLI 6 用例；Windows 待原生 |
| 11 | `platform.rs`/`platform_windows.rs` 安全文件系统 | 新增 | 无公开新增 API 泄漏；外部 UNC/`\\?\`/设备/ADS/原始 dot 拒绝；内部 canonicalize 仅剥离盘符 `\\?\` | 逐分量打开并保留全祖先句柄链；目录 `FILE_SHARE_READ|WRITE`（不含 DELETE），文件 `FILE_SHARE_READ`；句柄 reparse/type 检查；canonical 等式；raw 段校验；hard_link no-clobber | MSVC/GNU `cargo check/clippy` PASS；Windows 单测待原生 |
| 12 | `scripts/verify.ps1` | Linux/Slurm-only 原脚本 | 验证只做只读/隔离检查、不触碰生产授权状态 | 新增 Windows 原生脚本：fmt/clippy/test/release/Python 黄金向量/**隔离发布 CLI smoke**/revision+Cargo.lock+binary SHA-256+manifest；失败非零退出 | 静态审阅；原生待执行 |
| 13 | `tests/windows_smoke.rs`、`tests/windows_smoke` 路径 | `tests/cli.rs` 原 `#![cfg(unix)]` | 安全负例与正常路径并重 | 新增 `#![cfg(windows)]` 套件：Unicode/空格路径、Git 项目、junction/reparse、危险路径形式、并发 init、已有字节存活、临时文件清理、gate/start/退出码 | Linux 交叉编译 0 测试；Windows 原生待验收 |

## 3. 记录的 Windows 语义偏差（全部保持失败关闭）

1. **无 dirfd 链式 `openat`**：改用盘符根逐分量持句柄（保留全部祖先句柄）+
   reparse 句柄检查 + 共享模式拒绝删改 + canonical 复核；残余竞态窗口失败关闭，
   验收指南 §6 要求 NTFS 原生复测父目录替换/并发操作。
2. **目录 fsync**：Windows 只读目录句柄无等价 flush；`dir_sync` 为 advisory
   no-op，发布依赖 `File::sync_all` + `hard_link`；仅记录偏差，不宣称持久化等价。
3. **可执行位**：NTFS 不携带 POSIX exec bit；`resolve_program` 要求原生 `.exe`，
   拒绝 `.bat`/`.cmd` 隐式 `cmd.exe` 调用；Linux 仍按 x 位检查。
4. **扩展路径/UNC**：外部输入拒绝 UNC 与 `\\?\` 扩展路径；内部
   `std::fs::canonicalize` 返回的盘符 `\\?\C:\...` 只剥离前缀后参与校验，避免
   普通路径被自身规则误拒；>260 字符路径失败关闭。
5. **共享模式**：Windows 文件只读打开拒绝并发写/删；目录句柄不含 DELETE 共享
   以阻止已打开目录被重命名/替换；若第三方以不兼容共享模式持有句柄则安全失败关闭。

## 4. W7.2 OMA Runtime 源码恢复审计

此前记录称 Track B 隔离工作区丢失；本次只读搜索在持久化目录
`06_agyflow/target/oma-trackb-abc0c1f` 找到完整克隆：
revision `abc0c1f14bd59030ad6515ed5afbb642e2ec64e1`、分支
`feature/v4.2-readonly-contract`、工作树干净、refs/objects 完整；历史
`int-evidence-3559390.json` SHA-256 `f4d25d78466e4ed562549d112907fe29e4342cf2a5cf0e1a9288f27446151ea1`
与台账一致。已克隆到独立持久化仓库 `08_oma-runtime-windows` 的隔离分支
`feature/windows-portability`，未重建或伪造任何历史 revision，未修改活动 Runtime。
状态：**`OMA_RUNTIME_SOURCE_RECOVERY_STATUS=RECOVERED_ABC0C1F`**。

W7.3 最小只读接口 Windows 适配见
`docs/AGYFLOW_WINDOWS_IMPLEMENTATION_REPORT.md` 与 OMA
`docs/v4/OMA_RUNTIME_READONLY_CONTRACT.md` §6；Linux 验证 152 passed / 6 skipped
（跳过项全部为 `NATIVE_TEST_PENDING`），Windows 原生测试未执行。
