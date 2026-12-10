# AgyFlow Rename and Worktree Migration

Date: 2026-12-08

## Migration

The requested source `/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/06_AgyCollab`
was empty. The existing Git checkout was
`/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab`; with user
confirmation, it was added as a linked worktree at the current project directory,
`/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/06_agyflow`.

The new worktree is on `feature/agyflow-rename`, based on source revision
`2d3adc4bcd0263998c0fe1c2338bc892961c7a7a`. The original checkout and branch
remain in place. Both worktrees share the original Git common directory so the
canonical Git-derived project ID remains
`92d25b2dcf77184f495c6a89f0838cf389f04fb9d7ba4e5bbbf6c2d1af3f316e`.
Only Git worktree/branch administration was added to the common repository.

## Rename mapping

- Canonical Rust package and executable: `agyflow`.
- Project-local metadata: `.agyflow/project.toml`; legacy `.agycollab` remains
  ignored for compatibility.
- New XDG configuration: `agyflow/config.toml`. If it is absent, the CLI reads
  the former `agy-collab/config.toml` without writing or moving it. The new path
  takes precedence.
- Example configuration and installation instructions use AgyFlow paths.
- Native plugin manifest identity is now `agyflow-r1-audit`; the artifact
  remains static-only and outside Antigravity discovery/install locations.
- The policy-migration script requires the job-specific verified binary through
  `AGYFLOW_BIN` (accepting `AGYCOLLAB_BIN` as an explicit legacy alias); it
  never falls back to a potentially stale build. Its historical state
  directory remains `~/.local/state/agy-collab` so any existing migration lock
  or recovery marker remains discoverable.

## Preserved compatibility and policy

- The V4.2 policy files, active-policy fingerprint
  `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2`, and
  external `~/.config/ai-collaboration-v4` policy directory are unchanged.
- The external `v4.runtime-binding` schema and deployed Runtime path are
  unchanged. The binding file and required `oma_cli.py`, `oma_runtime.py`, and
  `src/oma/lease.py` resources were found at the bound Runtime path.
- The `agy-collab.*` JSON schema IDs and project/policy digest domains remain
  stable compatibility identifiers. The rename does not change the policy
  fingerprint or project ID.
- OMA Runtime source/data, leases, tasks, dispatch, global policy, production
  plugins, and model-launch behavior were not modified. `start` and `resume`
  remain blocked; the R2 Runtime implementation milestone remains subject to
  its existing separate authorization requirement.
- Historical reports and validation records retain their original filenames
  and recorded command names. Their referenced source checkout remains present.
  Prior Slurm logs and the old release binary were copied into the new worktree
  as historical validation artifacts.

## Validation

- Git worktree common directory and project-ID preservation: **PASS**.
- External Runtime binding file and its three required resources: **PASS**.
- Slurm job `3504609`, Rust `1.89.0`: `cargo fmt --all --check`, locked Clippy,
  tests, release build, metadata check, and `status --json` all **PASS**.
  Results: 10 unit tests and 18 CLI tests passed. The log records parent HEAD
  `2d3adc4` and a dirty working tree containing the rename and exit-code fix,
  so this run is provisional rather than clean-commit evidence.
- The migrated status reports policy `4.2`, validation `PASS`, fingerprint
  `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2`, Runtime
  binding `PASS`, and the expected external Runtime root. Runtime conformance,
  ownership, sessions, active-task state, and worker state remain
  `UNVERIFIED`; dispatch remains denied.
- `target/release/agyflow --version` prints `agyflow 0.1.0` and exits
  successfully. Binary size: 2,856,392 bytes. SHA-256:
  `57ddf0deef94a0a4fabf349393eecf875d43dfe24cc821db36b939e667cba29e`.
- The first rename-validation job exposed the pre-existing nonzero exit status
  for Clap's normal `--version` response. That R1 CLI exit handling now treats
  normal help/version output as success while keeping JSON parse errors at
  exit 2; the correction is isolated in commit `b87f984` and covered by the
  final passing test run.
- Native plugin JSON and migration/Slurm script syntax checks: **PASS**.

Final clean-commit validation is recorded in [VALIDATION_EVIDENCE.md](VALIDATION_EVIDENCE.md)
after the rename and CLI fix were committed. A first independent review found
and prompted fixes for legacy project metadata, XDG fallback test strength, and
Slurm fixture isolation. A second read-only review found edge cases in fixture
Git-root isolation, canonical fixture paths, and metadata serialization. Those
are fixed and the final review remains pending; see
[R1 review](AGYCOLLAB_R1_INDEPENDENT_REVIEW.md).

- Earlier clean Slurm job `3505395` validated revision
  `173ee0d081dab5bf4680d8db967e8fea1a8dc0ad`, with 10 unit tests and 19 CLI
  tests passing. It also exercised an isolated temporary project, HOME, XDG
  config, candidate policy, and mock Runtime rooted in a standalone Git
  repository. Policy validation/binding passed, gate returned DENY, and both
  launch dry-runs remained BLOCKED with empty verified argv. Release binary
  SHA-256: `6530bcb769682e70b72edc7457b6190a0b7f21dd5fc730a5318a84027618f006`.

## Final code validation

最终代码 revision `81b7d9731b7926604160500b58e7713d0f5ddd5b` 由 Slurm 作业 `3518435` 完成格式、Clippy、11 个单元、18 个 CLI 与 2 个 exit-code 测试、release 构建、pinned snapshot 物化与完整性校验、以及隔离 smoke，状态 `COMPLETED / 0:0`；Python 侧 30 项测试同样通过。此前 revision `ea2b1ab97b9e1365a4fc966a114d8b489474390a` 由作业 `3507629` 验证，结论一致。

验证作业不再读取活动 checkout 的源码或 Cargo 配置：源快照直接由 pinned commit 的 blob 与 mode 物化（`source_snapshot_materialized=exact pinned Git tree blobs`），随后逐文件比对 Git tree（`source_snapshot_integrity=exact pinned Git tree`）。release 构建使用 job-private 构建目录，退出时清理；只有通过 smoke 的 binary 被保留在 `.agyflow-verified-artifacts/<job-specific>/release/agyflow`，作业 `3518435` 的 SHA-256 为 `50c90865c34039e636d36c2bfafcf0ebfa509a09e64b7e43ec808c7c7b5e3f6e`。日志输出的 `verified_binary_for_AGYFLOW_BIN` 指向该 artifact；后续任何单独授权的 policy migration 必须显式设置 `AGYFLOW_BIN` 与该作业的 `published_verified_sha256`，不能依赖共享或可能过时的 `release/agyflow`。

`docs/INSTALLATION_AND_ROLLBACK.md` 说明了 job-specific artifact 的选择方式、提交前须先 commit、以及如何向包装脚本传递 `--account` / `--qos` 等调度选项。原始 checkout 仍在 `2d3adc4bcd0263998c0fe1c2338bc892961c7a7a` 且未改动；没有执行 Git push。最终文档 revision 的只读复审因审查器额度耗尽尚未执行，代码 revision 已由独立只读会话复审为 PASS。
