# 验证记录

| 环境 | 作业 | 证据 |
|---|---|---|
| qfree / vnode1 | 3503643 | 首轮提交通过 Rust 1.89、格式、Clippy、4 个单元与 10 个集成测试、release 构建 |
| qfree / vnode1 | 3503652 | Antigravity stderr 帮助的新回归在修复前按预期失败 |
| qfree / vnode1 | 3503682 | 修改版完成完整格式、Clippy、17 项测试和 release 构建 |
| qfree / vnode1 | 3503701 | R1 精确源码 revision `63335c121822d5e0df423358cd57498487a26250`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3503842 | V4.2 候选包与只读 `--policy-dir`，revision `40b4cc2a9008a51feedb888dd88ee826c87d900b`，Slurm COMPLETED / 0:0 |
| qfree / vnode1 | 3503931 | R2 门禁与契约（初版候选），revision `01445a0c62163b5bcbcdbbfb525c206234fe5f5f`，Slurm COMPLETED / 0:0 |
| qfree / vnode1 | 3504113 | 最终候选绑定修正与 R2 回归，revision `a173be08eea54cb7f4814756a432d9b4cacda6e5`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504188 | 第二轮独立审查修正，revision `211bda6e2f8922bb612d6ff62e0905e3fddc995e`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504211 | 第三轮独立审查修正，revision `acafa4b49ce53f0ed275080c1b63989defa078c9`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504232 | 第四轮独立审查修正，revision `0f5707ea874be75d7ca4e344343c20d7ef56a08b`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504268 | 第五轮独立审查修正，revision `93634a1107ff7dc3b34986351cd8b10df7cd25c3`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504276 | 第六轮独立审查修正，revision `371f1b294ce4e7c476b485b47a0cf17b9ccf3a82`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504296 | 第七轮独立审查修正，revision `43528d621e40fee1a260e80aee3d406a39490aa1`，Slurm COMPLETED / 0:0 |
| qfree / vnode1 | 3504309 | 第八轮独立审查修正，revision `7f6cebd5d5c968af22a2a1196e0ec32d5da3732c`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504329 | 第九轮独立审查修正，精确源码 revision `e28733a128385e4b453a122de8af45baf6a70225`，Slurm COMPLETED / 0:0 |
| qfree / vnode2 | 3504609 | AgyFlow rename 初验，HEAD `2d3adc4` 且工作树 dirty；10 单元 + 18 CLI 测试、release 和只读状态检查通过。作为 provisional evidence，不能证明某个干净提交 |
| qfree / vnode1 | 3505378 | 首次修正复验在 `cargo fmt --all --check` 发现新测试排版差异后退出 `1:0`；测试和构建未运行，随后由 commit `b83fd6f` 修复 |
| qfree / vnode2 | 3505384 | 干净 revision `b83fd6f5b07b4974cedeaff98f479d132299ee22`，Slurm COMPLETED / 0:0；格式、Clippy、10 单元 + 19 CLI、release 和隔离 CLI smoke 全部 PASS |
| qfree / vnode1 | 3505395 | 干净 revision `173ee0d081dab5bf4680d8db967e8fea1a8dc0ad`，Slurm COMPLETED / 0:0；最终隔离 fixture 修正后格式、Clippy、10 单元 + 19 CLI、release 与 launch-block smoke 全部 PASS |
| qfree / vnode2 | 3507629 | 干净 revision `ea2b1ab97b9e1365a4fc966a114d8b489474390a`，Slurm COMPLETED / 0:0；格式、Clippy、11 单元 + 18 CLI + 2 exit-code 测试、release 与隔离 smoke 全部 PASS |
| qfree / vnode1 | 3518435 | 干净 revision `81b7d9731b7926604160500b58e7713d0f5ddd5b`，Slurm COMPLETED / 0:0；格式、Clippy、11 单元 + 18 CLI + 2 exit-code、release、exact pinned source snapshot 与隔离 smoke 全部 PASS；Python 测试 30 项同样通过 |
| qfree / vnode1 | 3518581 | 干净 revision `1de17b26377b0baed2f40d39a78b7e54031395c4`；本地日志记录 pinned source integrity、31 项 Rust 与 30 项 Python 测试、release 与隔离 smoke PASS；binary SHA-256 `212531bf44cb4af052b2851e08a03eea7b674321a24fb2fcc766b42385584301`。该证据不代表独立审查或生产授权 |
| qfree / vnode1 | 3520271 | 干净 revision `13cb5db1a8293ffca02c32af66d91f53ef86bfaf`，Slurm COMPLETED / 0:0；格式、Clippy、11 单元 + 18 CLI + 3 exit-code、34 项 Python、release、authoritative gate smoke、artifact manifest 与隔离 smoke 全部 PASS |
| qfree / vnode1 | 3520333 | 干净 revision `e799419488f67a3c31714e6b68ab7383cb874f59`，Slurm COMPLETED / 0:0；格式、Clippy、11 单元 + 18 CLI + 3 exit-code、34 项 Python、release、authoritative gate smoke、artifact manifest 与隔离 smoke 全部 PASS |
| qfree / vnode1 | 3550483 | `f4189a696a54c2123dfb2d41f05b1f86acb5ad94`，Slurm COMPLETED / 0:0；格式、Clippy、13 单元 + 18 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `fd2281f8…ecf5d`，manifest `4ff91cb9…9d4d` |
| qfree / vnode1 | 3551031 | `9ee2655b16085ba328772ef440e73164716b1891`，Slurm COMPLETED / 0:0；格式、Clippy、21 单元 + 18 CLI + 3 exit-code、34 项 Python、release、隔离 smoke、artifact manifest 全部 PASS；binary `30d32e06…c8bc`，manifest `7278943e…c9ea` |

表中 `COMPLETED / 0:0` 来自本地 `sacct`；独立 scheduler accounting 仍为 `UNVERIFIED`。

验证命令为 `cargo fmt --all --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked` 和 `cargo build --release --locked`。Rust 为 1.89.0。作业 `3503701` 通过 4 个单元与 13 个 CLI 集成测试；作业 `3503842` 通过 4 个单元与 14 个 CLI 集成测试；作业 `3503931` 通过 8 个单元与 16 个 CLI 集成测试；作业 `3504113`、`3504188`、`3504211`、`3504232`、`3504268`、`3504276`、`3504296`、`3504309` 与 `3504329` 通过 10 个单元与 16 个 CLI 集成测试，覆盖门禁、契约、Mock 正向路径、未知角色与 Runtime 阻断。AgyFlow 修正作业 `3505384` 在 revision `b83fd6f5b07b4974cedeaff98f479d132299ee22` 通过 10 个单元、18 个 `cli.rs` 测试和 1 个 exit-code 测试；最终作业 `3505395` 在 revision `173ee0d081dab5bf4680d8db967e8fea1a8dc0ad` 同样通过 10 个单元、18 个 `cli.rs` 测试和 1 个 exit-code 测试。作业 `3505378` 仅因 fmt 检查失败而未运行后续命令。日志分别位于 `target/slurm-3503701.log`、`target/slurm-3503842.log`、`target/slurm-3503931.log`、`target/slurm-3504113.log`、`target/slurm-3504188.log`、`target/slurm-3504211.log`、`target/slurm-3504232.log`、`target/slurm-3504268.log`、`target/slurm-3504276.log`、`target/slurm-3504296.log`、`target/slurm-3504309.log`、`target/slurm-3504329.log`、`target/slurm-3505378.log`、`target/slurm-3505384.log` 与 `target/slurm-3505395.log`。

作业 `3505384` 的 release binary SHA-256 为 `297cc1bb90217a47db20bbc59c189e99b61db7d52a678500a54a1d6e4613f9e8`。其 smoke 测试只使用临时 HOME、XDG、项目目录、候选 policy 副本和 mock Runtime。policy validation 与 binding 为 PASS，gate 为 DENY，`start` / `resume` 均为 BLOCKED 且 verified argv 为空。

较早的作业 `3505395` 的 release binary SHA-256 为 `6530bcb769682e70b72edc7457b6190a0b7f21dd5fc730a5318a84027618f006`。临时项目位于独立 Git repository，policy binding 指向仅含三个占位入口文件的 mock Runtime。策略校验与 binding PASS；项目 revision、Runtime 项目/所有权/session/conformance 均保持未验证；gate DENY，两个 launch dry-run 均 BLOCKED，verified argv 为空。

作业 `3507629` 验证干净 revision `ea2b1ab97b9e1365a4fc966a114d8b489474390a`。测试为 11 个 unit、18 个 `cli.rs` 和 2 个 exit-code 测试；格式、Clippy、release build、隔离 policy/Runtime/Git smoke 与 blocked-launch 检查均通过。Rust 1.89.0。Cargo 有效 target root 为 `/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/06_agyflow/target`。经过 smoke 的 release binary 保存在 `/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/06_agyflow/target/agyflow-verified-8965106479a44d7cadd924e3edf52f55/release/agyflow`，SHA-256 为 `cd7f51e74545cd42c45df4a75f069549f02864ad131050bcceb021d7967c7555`；job-private Cargo build tree 已由 EXIT cleanup 删除。Slurm 日志打印同一路径作为 `verified_binary_for_AGYFLOW_BIN`。后续 policy-migration 命令须显式设置该环境变量，不能依赖共享 Cargo `release/agyflow` 路径。

作业 `3518435` 验证干净 revision `81b7d9731b7926604160500b58e7713d0f5ddd5b`，覆盖多轮只读复审修正后的验证器与迁移脚本。Rust 侧仍为 11 个 unit、18 个 `cli.rs` 与 2 个 exit-code 测试；Python 侧 30 项测试通过。日志记录 `source_snapshot_materialized=exact pinned Git tree blobs` 与 `source_snapshot_integrity=exact pinned Git tree`，即工作树只从 pinned commit 的 blob 与 mode 物化，并逐文件比对。验证产物保存在 `.agyflow-verified-artifacts/` 下的 job-specific 目录，SHA-256 为 `50c90865c34039e636d36c2bfafcf0ebfa509a09e64b7e43ec808c7c7b5e3f6e`。日志位于 `target/slurm-3518435.log`。

`e28733a` 的发布二进制为 `target/release/agy-collab`，版本 0.1.0，大小 2,856,392 字节，SHA-256 为 `e26505188f4da506a98380a91f246d619263e3697f73a3f2c8840d31ab753d26`。该二进制与 `acafa4b`/`0f5707e`/`93634a1`/`371f1b2`/`43528d6`/`7f6cebd` 的构建产物相同，为第九轮审查修正后的构建产物。

作业 `3518581` 验证精确 revision `1de17b26377b0baed2f40d39a78b7e54031395c4`。日志为 `target/slurm-3518581.log`，Rust 测试为 11 unit、18 `cli.rs` 与 2 exit-code，Python 为 30 项。发布二进制位于 `.agyflow-verified-artifacts/agyflow-verified-33e94715d7394a4cbf473a8e7b39ba09/release/agyflow`，SHA-256 为 `212531bf44cb4af052b2851e08a03eea7b674321a24fb2fcc766b42385584301`。该修订只有文档变化且未独立复审。

作业 `3520271` 验证硬化学法 revision `13cb5db1a8293ffca02c32af66d91f53ef86bfaf`。Rust 测试为 11 unit、18 `cli.rs` 与 3 exit-code；Python 为 34 项。隔离 smoke 先确认授权命令拒绝 `--policy-dir`，再用 fixture 权威目录确认 gate 因六类 Runtime/契约阻断保持 `DENY`。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-12e0c173525e4ed897ca3453eef68c64/release/agyflow`，SHA-256 为 `fa13402fe450bc73e8ad2aa158351745533e6ea2fdba87c965faa4f00e311cb0`。同目录 `MANIFEST.json` 的 SHA-256 为 `c0d6c60ec8d904de8fbaa98055fe7a196c610e551cb6ac7f60ec5ae17ad2449e`，绑定 source revision、verifier hash、job ID、host triple、Python interpreter、Cargo.lock hash 和全部完成阶段。日志位于 `target/slurm-3520271.log`。

作业 `3520333` 验证独立复审修复 revision `e799419488f67a3c31714e6b68ab7383cb874f59`。测试规模与作业 `3520271` 相同；本轮增量只新增对 conformance `issues` 与 `audited_code_revision` 的阻断，root 与 release revision 一致性沿用 `13cb5db` 已有检查。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-a2256c8f5a9f4dd3a171d39519cb7216/release/agyflow`，SHA-256 为 `df7533b6cb451d3a64c2d6e51602a2ad8258184e0de1122a0dd55094c7b78b8f`；`MANIFEST.json` SHA-256 为 `564164a0ef0af9c3c931aa07aa78f72a62fcbe82e6922346bd79dc6dfbbdb9ce`。日志位于 `target/slurm-3520333.log`。

作业 `3550483` 验证第二轮复审遗留项的修复 revision `f4189a696a54c2123dfb2d41f05b1f86acb5ad94`：manifest 守卫前移到产物发布之前、binding root 失败原因可区分、conformance `issues` 条数与长度受限、audited revision 先做格式校验再交叉比对、机器可读契约新增 `CONFORMANT ⇒ issues 为空`。Rust 测试为 13 unit、18 `cli.rs` 与 3 exit-code；Python 为 34 项。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-2db91c3163d74d519c26998d25198d36/release/agyflow`，SHA-256 为 `fd2281f80486958eff635a55a11268f509119a1a4263e0baba776646e88ecf5d`；`MANIFEST.json` SHA-256 为 `4ff91cb9bb263cd07eb213a2cc68ea622c3ebcf2102faaf8a404479126bd9d4d`。日志位于 `target/slurm-3550483.log`。该作业不覆盖真实 Runtime、lease/session 或 conformance 实现。

作业 `3551031` 验证 4A-2 首个增量 revision `9ee2655b16085ba328772ef440e73164716b1891`：嵌入式约束集 `constraints/v4.2-constraints.toml`、严格解析器与冻结摘要。Rust 单元测试由 13 增至 21（新增 8 项约束集测试），CLI 18 项与 exit-code 3 项不变，Python 34 项；CLI JSON 输出经既有集成测试确认未变。发布二进制为 `.agyflow-verified-artifacts/agyflow-verified-f31b046fd1924d9a907126c4f657717a/release/agyflow`，SHA-256 为 `30d32e065ff93630617377abfff168667e4b0151b2b512826ba40bf25bf5c8bc`；`MANIFEST.json` SHA-256 为 `7278943e29d8d92009d73de125cbdb93d5326a74f2d94cab2ce289963496c9ea`。日志位于 `target/slurm-3551031.log`。该增量不覆盖 Registry 解析器外置、M3/M5/M7/M9/M10 或 Runtime 行为。

自硬化学法起，后续通过完整验证的 artifact 会原子发布 `MANIFEST.json`，记录 source revision、verifier hash、job ID、host triple、Python interpreter、Cargo.lock hash、binary hash 和完成的阶段。此前 artifact 没有 manifest，其 provenance 只能由日志与外部记录重建。

## V4.2 候选包与全局迁移

候选包通过 `agy-collab policy --policy-dir <绝对路径> --json` 返回 `version = 4.2`、`validation = PASS`、`runtime.binding = PASS`，候选指纹为 `12196272d529fe76d80ca0169493706747abede253f2ead7338bd8a2c7080ce0`。相对 `--policy-dir` 被拒绝并返回结构化 JSON 错误。

2026-12-08 执行全局迁移。迁移前 Runtime 活动租约 0、非终态任务 0、`oma_runtime.py` 未运行。只读检查使用 `mode=ro&immutable=1`；早期检查产生的 0 字节 `-wal`/`-shm` 已清理，`oma.db` 大小与 mtime 未变。备份位于 `~/.config/ai-collaboration-v4/backup-v40-20261208T055601Z/`，清单为同目录下 `MANIFEST.json`。迁移后活动策略为 `version = 4.2`、`validation = PASS`、`runtime.binding = PASS`，活动指纹为 `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2`。临时副本上的 `apply -> rollback` 已验证可恢复 V4.0 指纹 `9fe98b...`。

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

`target/host-r1-smoke.log` 记录迁移前的 R1 主机只读复验。status 返回 0，权威策略当时识别为 4.0 并拒绝 V4.2 绑定。doctor 返回 2，该次日志记录的 OpenCode/Codex 版本为 v2.4.4 / 0.172.0；2026-12-08 的后续只读复核发现 OpenCode 已更新到 v2.4.5，超出代码审计基线 v2.4.4，因此 `doctor` 对 OpenCode 报 `UNVERIFIED`。Antigravity changelog 证据为 1.5.26、精确版本为 UNVERIFIED。start 与 resume dry-run 均返回 2 和空 argv。插件静态严格校验退出码为 0，仅有 generic icon note。

在该次冒烟前后，生产 OMA 数据库、Controller 锁和配额状态文件的 inode、大小、mtime 与 ctime 一致。冒烟未打开生产数据库或发起模型推理。该观察只覆盖测试窗口。
