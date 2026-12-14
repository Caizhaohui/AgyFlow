# AgyCollab R2 独立审查

**最终结论：`PASS_WITH_LIMITATIONS`**。Codex GPT-6.2 Sol HIGH 第十轮独立只读审查，绑定 code/candidate `e28733a128385e4b453a122de8af45baf6a70225` 与 docs `b613b611c39787622ebfd8ef6e8d9e968302c0fd`。无新增 finding。剩余限制：OMA writer TOCTOU、真实 Runtime 静默、独立 scheduler accounting，均为 `UNVERIFIED`。

## 审查元数据

| 项目 | 值 |
|---|---|
| Reviewer | Codex GPT-6.2 Sol, reasoning HIGH |
| 会话 | 独立 `codex exec` 只读会话，未参与实现 |
| 沙箱 | `--sandbox read-only` |
| 第一轮审查 revision | `765a6769a05b537282ca4d623ec24ba74f72511b` |
| 第一轮文档 revision | `433fe92ef93c48f0c31438e4f38d1b0edfd37f5d` |
| 第一轮结论 | `AMEND_REQUIRED` |
| 第一轮原始输出 SHA-256 | `6f20fca258d2f1e923378b90f6ea57c399d3c45ad662a018004ecc62e864b88b` |
| 第一轮命令 | `codex exec -m gpt-6.2-sol -c model_reasoning_effort=high -s read-only -C <repo> -o <output> -` |

## 第一轮结论

`AMEND_REQUIRED`。审查确认生产门禁拒绝派发、活动 V4.2 策略与最终备份清单一致、Mock 仅用于测试、角色集合来自 Routing、R1 隔离未被削弱。但发现 3 个 High、3 个 Medium、2 个 Low 问题，集中在迁移脚本的原子性与 TOCTOU、门禁对 Runtime 响应的一致性校验、接口契约字段、`--policy-dir` 目录符号链接、迁移历史指纹与活动策略状态行。

### High

1. 迁移可在 Runtime 活动状态不可证明时继续：binding 不可读或数据库缺失被当作 `0 0`，`pgrep` 失败被当作未运行，`--force` 可绕过非空 WAL 或活动 Runtime，活动检查在锁之前执行，SQLite URI 未转义。
2. Apply 可能留下混合策略，rollback 在校验前覆盖活动文件；manifest 在部署后才写；rollback 无锁且接受无 manifest 的备份。
3. 迁移写入可能通过链接或路径替换逃逸：输入叶节点检查后按路径重开，锁文件可被符号链接跟随，时间戳目录可复用，临时路径可预测。

### Medium

4. 门禁可能接受不一致的 Runtime 响应：未检查 root、fence、心跳、session 引用一致性、conformance 指纹与部署身份；显式 `--revision` 绕过本地 Git 校验。
5. 契约缺少 `ownership_status`、能力特定字段、release token 与 `session_verify`/`session_bind` 区分。
6. `--policy-dir` 跟随目录符号链接；门禁回显未校验的 role/revision；详细适配器输出可能暴露 fence/session；CLI 语法错误绕过 JSON 错误输出。
7. 迁移历史把最终指纹写成第一次迁移指纹；首次迁移 HEAD 没有已跟踪的迁移脚本；活动 `POLICY_V4.md` 仍写 `CANDIDATE_NOT_DEPLOYED`。
8. 文档夸大 Mock 覆盖并遗漏实际阻断码；Mock 测试未产生 `NOT_REGISTERED`/`NOT_HELD`。

## 修正响应

针对第一轮审查已实施：

- 迁移改为 Python 实现，使用 `mkdir` 互斥锁、严格活动状态、`mode=ro&immutable=1` 与 `Path.as_uri()`、`O_NOFOLLOW` 目录描述符、`O_EXCL` 临时文件、`mkdtemp` 备份/staging、`IN_PROGRESS` 清单与 recovery marker、回滚前哈希校验，并移除 `--force`。
- `RuntimeAdapter` 与门禁增加 root、fence、心跳、session 引用、conformance 指纹与 revision 一致性检查；未知角色与非法 revision 不再原样回显；fence/session 输出标记为 `[REDACTED]`。
- 契约增加 `ownership_status`、`session_verify`、`session_bind` 与能力特定请求/响应字段。
- `--policy-dir` 要求绝对规范目录，拒绝目录符号链接。
- 移除候选 `POLICY_V4.md` 的 `CANDIDATE_NOT_DEPLOYED` 状态行，并重新执行迁移。
- 补充 `NOT_REGISTERED`、`NOT_HELD`、心跳、fence、session、conformance 指纹等 Mock 测试与阻断码文档。

修正后的验证见 [验证记录](VALIDATION_EVIDENCE.md) 与 [R2 策略执行](R2_POLICY_ENFORCEMENT.md)。

## 第一轮审查器原始输出

```text
**Verdict: AMEND_REQUIRED.** The reviewed binary denies production dispatch, and the active V4.2 policy matches the final backup manifest. The migration can proceed without verified Runtime inactivity, and both apply and rollback can leave the live policy partially replaced. The gate’s future `ALLOW` path also accepts incomplete ownership and conformance evidence.

Reviewed implementation `765a6769a05b537282ca4d623ec24ba74f72511b`, its docs-only child `433fe92ef93c48f0c31438e4f38d1b0edfd37f5d`, and R1 baseline `63335c121822d5e0df423358cd57498487a26250`.

## Findings

### High

1. **The migration can proceed without proof that the Runtime is idle.** An unreadable binding path or missing database produces `UNVERIFIED 0 0` or `DB_MISSING 0 0`, which the activity gate accepts. A failed `pgrep` is treated as no matching process. `--force` can override a nonempty WAL or active Runtime, and the activity check runs before the migration lock without excluding Runtime writers. The script can therefore replace policy while the intended database is unchecked or a writer becomes active after the check. It also constructs the SQLite URI from an unescaped path, so URI-reserved characters can change which file or open options SQLite uses. [scripts/migrate_policy_v42.sh:87](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:87) [scripts/migrate_policy_v42.sh:112](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:112) [scripts/migrate_policy_v42.sh:150](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:150) [scripts/migrate_policy_v42.sh:233](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:233)

2. **Apply can leave a mixed policy, and rollback validates after overwriting live files.** A failed second copy or rename leaves the first replacement installed. Automatic rollback covers only a completed post-install comparison that reports a mismatch, and the manifest is written after deployment. Manual rollback takes no lock, replaces the four live files before checking the fingerprint, and accepts a backup with no manifest. A damaged backup can therefore overwrite a valid policy before the script reports a mismatch. [scripts/migrate_policy_v42.sh:264](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:264) [scripts/migrate_policy_v42.sh:287](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:287) [scripts/migrate_policy_v42.sh:359](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:359)

3. **Migration writes can escape the intended directories through links or path replacement.** The script checks input leaves and later reopens them by pathname. It also follows an existing lock-file symlink when opening it for truncation, reuses timestamp-named directories, and copies into a predictable temporary pathname before rename. A pre-existing link at a write target or a directory swapped after validation can redirect a write outside the policy directory. Shell argument expansions are generally quoted. The failure is in filesystem resolution and check/use ordering. [scripts/migrate_policy_v42.sh:63](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:63) [scripts/migrate_policy_v42.sh:175](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:175) [scripts/migrate_policy_v42.sh:213](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:213) [scripts/migrate_policy_v42.sh:238](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/scripts/migrate_policy_v42.sh:238)

### Medium

4. **The gate can accept unrelated affirmative Runtime responses.** Two linked worktrees share a project ID. A future adapter could return a lease for one and a session for the other at the same commit and receive `ALLOW`. The evaluator ignores the returned root, fence, heartbeat and session-reference agreement. It accepts bare `CONFORMANT` without checking the returned fingerprint or deployment identity, and a failed local Runtime binding is informational. An explicit nonempty `--revision` also bypasses local Git verification. This path is unreachable through the current production CLI. [src/gate.rs:95](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/gate.rs:95) [src/gate.rs:124](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/gate.rs:124) [src/gate.rs:170](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/gate.rs:170) [src/cli.rs:185](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/cli.rs:185)

5. **The contract lacks the fields and operations needed to enforce its guarantees.** It omits a read-only ownership-status capability and leaves Controller identity, native session reference and lease binding out of the relevant required fields. Its universal request list omits the release token, while the example release command supplies only that token. A Runtime implementer following the published interface cannot provide all the evidence the gate needs. The read-only `session_binding` operation also needs to distinguish verifying an existing binding from creating one. [src/contract.rs:37](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/contract.rs:37) [src/contract.rs:89](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/contract.rs:89) [src/contract.rs:145](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/contract.rs:145) [src/runtime_adapter.rs:47](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/runtime_adapter.rs:47)

6. **`--policy-dir` follows directory symlinks, and gate diagnostics echo unchecked input.** Relative paths are rejected by the policy command. `O_NOFOLLOW` protects each policy file’s final component, so a symlinked policy directory or ancestor can still supply the package. Separately, the binary reproduced raw role and revision strings in a JSON denial using harmless placeholders. A credential pasted into either field would reach captured output. Verbose adapter results would also expose populated fencing tokens or native session references once connected. CLI syntax errors bypass the JSON error reporter. [src/config.rs:99](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/config.rs:99) [src/config.rs:114](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/config.rs:114) [src/gate.rs:178](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/gate.rs:178) [src/main.rs:17](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/src/main.rs:17)

### Low

7. **The migration history gives operators the wrong fingerprint for the first deployment.** Both manifests and preserved files establish `9fe98b…` → `7c11d3dfc0a47a83c98ebbdad0f8be4c90919bb346b992cf6a74731999c11b41` → `5c7ec2…`. The guide assigns the final digest to the first deployment, so an operator checking a corrective rollback would compare against the wrong value. The first recorded HEAD contains no tracked migration script. The active `RUNTIME_BINDING.yaml` has the corrected wording, but active `POLICY_V4.md` still says `CANDIDATE_NOT_DEPLOYED`. [docs/R2A_GLOBAL_POLICY_MIGRATION.md:49](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/docs/R2A_GLOBAL_POLICY_MIGRATION.md:49) [docs/V4.2_POLICY_ALIGNMENT.md:85](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/docs/V4.2_POLICY_ALIGNMENT.md:85) [active POLICY_V4.md](/hpcfs/fhome/caizhh/.config/ai-collaboration-v4/POLICY_V4.md:12)

8. **The docs overstate gate coverage and omit emitted blockers.** The recorded mock tests never produce `NOT_REGISTERED` or `NOT_HELD`. The gate mapping omits `POLICY_FINGERPRINT_UNAVAILABLE` and `RUNTIME_SESSION_PROJECT_MISMATCH`, so a consumer using that table would lack entries for actual denials. [docs/R2_POLICY_ENFORCEMENT.md:89](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/docs/R2_POLICY_ENFORCEMENT.md:89) [docs/R2_RUNTIME_INTERFACE_CONTRACT.md:121](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/docs/R2_RUNTIME_INTERFACE_CONTRACT.md:121) [target/slurm-3503951.log:8](/hpcfs/fhome/caizhh/Desktop/03_Tool_Development/AgyCollab/target/slurm-3503951.log:8)

## Checks and evidence

- **Policy and backups.** The release binary reported `4.2 / PASS`, with binding `PASS`, for both active and candidate policy. I independently recomputed the four file hashes and framed fingerprints for the candidate, active files, and both backups’ original, `after/` and `deployed/` snapshots. The snapshots match their manifests. Active fingerprint is `5c7ec2bc1b309d2583a2741a0c70b9b0034a38af9902e7bd3c9755b88d506e99`. Candidate fingerprint is `4a4aaea35f6f7bab4c278c26977178954cafad71bc2bcb54500e7b038caeef35`. The final binding hash matches the recorded value and its wording correctly describes the V4.0 execution layer.
- **Production gate.** The binary returned exit `2`, `DENY`, and exactly `RUNTIME_PROJECT_UNVERIFIED`, `RUNTIME_OWNERSHIP_UNVERIFIED`, `RUNTIME_SESSION_UNVERIFIED`, and `RUNTIME_CONFORMANCE_UNVERIFIED`. `contract --json` reported v1 `UNIMPLEMENTED`. The CLI hardwires `UnavailableRuntime`, and the mock is test-only. The evaluator deduplicates by exact blocker code. Its positive ownership branch requires literal `agy`. Role normalization maps only to the six routing roles, and `Policy.roles` comes from `ROUTING.yaml`. Live read-only checks rejected R9, R5, R6, and a V4.0 policy with the shared `controller` alias.
- **R1 and dispatch scope.** Project identity, metadata, probe isolation, the Rust Runtime inspection module and `Cargo.lock` are unchanged from R1. `start` and `resume` share the same unconditional `BLOCKED` result, empty verified argv and exit `2`. The R2 fixture launch test is recorded as passing, and the raw R1 host log shows both blocked commands. The candidate’s disabled models are outside routing. DeepSeek Flash appears only as the R3/R4 second fallback and requires a recorded Runtime budget. The structural validator does not independently enforce the registry’s `authorization_scope` metadata. The reviewed CLI contains no dispatch path.
- **Slurm.** `target/slurm-3503951.log` records exact revision `765a676…`, Rust 1.89.0, **8 unit and 16 integration tests passed**, release build completion, and SHA-256 `d0872d381a746bd3dda88991a3b9eec03cad8ed6e9aca581f775e5b94e191068`. The local release binary and the earlier `3503931` log match that digest. The pinned runner sequences fmt and Clippy before tests and hashing under `set -euo pipefail`. The log supports their success through that sequence. The separate Slurm accounting claim `COMPLETED / 0:0` is **UNVERIFIED** directly.

## Limitations and minimum amendments

The migration record explicitly reports creation and removal of a zero-byte WAL and a 32 KB SHM during the earlier production activity check. The corrected source uses `mode=ro&immutable=1` and checks for a nonempty WAL before opening SQLite. Current metadata matches the recorded main DB size and mtime, with both sidecars absent. Historical main DB byte equality, exact first-run script bytes, and the absence of other historical OMA source, lease, task, Slurm or credential changes are **UNVERIFIED**. The historical R2 host dry-run and rollback rehearsal are **UNVERIFIED** beyond the narrative record. I did not run builds, tests, migration, `start`, `resume`, or `doctor`, and made no file changes.

1. Require verified Runtime quiescence throughout installation, including a validated binding, an escaped read-only SQLite URI, and a hard stop on uncertain activity or nonempty WAL. Use one lock for apply and rollback, securely open trusted directories, and create exclusive temporary paths. Validate the backup and persist recovery information before the first replacement. Cover partial failure, interruption and corrupt backups with isolated evidence.
2. Require one coherent project, worktree, Git revision, policy, Runtime deployment, fresh fenced lease and native session before `ALLOW`. Align the wire contract with those checks. Reject symlinked policy-directory components and emit stable, allowlisted diagnostics. Keep the production adapter unavailable and the launcher blocked within the existing OMA scope.
3. Correct the migration timeline, deployment metadata and coverage claims. Record the exact applied script and input digests, and attach raw read-only host and isolated rollback evidence for the amended revision.
```

## 第二轮流

| 项目 | 值 |
|---|---|
| 第二轮审查 docs revision | `412db8f0af82f8fa47b79a04d68525e7fe6b5243` |
| 第二轮审查 code/candidate revision | `a173be08eea54cb7f4814756a432d9b4cacda6e5` |
| 第二轮结论 | `AMEND_REQUIRED` |
| 第二轮原始输出 SHA-256 | `37c3edf538b6826ef37c2b08d74777d7540e7a4d179b48739586a1ad6c551bc9` |

第二轮确认：

- Low 7（迁移历史首个指纹、活动策略状态行）与 Low 8（Mock 覆盖、阻断码映射）为 `PASS`。
- High 1-3、Medium 4-6 仍为 `FAIL`，但失败范围已缩小到 binding schema 校验、rollback 静默校验、recovery marker 归属、worktree/lease 一致性、契约字段、`/./` 路径与非 UTF-8 参数等边界。
- 新增 High：显式 rollback 未做 Runtime 静默检查，且可能清除另一个迁移的 recovery marker。
- 新增 Low：默认适配器同时缺少两个 session 引用时错误报告 `RUNTIME_OWNERSHIP_SESSION_MISMATCH`，导致真实阻断数为 5 而文档写 4。
- 新增 Low：迁移指南的 `migrated_from`/时间戳、`3503931` 单元测试数量、契约 Mock 覆盖描述与产物不一致。

针对第二轮的修正：

- `runtime_root()` 现在校验 `schema`、`version`、`framework_id`、`controller_policy`、绝对规范路径和三个 Runtime 入口文件；malformed binding 返回 `BINDING_INVALID`。
- apply 与 rollback 都在获取锁之前执行输入校验；显式 rollback 增加 Runtime 静默检查。
- recovery marker 在最终活动检查之后写入；若最终检查失败，manifest 标记为 `ABORTED` 且不写 marker。
- rollback 只清除指向同一备份的 recovery marker；备份哈希校验与安装使用同一份内存字节，避免校验后重读。
- 新增 `worktree`、`lease_id` 与 session 引用一致性检查；conformance runtime revision 必须是 40/64 位十六进制。
- 默认适配器在所有权和会话引用都缺失时不再错误报告 session mismatch；真实阻断恢复为 4 个。
- 契约增加 `worktree`、`lease_id`、原始 `session_ref` 与 `session_bind` 的 `fencing_token` 请求字段。
- `--policy-dir` 使用 `OsStr` 字节比较拒绝 `/./` 与尾斜杠；`main` 改用 `args_os()`，非 UTF-8 参数返回 JSON 错误而不是 panic。
- 修正迁移指南的 `migrated_from: "V4.2"`、激活时间、`3503931` 单元测试数量与契约 Mock 描述。

## 第二轮审查器原始输出

```text
## Verdict — AMEND_REQUIRED

Migration can still proceed without establishing quiescence for the bound Runtime, and some post-install verification failures bypass automatic rollback. The future gate can still return `ALLOW` without proving that the lease, session, worktree, and Runtime deployment agree. The reviewed production binary returned `DENY`, and the launcher remains blocked in source.

## Reviewed revisions and evidence

| Evidence | Revision or fingerprint |
|---|---|
| Documentation | `412db8f0af82f8fa47b79a04d68525e7fe6b5243` |
| Code and candidate policy | `a173be08eea54cb7f4814756a432d9b4cacda6e5` |
| R1 baseline | `63335c121822d5e0df423358cd57498487a26250` |
| Active policy, independently recomputed | `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2` |
| Committed candidate, independently recomputed | `12196272d529fe76d80ca0169493706747abede253f2ead7338bd8a2c7080ce0` |

I inspected the first-pass report, the committed migration and gate sources, the contract and tests, Slurm job `3504113`’s local log and release binary, and the three deployment manifests and preserved policy snapshots. The final backup, `~/.config/ai-collaboration-v4/backup-v42-akg0agwv/`, records `COMPLETE` at `aa02d02e039700e99571917c4203960860c62f7b`. Its recorded script hash matches that commit. The migration script change in `a173be0` only updates the printed rollback command.

## First-pass findings

1. **High 1 — FAIL.** Both apply checks require `OK`, zero leases and tasks, and `pgrep` reporting no matching process. The first check runs under the migration lock and the second just before installation. The named failure states block apply, `--force` is gone, and the URI uses `Path.as_uri()` with `mode=ro&immutable=1`. However, `runtime_root()` extracts a path from a line of text without validating the binding schema or identity. A malformed binding with an existing path can reach `OK`. The migration lock also cannot prevent an OMA writer from starting after the final check.

2. **High 2 — FAIL.** Apply writes the `IN_PROGRESS` manifest and recovery marker before replacement. It attempts rollback when installation raises or verification returns a mismatch. An exception or `SystemExit` from `verify_state()` bypasses that handler. Explicit rollback shares the lock, requires a manifest, checks all four hashes before installation, and compares the restored fingerprint. It reopens the backup files for installation after checking them, so the bytes checked and restored can differ.

3. **High 3 — FAIL.** Live installation uses `O_NOFOLLOW` directory descriptors, exclusive temp files, and same-directory rename. Backup and staging use `mkdtemp`, and the lock uses `mkdir`. Apply acquires the lock and writes its owner before validating the state directory. Rollback validates only the backup directory. The installer’s absolute-path `O_NOFOLLOW` opens protect the final component, leaving parent components exposed to replacement after validation.

4. **Medium 4 — FAIL.** The gate checks the binding, project root, fence presence, heartbeat age, matching session references, and conformance fingerprint. It accepts any nonempty Runtime revision and skips the requested-versus-current comparison when local HEAD is unavailable. Ownership and session responses carry no worktree or shared lease identity, so matching project IDs and session references leave cross-worktree or stale-lease agreement unproven.

5. **Medium 5 — FAIL.** The three requested capabilities and per-capability field maps are present, including `fencing_token` for release. The status responses expose session-reference presence booleans, which cannot establish the reference equality the gate requires. `session_bind` also has no fencing token or equivalent lease identifier in its request.

6. **Medium 6 — FAIL.** The release CLI rejected a symlinked ancestor and a `..` path, but accepted an explicit `/./` component with a trailing slash. Unknown role and invalid revision placeholders produced `UNKNOWN` and `INVALID`. Source and recorded mock assertions confirm fence and session-reference redaction. Ordinary syntax errors returned JSON with exit `2`, but a non-UTF-8 argument caused `std::env::args()` to panic before parsing.

7. **Low 7 — PASS.** The guide records `7c11d3dfc0a47a83c98ebbdad0f8be4c90919bb346b992cf6a74731999c11b41` for the first deployment. It matches the manifest and recomputed snapshot fingerprint. Active `POLICY_V4.md` omits `CANDIDATE_NOT_DEPLOYED`, and the active binding specifies V4.2 policy with V4.0 execution.

8. **Low 8 — PASS.** The mock tests assert denials for all eight requested cases. The Slurm log records both test functions passing. A static comparison found that the mapping lists all 32 distinct blocker codes emitted by the evaluator.

## New findings

- **High — Explicit rollback bypasses quiescence and can clear another migration’s recovery marker.**
- **Low — Production denial reports a session mismatch when both references are absent.**
- **Low — Three recorded details disagree with the artifacts:** `migrated_from`/activation time, `3503931` unit-test count, and the `STALE` mock description.

## Checks and limitations

- Job `3504113` records revision `a173be0`, 10 unit and 16 integration tests passed, and release completion. Binary SHA-256 matches the log.
- Policy and scope: both policy commands returned `4.2 / PASS` with binding `PASS`; per-file hashes and fingerprints matched all manifests; `contract --json` returned v1 `UNIMPLEMENTED`; R1 isolation unchanged; launch blocked.
- **UNVERIFIED:** original migration script bytes, rollback rehearsal under interruption/corruption, historical byte-for-byte preservation of OMA state.
```

## 第三轮流

| 项目 | 值 |
|---|---|
| 第三轮审查 docs revision | `97f615b01985d9d1de5839ca92f2c2a0da94e7ea` |
| 第三轮审查 code/candidate revision | `211bda6e2f8922bb612d6ff62e0905e3fddc995e` |
| 第三轮结论 | `AMEND_REQUIRED` |
| 第三轮原始输出 SHA-256 | `ab8ea345e7db121d748693f541b74e0d6f2926f31ec70ca8f516f46d0ca3854d` |

第三轮确认 `Medium 5`（契约字段）、`Medium 6`（CLI 路径与输入安全）、`Low 7`（历史与元数据）为 `PASS`。仍失败的点：

- `runtime_root()` 未检查 binding 路径是否 canonical，line parser 可接受重复键。
- 显式 rollback 在拒绝外来 recovery marker 前可能已修改活动文件；无 marker 时不写回滚记录。
- `atomic_write()` 在 `os.replace()` 之后才检查目录描述符；`require_canonical_dir()` 接受相对路径。
- `HELD` 但缺少 ownership session 引用时可 `ALLOW`；ownership 缺少 revision 与策略指纹检查。
- Mock 未覆盖 session worktree 不一致，尽管文档声称覆盖。
- apply 未要求候选/staged/活动的 `runtime.binding = PASS`，也未检查目标 Runtime root 与活动 root 一致。
- backup 读回校验被移除。
- `session-bind` 建议命令缺少 `--worktree` 与 `--fencing-token`。

针对第三轮的修正：

- `runtime_root()` 要求 binding 路径绝对且 canonical，拒绝重复键；`plan` 要求活动与候选 `runtime.binding = PASS` 且 Runtime root 一致。
- `atomic_write()` 先打开目录描述符，再通过 `dir_fd` 创建临时文件、`os.replace` 与 `fsync`；`require_canonical_dir()` 拒绝相对路径。
- apply 在最终活动检查后才写 recovery marker；若检查失败，manifest 标记 `ABORTED` 且不写 marker。
- rollback 先校验备份哈希，再写 `ROLLBACK_IN_PROGRESS` marker，最后安装；marker 必须指向同一备份。
- 恢复备份文件读回校验。
- 门禁要求 ownership 的 `session_ref`、`revision`、`policy_fingerprint`，并新增 `RUNTIME_OWNERSHIP_SESSION_REFERENCE_MISSING`、`RUNTIME_OWNERSHIP_REVISION_MISMATCH`、`RUNTIME_OWNERSHIP_POLICY_MISMATCH`。
- 新增 Mock `session_worktree_mismatch` 与 `RUNTIME_SESSION_WORKTREE_MISMATCH` 测试。
- 契约建议命令补齐 `--worktree` 与 `--fencing-token`。

## 第三轮审查器原始输出

```text
# Verdict — AMEND_REQUIRED

Migration and recovery still have fail-closed gaps. The gate can reach `ALLOW` with incomplete ownership evidence when given a future adapter. The reviewed release binary returned `DENY` with all four documented Runtime blockers, and the launcher remains blocked in source.

## Reviewed revisions and evidence

| Item | Exact revision or fingerprint |
|---|---|
| Documentation | `97f615b01985d9d1de5839ca92f2c2a0da94e7ea` |
| Code and candidate policy | `211bda6e2f8922bb612d6ff62e0905e3fddc995e` |
| R1 baseline | `63335c121822d5e0df423358cd57498487a26250` |
| Active policy, recomputed | `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2` |
| Candidate policy, recomputed | `12196272d529fe76d80ca0169493706747abede253f2ead7338bd8a2c7080ce0` |
| Release binary, recomputed SHA-256 | `605a6604efa96f2b8e8456dbde1da84e14dba53743a5efe9d88a71f7b1f85dfa` |

## Second-pass findings

1. **High 1 — FAIL.** `runtime_root()` checks the four identity fields and the three entry files. It resolves the absolute path but never checks whether the supplied path is canonical, so a symlink alias can pass. The line-based parser also accepts duplicate keys and can extract the expected fields from malformed YAML.
2. **High 2 — FAIL.** Apply writes `IN_PROGRESS` before replacement and creates the recovery marker after the final check. Automatic rollback inherits the lock and performs no fresh activity check. Marker deletion requires a matching backup, but that check comes after rollback changes the live files and selected manifest.
3. **High 3 — FAIL.** `atomic_write()` checks the directory descriptor after `os.replace()`. `require_canonical_dir()` compares against `abspath(path)`, so a relative input can pass.
4. **Medium 4 — FAIL.** `HELD` with no ownership `session_ref` and an otherwise valid `BOUND` response can reach `ALLOW`. The adapter response types omit the ownership revision and policy fingerprint declared by the contract.
5. **Medium 5 — PASS.** `contract --json` contains `ownership_status`, `session_verify`, `session_bind`, `worktree`, `lease_id`, raw `session_ref`, and `fencing_token` in `session_bind`.
6. **Medium 6 — PASS.** The release binary rejected symlinked, `/./`, and trailing-slash policy paths; non-UTF-8 arguments returned JSON; unknown roles and invalid revisions were allowlisted; fence/session references were redacted.
7. **Low 7 — PASS.** First deployment fingerprint, active policy status, `migrated_from`, activation time, and test counts match the artifacts.
8. **Low 8 — FAIL.** The enforcement doc claims mock coverage of `RUNTIME_SESSION_WORKTREE_MISMATCH`, but the mock always returns the current worktree in `session_status()`.

## New findings

- **High — Apply can install a policy whose Runtime binding fails validation.** Quiescence is sampled using the active binding; candidate, staged, and post-install checks omit `runtime.binding`.
- **High — Explicit rollback can change live policy before rejecting a foreign recovery marker.**
- **Medium — Apply dropped backup read-back verification.**
- **Medium — The proposed `session-bind` command omits the fence.**

## Checks performed and limitations

- Job `3504188` records revision `211bda6`, 10 unit and 16 integration tests, release completion, and the matching binary hash. Scheduler accounting is **UNVERIFIED** independently.
- Both policy calls returned `4.2 / PASS` with binding `PASS`; default gate returned `DENY` with exactly the four Runtime blockers; contract returned v1 `UNIMPLEMENTED`; R1 isolation unchanged; launch blocked.
- **UNVERIFIED:** migration and rollback under interruption, corruption, or concurrent OMA writes; original first-deployment script bytes; historical byte-for-byte preservation of external OMA state.
```

## 第四轮流

| 项目 | 值 |
|---|---|
| 第四轮审查 docs revision | `a8d249a0e9f280977e63d2fe095db4c3954808f3` |
| 第四轮审查 code/candidate revision | `acafa4b49ce53f0ed275080c1b63989defa078c9` |
| 第四轮结论 | `AMEND_REQUIRED` |
| 第四轮原始输出 SHA-256 | `76af4ff464ae23198c9bdb20f229eef1ef4b636cc6765642308ec3923810088d` |

第四轮确认 `Medium 4`（门禁一致性）、`Medium 5`（契约字段）、`Medium 6`（CLI 输入安全）、`Low 7`（历史元数据）、`Low 8`（Mock worktree 与阻断码映射）为 `PASS`。仍失败：

- `atomic_write()` 仍按路径名创建/替换，再打开目录描述符；`require_canonical_dir()` 仍用 `abspath`，相对路径可通过。
- `check_recovery()` 只阻断 `IN_PROGRESS`，会删除 `ROLLBACK_IN_PROGRESS`，后续 apply 可丢弃中断的回滚记录。
- 旧部署备份的 `before` 记录没有 `binding` 字段；新 `verify_state()` 会把 `None` 与 `PASS` 比较，导致 rollback 在恢复文件后失败。
- 最终活动检查可能重新读取 binding，探测与已验证 root 不同的 Runtime。
- 文档声称 Mock 覆盖 ownership session 缺失、ownership revision/policy 不匹配，但 Mock 没有这些用例。

针对第四轮的修正：

- `atomic_write()` 先打开目录描述符，再通过 `dir_fd` 创建临时文件、`os.replace` 与 `fsync`；`require_canonical_dir()` 拒绝相对路径并要求 `resolve() == path`。
- `check_recovery()` 同时阻断 `IN_PROGRESS` 与 `ROLLBACK_IN_PROGRESS`。
- `verify_state()` 在旧备份没有 `binding` 字段时跳过 binding 比较，仍校验 version/validation/fingerprint；新备份同时校验 binding。
- 最终活动检查使用已验证的 `active_root`，不再重新解析 binding。
- `binding_fields()` 拒绝重复键；`runtime_root()` 要求 binding 路径 canonical。
- 恢复 backup 读回校验；新增 `missing_ownership_session_ref`、`ownership_revision_mismatch`、`ownership_policy_mismatch` Mock 用例与测试。

## 第四轮审查器原始输出

```text
## Verdict — AMEND_REQUIRED

The fourth pass closes the ownership-evidence gap and adds the missing session-worktree test. Migration still has path-safety and quiescence gaps. The new rollback path can reject all three documented deployment backups after replacing the live files, and a subsequent apply can discard the interrupted-rollback marker. The shipped launcher remains blocked.

## Reviewed revisions and evidence

| Item | Exact revision or fingerprint |
|---|---|
| Documentation | `a8d249a0e9f280977e63d2fe095db4c3954808f3` |
| Code and candidate policy | `acafa4b49ce53f0ed275080c1b63989defa078c9` |
| R1 baseline | `63335c121822d5e0df423358cd57498487a26250` |
| Committed candidate, independently recomputed | `12196272d529fe76d80ca0169493706747abede253f2ead7338bd8a2c7080ce0` |
| Recorded deployment, reconstructed and matched to all four manifest hashes | `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2` |
| Release binary, independently hashed | `e26505188f4da506a98380a91f246d619263e3697f73a3f2c8840d31ab753d26` |

### Third-pass findings

| Item | Result | Evidence |
|---|---|---|
| 1. High — Migration quiescence | FAIL | `runtime_root()` accepts a noncanonical path after resolving; line parser overwrites duplicate keys; final check reloads the active binding. |
| 2. High — Atomicity and recovery | FAIL | Automatic rollback skips explicit quiescence; a later apply deletes `ROLLBACK_IN_PROGRESS`. |
| 3. High — Path safety | FAIL | `atomic_write()` replaces by pathname before opening the directory FD; `require_canonical_dir()` accepts relative paths. |
| 4. Medium — Gate coherence | PASS | Ownership session reference, lease ID, fence, heartbeat, revision, worktree, fingerprint, and conformance checks are present. |
| 5. Medium — Contract fields | PASS | `ownership_status`, `session_verify`, `session_bind`, `worktree`, `lease_id`, raw `session_ref`, `fencing_token` present. |
| 6. Medium — CLI input safety | PASS | Symlink/`/./`/trailing-slash rejection, non-UTF-8 JSON, allowlisted role/revision, redaction. |
| 7. Low — History and metadata | PASS | Deployment fingerprints, activation time, `migrated_from`, and test counts match. |
| 8. Low — Mock worktree and blocker mapping | PASS | Session worktree mismatch tested; 40 emitted and 40 documented blocker codes. |

### New findings

1. **High — A subsequent apply discards an interrupted rollback record.**
2. **High — All three documented deployment backups fail the new binding comparison after installation.**
3. **Low — The enforcement guide overstates mock coverage.**

### Checks and limitations

- Job `3504211` records revision `acafa4b`, 10 unit and 16 integration tests, release completion, and the matching binary hash.
- Backup evidence matched; active fingerprint reconstructed; current live policy files **UNVERIFIED** in this pass.
- Historical preservation of external OMA state and migration behavior under interruption/corruption/concurrent writes are **UNVERIFIED**.
```

## 第五轮流

| 项目 | 值 |
|---|---|
| 第五轮审查 docs revision | `dc29417808c779648585b1d2a7e910f627c7c6b7` |
| 第五轮审查 code/candidate revision | `0f5707ea874be75d7ca4e344343c20d7ef56a08b` |
| 第五轮结论 | `AMEND_REQUIRED` |
| 第五轮原始输出 SHA-256 | `936ce80a03647bbaa727e1c5d5b91ebed9aea31ce77e7ed57f9574dc533b79ba` |

第五轮确认 `Path safety`、`Recovery marker`、`Legacy backup rollback`、`Mock coverage` 为 `PASS`。发现：

- **High · New：** `plan`/`apply` 把 `policy --json` 的 `runtime.root` 字符串直接传给需要 `Path` 的 `runtime_activity()`，正常迁移路径会抛 `TypeError`。
- **High · 第四轮遗留：** 自动回滚直接调用 `rollback_from()`，没有重新做 Runtime 静默检查。
- **Medium · New：** 传入非空 root 会跳过 Python `runtime_root()` 的 canonical/entry 校验；Rust `policy` 的 `PASS` 可能接受非 canonical 路径。
- **Medium · 文档：** 迁移指南把 `backup-v42-20261208T060111Z` 标成“修正后”，实际它恢复 `7c11d3...`；`5c7ec2...` 在 `backup-v42-akg0agwv`。
- **Low · 文档：** 契约签名缺 `policy_fingerprint`；`COMPLETED / 0:0` 没有独立 scheduler 记录。

针对第五轮的修正：

- `runtime_activity()` 与 `runtime_quiescent()` 接受 `str | Path` 并转换为 `Path`；`plan` 与 `apply` 均用 `runtime_root()` 校验 canonical root 后再传入。
- `rollback_from()` 在写 `ROLLBACK_IN_PROGRESS` 与安装前重新检查 Runtime 静默；自动回滚与显式回滚都走该检查。
- 契约文档的 `ownership_status` 签名补上 `policy_fingerprint`。
- 迁移指南修正两个 V4.2 回滚快照的标签。
- 验证记录注明 `COMPLETED / 0:0` 来自本地 `sacct`，独立 accounting 为 `UNVERIFIED`。

## 第五轮审查器原始输出

```text
## Verdict: AMEND_REQUIRED

The fifth-pass change introduces a `TypeError` on the normal migration path. `plan` crashes before it checks Runtime activity, and `apply --confirm` calls `plan` before it can install anything. The production gate still returns `DENY`, and the launcher remains blocked in the reviewed source.

## Findings

1. **High · New · `plan` and `apply` fail on a valid binding.** `policy --json` emits `runtime.root` as a JSON string. `plan()` passes the decoded string to `runtime_quiescent()`, and `runtime_activity()` evaluates `root / "state/oma.db"`, which requires a `Path`. `apply()` invokes `plan()` and passes the same string type at its final check. Job 3504232 ran the Rust suite, which does not exercise this Python path.
2. **High · Still open from the fourth pass · Automatic rollback skips quiescence.** Install and verification failures call `rollback_from()` directly. That function can rewrite all four active policy files after the earlier activity snapshot, even if OMA activity has since started.
3. **Medium · New · `plan` and `apply` bypass the stricter binding checks.** Passing a non-null root skips Python’s `runtime_root()` validator. The Rust policy CLI canonicalizes the configured path and checks the entry files with `is_file()`, so its `PASS` can accept a noncanonical binding path or a symlinked entry that the Python validator would reject.
4. **Medium · Documentation · The guide names the wrong rollback snapshot.** `backup-v42-20261208T060111Z` restores `7c11d3…`; the corrected `5c7ec2…` is preserved in `backup-v42-akg0agwv`.

## Fourth-pass verification

| Item | Result | Evidence |
|---|---|---|
| Path safety | PASS | `atomic_write()` opens the directory first and uses its descriptor for temp creation, replacement and fsync. |
| Recovery marker | PASS | Both `IN_PROGRESS` and `ROLLBACK_IN_PROGRESS` fail before unlink. |
| Legacy backup rollback | PASS for snapshot compatibility | All 12 hashes and three fingerprints matched; `verify_state()` skips absent binding. |
| Final quiescence | FAIL | Captured `active_root` is a string; activity check cannot complete. |
| Binding validation | FAIL on apply path | `runtime_root()` is bypassed. |
| Mock coverage | PASS | Missing ownership session, revision, policy, session worktree cases are asserted. |
| Evidence and docs | PASS local log / FAIL docs consistency / UNVERIFIED scheduler | Log matches revision/tests/hash; docs inconsistency and no independent accounting. |

## Checks and limitations

- Active files matched all four target hashes; migration-script hash matched the manifest.
- `policy` returned `4.2 / PASS` with binding `PASS`; `gate` returned `DENY` with exactly four Runtime blockers; `contract` returned v1 `UNIMPLEMENTED`.
- **UNVERIFIED:** independent Slurm accounting, live Runtime quiescence, interruption/corruption/concurrent-write behavior, historical external OMA state.
```

## 第七轮流

| 项目 | 值 |
|---|---|
| 第七轮审查 docs revision | `e7b86cc29ada2f1e1940f97194c72b835cca241d` |
| 第七轮审查 code/candidate revision | `371f1b294ce4e7c476b485b47a0cf17b9ccf3a82` |
| 第七轮结论 | `AMEND_REQUIRED`（仅 Low） |
| 第七轮原始输出 SHA-256 | `769722c65da3d8df46cf2c70dcae29f1a9e4063fc86ed34b5e9e6c9f2c73b455` |

第七轮确认 `staged binding validation`、`rollback guide`、`recorded evidence`、`gate/contract/mock/launcher` 为 `PASS`。剩余 Low：

- `plan()` 调用 `validate_inputs()` 会创建 `STATE_DIR`，不是严格只读。
- 复用已部署 binding 作为候选时，`make_stage()` 会插入第二个 `migrated_from`，触发重复键拒绝。
- 验证记录表格的 accounting note 位置曾被指出破坏表格（已调整到行后）。

修正：

- `validate_inputs(create_state: bool = True)`；`plan`/`verify` 使用 `create_state=False`，不再创建状态目录。
- `make_stage()` 先删除所有现有 `migrated_from` 行，再插入唯一一行；复用部署 binding 的候选现在可以通过 staging。
- 验证记录表格保持 3 列，accounting note 位于行后。

## 第七轮审查器原始输出

```text
## Verdict — AMEND_REQUIRED

The staged binding check and rollback sequence are in place. The validation evidence table remains malformed, and `plan` can create a state directory.

### Sixth-pass verification

| Item | Result | Evidence |
|---|---|---|
| 1. Staged binding validation | PASS | `apply` reads the staged binding through the same Python validator used by `plan`, before writing the recovery marker or replacing active files. |
| 2. Rollback guide | PASS | The documented sequence matches `rollback_from`: marker identity, backup hashes, quiescence recheck, `ROLLBACK_IN_PROGRESS`, install, verify, and clear. |
| 3. Validation evidence table | FAIL | The accounting note is after the rows. The header has three cells and the separator has four. |
| 4. Regression | PASS for gate/contract/mock/launcher; UNVERIFIED for current plan/temp apply-rollback execution. |
| 5. Recorded evidence | PASS | Job 3504276 records revision, 10 unit + 16 integration tests, release completion, matching binary hash. |

### Additional findings

- **Low, pre-existing — `plan` can write to disk.** `plan()` calls `validate_inputs()`, which creates `STATE_DIR` and missing parents.
- **Low — A custom candidate reused from a deployment can pass `plan` and fail staging.** When the candidate already has one `migrated_from` key, `make_stage()` inserts a second.

### Checks and limitations

**UNVERIFIED:** independent Slurm accounting, live Runtime quiescence, concurrent OMA writes, recovery under interruption or corruption, and historical preservation of external OMA state.
```

## 第八轮流

| 项目 | 值 |
|---|---|
| 第八轮审查 docs revision | `1069a478fa696a1e740e34e13cb2590b0ebcfcc2` |
| 第八轮审查 code/candidate revision | `43528d621e40fee1a260e80aee3d406a39490aa1` |
| 第八轮结论 | `AMEND_REQUIRED`（仅 Low） |
| 第八轮原始输出 SHA-256 | `a1dd9b50bdc3ba3a7c46475b8957993f70a13799702fc35c907aca6005783d67` |

第八轮确认 read-only state 处理、gate/contract/mock/launcher 回归、Slurm 证据为 `PASS`。剩余两个 Low：

- `migrated_from :`（冒号前有空格）被 validator 接受，但 staging 的 `startswith("migrated_from:")` 过滤没有删除，导致重复键。
- `VALIDATION_EVIDENCE.md` 表头 3 列、分隔符 4 列。

修正：

- staging 过滤改为按冒号前 key（去空白）比较，删除所有 `migrated_from` 变体后插入唯一一行；已验证带空格键的候选可以 apply。
- 表格分隔符改为 3 列。

## 第八轮审查器原始输出

```text
## Verdict — AMEND_REQUIRED

Two Low issues remain. The validation evidence table still has a four-cell separator, and staging can still reject a reused binding that passes the input validator.

### Verification results

1. PASS — Read-only state-directory handling.
2. FAIL — Reused deployment binding. `migrated_from :` with a space is accepted by the validator but not removed by the staging filter.
3. FAIL — Validation evidence table. Header/rows have three cells; separator has four.
4. PASS — Gate, contract, mock, and launcher regression checks.
5. PASS — Recorded Slurm evidence. Job 3504296 records revision, 10 unit + 16 integration, release, matching hash.

### Limitations

**UNVERIFIED:** OMA-writer TOCTOU protection, live Runtime quiescence, and independent scheduler accounting.
```

## 第九轮流

| 项目 | 值 |
|---|---|
| 第九轮审查 docs revision | `dd12a3a3308a75221a2c6d0aa54b0ddf05114096` |
| 第九轮审查 code/candidate revision | `7f6cebd5d5c968af22a2a1196e0ec32d5da3732c` |
| 第九轮结论 | `AMEND_REQUIRED`（仅一个 Low） |
| 第九轮原始输出 SHA-256 | `aa131893efacc482ca86aa42384dfc6222ea420688f6bb69b88aa76ceaf05a28` |

第九轮确认 reused `migrated_from`（顶层）、验证表格、Rust/CLI 回归、Slurm 证据为 `PASS`。新增 Low：

- staging 的 key 匹配会去掉缩进，把 `monitoring` 下的嵌套 `activated_at_local` 误当成顶层键重写，可能产生重复顶层键。

修正：

- staging 的 `key()` 只匹配不带前导空白的顶层行；嵌套键保持不变。已验证带嵌套 `activated_at_local` 的候选可以 apply，顶层与嵌套各保留一行。

## 第九轮审查器原始输出

```text
## Verdict — AMEND_REQUIRED

Both eighth-pass fixes work for the reported cases. The staging change introduces one new Low regression for bindings with nested metadata.

### New finding

**Low — Staging can turn a valid reused binding into one with duplicate top-level keys.** The validator skips indented lines, but the new staging helper strips indentation when matching keys. A reused binding with the usual top-level `activated_at_local` and another `activated_at_local` as the last key under `monitoring` can pass input validation. Staging rewrites the nested key at the top level, producing two `activated_at_local` keys.

### Verification

| Item | Result |
|---|---|
| Reused `migrated_from` | PASS for top-level forms; FAIL for nested-key case. |
| Validation evidence table | PASS (3 cells, note after rows). |
| Rust and CLI regression | PASS; gate DENY with four blockers, contract v1 UNIMPLEMENTED, launcher BLOCKED. |
| Slurm evidence | PASS for local record; open limits UNVERIFIED. |

### Review limits

**UNVERIFIED:** OMA-writer TOCTOU, live Runtime quiescence, independent scheduler accounting.
```

## 第十轮流（最终）

| 项目 | 值 |
|---|---|
| 第十轮审查 docs revision | `b613b611c39787622ebfd8ef6e8d9e968302c0fd` |
| 第十轮审查 code/candidate revision | `e28733a128385e4b453a122de8af45baf6a70225` |
| 第十轮结论 | `PASS_WITH_LIMITATIONS` |
| 第十轮原始输出 SHA-256 | `cfbd2753c54eb41928aaf2eaf87f4cfa63a3733a5fd0730a2e4deebd8b8f2845` |

第十轮确认：

- `Nested-key staging`：PASS（只匹配顶层键，嵌套 `monitoring.activated_at_local` 保持不变；历史记录中已验证 apply 成功）。
- `Validation evidence table`：PASS（3 列表头、分隔符与 15 行数据）。
- `Rust/CLI regression`：PASS（Rust/tests/Cargo/config/policy 与第九轮相同；`policy` 4.2/PASS，`gate` DENY + 4 个 Runtime 阻断，`contract` v1 UNIMPLEMENTED，launcher BLOCKED）。
- `Slurm evidence`：PASS（job 3504329，revision e28733a，10 单元 + 16 集成测试，release，binary SHA-256 e2650518...）。
- 无新增 finding。

剩余 `UNVERIFIED`：

- OMA writer TOCTOU 保护。
- 真实 Runtime 静默。
- 独立 scheduler accounting。
- 嵌套键 staging/apply 的独立执行（第十轮使用源码检查与历史记录）。

## 第十轮审查器原始输出

```text
**Verdict: PASS_WITH_LIMITATIONS.** The committed staging fix resolves the ninth-pass Low finding by source inspection. No new findings in the requested scope.

### Reviewed revisions and evidence

- Docs `b613b611c39787622ebfd8ef6e8d9e968302c0fd`
- Code and candidate `e28733a128385e4b453a122de8af45baf6a70225`
- Ninth-pass comparison docs `dd12a3a3308a75221a2c6d0aa54b0ddf05114096` and code `7f6cebd5d5c968af22a2a1196e0ec32d5da3732c`
- R1 baseline `63335c121822d5e0df423358cd57498487a26250`

### Checks and results

| Item | Result | Evidence |
|---|---|---|
| 1. Nested-key staging | PASS by source inspection. | `key()` rejects lines with leading whitespace before matching. The staging loop rewrites the existing top-level `activated_at_local` in place and copies `monitoring.activated_at_local` with its indentation and value intact. |
| 2. Validation evidence table | PASS. | 3 header cells, 3 separator cells, 3 cells in each of 15 data rows; accounting note after the rows. |
| 3. Rust and CLI regression | PASS. | Git diff from `7f6cebd` to `e28733a` empty for Rust/tests/Cargo/config/policy. `policy` 4.2/PASS; `gate` DENY with four blockers; `contract` v1 UNIMPLEMENTED; launcher BLOCKED. |
| 4. Slurm evidence | PASS for the local record. | Job 3504329 records revision, 10 unit + 16 integration tests, release completion, and matching binary hash. |

### Limitations

- **UNVERIFIED:** Independent execution of the nested-key staging and apply case.
- **UNVERIFIED:** OMA-writer TOCTOU protection, live Runtime quiescence, and independent scheduler accounting.
```

## R2 硬化复审（2026-12-10）

| 项目 | 值 |
|---|---|
| 审查 code revision | `13cb5db1a8293ffca02c32af66d91f53ef86bfaf` |
| 同轮 Slurm | job `3520271`，PASS |
| 结论 | `ACCEPT_WITH_LIMITATIONS` |
| 当前可达 fail-open | 未发现 |
| P2 | conformance `CONFORMANT + issues` 曾会被忽略；audited revision 只有格式校验 |
| P3 | 文档序列、root symlink 语义、/proc 范围、manifest 加固、Registry 内容指纹说明 |
| 修复 revision | `e799419488f67a3c31714e6b68ab7383cb874f59` |
| 修复验证 | job `3520333`，PASS；修复 diff 尚未独立复审 |

两个 P2 的修复为：`CONFORMANT` 且 `issues` 非空时返回 `RUNTIME_CONFORMANCE_ISSUES_REPORTED`；conformance 报告必须回传 `audited_code_revision` 并与 binding 相等，否则分别返回 `MISMATCH` 或 `UNAVAILABLE`。P3 修复包括文档门禁序列与历史结果区分、Rust/Python binding root 均拒绝 symlink 成分、/proc 检查范围成文、manifest 拒绝空 host triple 或缺失 Cargo.lock，以及 Registry 内容完整性由指纹 pinning 承担的说明。

剩余边界不变：活动策略尚未迁移显式 Architect effort；真实 Runtime、lease/session、conformance 与生产激活均未授权。

## 第二轮复审：修复 diff 绑定 `e799419`（2026-12-10）

| 项目 | 值 |
|---|---|
| 审查 code revision | `e799419488f67a3c31714e6b68ab7383cb874f59` |
| 审查时 docs HEAD | `786f061`（`src/`、`scripts/`、`tests/` 与 `e799419` 字节一致） |
| 上轮被审 revision | `13cb5db1a8293ffca02c32af66d91f53ef86bfaf` |
| 同轮 Slurm | job `3520333`，`COMPLETED / 0:0` |
| 结论 | `ACCEPT_WITH_LIMITATIONS`；无 P1，无当前可达 fail-open |
| 修复正确性 | 两个 P2 判定位置正确、阻断码不可被后续逻辑覆盖、`None` 组合全覆盖、新字段所有构造点已初始化 |
| 新增 P2-1 | manifest 守卫位于二进制发布与摘要打印之后，守卫失败会留下无 manifest 的「已验证」外观产物 |
| 新增 P2-2 | `deployed_runtime_path` 新增 canonical 强制，但要求未写入 binding 契约，且失败原因不可区分 |
| 新增 P3 | 格式校验被相等比较替代、新拒绝分支测试不足、`issues` 无界回显、字段名与契约不一致、契约未定义 audit revision 等 |

本轮 PASS 的适用范围与限制：

- 结论只绑定 `e799419` 的代码；`786f061` 及之后仅有文档增量，不能把结论扩展到后续代码 revision。
- 复审未执行构建或测试；11 unit + 18 CLI + 3 exit-code、34 项 Python、release 与隔离 smoke 的证据仍归属 job `3520333`，属未独立复现。
- 不覆盖真实 Runtime、lease/session、conformance 实现，不构成活动策略迁移或生产激活许可。
- `P2-1` / `P2-2` 与新增 P3 见「后续加固」；在修复并重新验证前，`e799419` 只能记为 `ACCEPT_WITH_LIMITATIONS`。

## 后续加固（第二轮复审遗留）

| 项 | 内容 | 状态 |
|---|---|---|
| P2-1 | 把 host triple / `Cargo.lock` 守卫上移到产物发布之前；摘要行只在 manifest 成功发布后打印 | 已在 `f4189a6` 修复，job `3550483` PASS |
| P2-2 | 在 binding 契约中写明 canonical 要求；为 binding root 失败提供可区分原因码 | 已在 `f4189a6` 修复，文档同步于 `R2_RUNTIME_INTERFACE_CONTRACT.md` §8 与 `V4.2_POLICY_ALIGNMENT.md` §2.4 |
| P3-1 | audited revision 交叉比较前先做格式校验 | 已在 `f4189a6` 修复 |
| P3-3 | 限制 `issues` 条数与单条长度 | 已在 `f4189a6` 修复，新增单元测试 |
| P3-6 | 把 `CONFORMANT ⇒ issues 为空` 加入机器可读 `guarantees` | 已在 `f4189a6` 修复 |
| P3-9 | 修正 `VALIDATION_EVIDENCE` 对 job `3520333` 增量的归因 | 已修正 |
| P3-11 | `R2_POLICY_ENFORCEMENT.md` 表头状态改为 `HARDENED_CONTRACT_ONLY` | 已修正 |

## 4A 设计文档复审（2026-12-10）

| 项目 | 值 |
|---|---|
| 审查对象 | 五份 R2-C 设计文档 + 路线图/状态/决策日志增量 |
| 审查代码基线 | `f4189a6`（仅对照，不评审代码） |
| 结论 | `AMEND_REQUIRED`（6 个 P1，无重新设计必要） |
| P1-1 | 错误码词表未冻结；10 个 AgyFlow 码与 3 个 Runtime 码缺定义 |
| P1-2 | 冻结文档被未复审改动，冻结 revision 与工作树不一致 |
| P1-3 | 指纹分帧三处矛盾；`profile_fingerprint` 用原始字节与「键序/描述无关」向量冲突 |
| P1-4 | 授权判定谓词未定义，可能只比较模型即放行 |
| P1-5 | 路径安全引用 `read_text` 的 `O_NOFOLLOW`，保护不到 `.agyflow` 中间分量 |
| P1-6 | 4A-1 的「无代码改动 + 复审绑定」在当前 HEAD 不成立（现已由 job `3550483` 绑定 `f4189a6`） |

处置（本修订）：

- 错误码统一到 `AGYFLOW_PROFILE_SCHEMA_SPEC.md` §8，Runtime 码单列 §8.2 并同步契约 §7.1。
- 指纹统一为「域前缀 + u64be 长度 + 规范化载荷」；`profile_fingerprint` 改为规范化内容哈希；原始字节只出现在 `sources[].sha256`。
- 冻结 `AUTHORIZED` 谓词（模型、回退序列、effort、agent 四项逐槽位相等），并声明执行参数不参与授权。
- 路径读取改为 dirfd 逐分量 `openat + O_NOFOLLOW`，新增 `.agyflow` 符号链接负例。
- effort 拆成模型 `default_effort` 与 Agent `effort_control`；`agy` 降为 `DECLARED`。
- 记录 `f4189a6` + job `3550483` 的验证绑定，替换过期的 `e799419` 叙述。

该修订后续经过四轮针对性只读复核，结论见下节。设计代码基线仍为 `f4189a6`，4A 全部改动只涉及 `docs/`。


## 4A 设计复审闭环（2026-12-14）

只读复审，未执行构建/测试，未访问 Runtime、生产配置或凭据。每一轮只绑定其所审 revision，结论不得跨 revision 转移。

| 轮次 | 审查 revision | 结论 | 主要缺口与处置 |
|---|---|---|---|
| 初始 | 五份文档初稿 | `AMEND_REQUIRED`（6 个 P1） | 错误码词表、指纹分帧、授权谓词、dirfd 路径、effort 语义、revision 绑定；修订见 `590a303` |
| 第二轮 | `edd9404` | `AMEND_REQUIRED`（2 个 FAIL-P2 + 4 个 P2） | 谓词 effort 对 R0/R7/R8 空转、M8 缺 `timeout_s`、`E` 自指、v2 码命名分层、通配码、全局配置 dirfd；修订见 `b73120c` |
| 第三轮 | `b73120c` | `AMEND_REQUIRED`（5 个 P2） | 等价断言过强、码优先级缺失、`WORKTREE` 前缀派生破例、负例逃生口、§7.3 表缺自指字段；修订见 `2d87d77` |
| 第四轮 | `2d87d77` | `AMEND_REQUIRED`（1 个 FAIL-P2 + 1 个 P2） | 全局配置负例名与「根符号链接接受」规则矛盾、重叠专用码无裁决；修订见 `c11ef7a` |
| 第五轮 | `c11ef7a` | **`ACCEPT_WITH_LIMITATIONS`** | 指定项全部闭合；3 个既有文档精度残留由复核方给出最小修复 |

**4A-1 结论：PASS，绑定 `c11ef7a`。** 允许进入 4A-2；不构成任何代码、配置、活动策略或 Runtime 放行。

第五轮限制项处置（均为复核方指定的纯文档增量，不改冻结语义，随 4A-2 前置文档提交落地）：

| 项 | 内容 | 状态 |
|---|---|---|
| P2-1 | `CFG-CFG-07` 失败码列补全局配置分支 `PROFILE_CONFIG_INVALID` | 已修 |
| P2-2 | 明确 v1 无模型级排除清单，`MODEL_EXCLUDED` 保留但不可达 | 已修 |
| P2-3 | 全局配置负例函数名改为 `symlinked_xdg_agyflow_dir_is_rejected`，避免与工作树 `.agyflow` 用例混淆 | 已修 |

复审限制：未复现任何构建或测试；4A 设计不改变运行时行为；代码证据仍归属 Slurm job `3550483`（`f4189a6`）。

## 4A-2 增量 1 复审（2026-12-14）

| 项目 | 值 |
|---|---|
| 审查对象 | `constraints/v4.2-constraints.toml`、`src/constraints.rs`、`src/policy.rs`（`matches_constraints` 接线）、`src/main.rs` |
| 审查 revision | `9ee2655`（= `183f8f8` + `9ee2655`；`72efd34` 为纯文档证据绑定，不计入） |
| 结论 | **`ACCEPT_WITH_LIMITATIONS`**（0 个 P1；2 个 P2；4 个 P3） |
| 验收 | 增量 1 可验收；允许在 `9ee2655` 之上继续增量 2 |

逐项结论（0 个 FAIL）：Schema §5 与 TOML 逐字节相同（44 行）；M1/M2/M4/M6/M8 语义与声明一致，M3/M5/M7/M9/M10 未被文档声称已实现；8 个结构体全部 `deny_unknown_fields`，所有错误路径 fail closed 且不回显未知键；指纹公式、域隔离、801 字节含末尾换行、摘要 `85f27d64…374d` 全部实测吻合；约束集失败必经 `policy.validation = FAIL`；正常路径 JSON/退出码/`gate`/`start`/`resume` 零变化；Slurm `3551031` 的 revision、21/18/3/34 计数、binary `30d32e06…c8bc`、manifest `7278943e…c9ea` 与两份状态文档一致，且未把测试通过写成独立复审通过。

| 项 | 内容 | 处置 |
|---|---|---|
| P2-1 | `matches_constraints` 只比 effort 与回退数量，不比 Controller CLI、回退 key 身份、reviewer 回退 key；交换两条 developer 回退可同时通过约束集与 `routing_valid` | 已在增量 2 修复：谓词补三项身份等式，并新增「内嵌契约与约束集身份一致」回归测试（`58c7a69`） |
| P2-2 | `require_non_empty` / `forbid_additional` 无强制点；Registry 删除整段 `excluded_providers` 仍 `validation = PASS` | 已在增量 2 修复：`models_valid` 要求清单非空，`tests/cli.rs` 新增删除清单即退出码 2 的负例（`58c7a69`，`b4a4c67` 区分「清单缺失」与「清单损坏」） |
| P3-1 | 约束集角色标签只校验形状，`role = "R9_ANYTHING"` 仍可加载 | 已在增量 2 修复：`check()` 把 5 组角色标签与常量逐项比对，并补 5 条负例 |
| P3-2 | `check()` 不校验 M8 上限值，`[60, 3600]` 结构合法 | 以「抬高上限必须同时改摘要」的负例固定（`DigestMismatch`）；执行参数钳制仍属 4A-3，未声称已强制 |
| P3-3 | 指纹公式只存在于 `DECISION_LOG`，未进入冻结 Schema §5 | 已纳入 Schema §5，并显式声明该摘要当前不参与对外指纹（M10 随 4A-3/4A-4） |
| P3-4 | 未知字段负例只覆盖最后一个表；无错误 `schema` 字符串用例 | 已参数化为顶表 + 7 个表 + `schema` 字符串共 9 个负例 |

复审边界：只读复审，未执行 `cargo`/测试/`sacct`，未读取生产策略、Runtime 或凭据；`COMPLETED / 0:0` 与 artifact 目录内容沿用文档已披露的 `UNVERIFIED` 状态。增量 2 的代码变更为 `58c7a69`，其验证证据与复审结论另行绑定，不得由本条转移。

## 4A-2 增量 2 复审（2026-12-14）

| 项目 | 值 |
|---|---|
| 审查对象 | `src/registry.rs`、`src/agents.rs`、`src/policy.rs`、`src/constraints.rs`、`tests/cli.rs` |
| 审查 revision | `58c7a69`，Slurm job `3551505` |
| 结论 | **`ACCEPT_WITH_LIMITATIONS`**（0 个 P1；2 个 P2；4 个 P3） |

逐项结论：`safe_model_id`/`has_provider`/`is_excluded` 搬迁与旧实现一致，`compatible` 的条件序列与原 `compatible_model` 等价且仅单向收紧；M1/M5/M6（存在性）/M7/M9 与 effort (a)/(b) 规则有真实强制点与可失败测试；`authorization_scope` 缺失不会静默通过；JSON 键、退出码与 `gate`/`start`/`resume` 形态未变，有效输入 `reasons = []`；Slurm `3551505` 的 revision、36/18/3/34、binary `9cd8fe97…cffa`、manifest `c45fd57b…b3ce` 自洽。

| 项 | 内容 | 处置 |
|---|---|---|
| P2-A | M3 的「回退 Agent 非 codex」只由 contract 数据 + `fallback.cli != reviewer.cli` 隐含；同时改两份内嵌文档即可让 reviewer=agy、fallback=codex 通过 | `b4a4c67`：约束集 `[reviewer]` 增 `agent`/`fallback_agent` 并强制二者不同，`reviewer_is_independent` 改为比对 Registry 模型 CLI 与 pin 值 |
| P2-B | 空白排除条目使清单「非空但零排除」，M6 语义整体失效 | `b4a4c67`：`registry::parse` 拒绝空段/超长条目；CLI 负例区分「清单缺失」（registry PASS、validation FAIL）与「清单损坏」（registry FAIL）。复审判定：只闭合纯空白形态，归一化不一致仍在，见下节 |
| P3-C | M6 测试只断言访问器，未覆盖闸门本身 | `b4a4c67`：抽出 `exclusion_source_is_usable` 并在 `models_valid` 消费，单测与 CLI 负例分别覆盖 |
| P3-D | P3-3 的 Schema §5 公式在被审提交中未落地 | `b4a4c67` 随约束集字节变更同步落地 §5 代码块、公式、域隔离与「当前不参与对外指纹」说明 |
| P3-E | 未知 CLI 由「任意非 codex 按默认 effort 放行」收紧为拒绝，未记录也无覆盖 | `b4a4c67`：新增 `unknown_agent_model` 用例，收紧写入本台账与验证记录 |
| P3-F | `require_non_empty` 是装饰字段 | `b4a4c67`：新增 `exclusions_must_be_non_empty()` 并由闸门消费 |

复审边界：只读，未执行 `cargo`/测试/`sacct`；`COMPLETED / 0:0` 与 artifact 沿用文档披露的 `UNVERIFIED` 状态。该结论不能转移给 `b4a4c67`。
\n
## 4A-2 增量 2 复审修复的复审（2026-12-14，`b4a4c67`）

| 项目 | 值 |
|---|---|
| 审查对象 | `constraints/v4.2-constraints.toml`、`src/constraints.rs`、`src/registry.rs`、`src/policy.rs`、`tests/cli.rs`、Schema §5 |
| 审查 revision | `b4a4c67`，Slurm job `3551575` |
| 结论 | **`ACCEPT_WITH_LIMITATIONS`**（0 个 P1；1 个残留 P2；4 个 P3） |

已闭合：P2-A 的「同时替换两份内嵌文档」路径被 Registry CLI 与 pin 值比对阻断（端到端 `validation = FAIL`）；P3-C 的 `exclusion_source_is_usable` 真被 `models_valid` 消费，CLI 负例能区分清单缺失与清单损坏；P3-E 的未知 CLI 用例只能由 `agents::lookup` 返回 `None` 通过；840 字节冻结代码块与 `948fcf23…ea13` 经独立重算吻合。

| 项 | 内容 | 处置 |
|---|---|---|
| P2 残留 | 校验侧 `trim`、匹配侧原样比较，`"*"`、`" cursor"`、双空格分隔、块标量尾换行、`"a/*/"`、零宽空格仍「解析成功但永不命中」，M6 仍 fail-open | `1d73ef0`：校验与匹配共用 `segments()`；每段须为内置 Agent 名、`safe_model_id` 或合法 `<provider>/*<suffix>`；表驱动负例覆盖 8 种形状，另有正例证明带空格的条目仍能命中 |
| P3-1 | `matches_constraints` 只比 Controller CLI，reviewer 身份只由 `compatible` 事后兜住；单侧对调内嵌合同仍使谓词为 true | `1d73ef0`：补 reviewer/fallback Agent 等式，并新增「对调两份内嵌 reviewer CLI 后 `matches_constraints` 与 `models_valid` 同时为 false」用例 |
| P3-4 | 两处 CLI 排除负例追加重复 `excluded_providers` 键，serde 在解析阶段即失败，断言只证明 `registry = FAIL` | `1d73ef0`：改为替换原条目，断言 `registry = PASS` + `validation = FAIL`；`fixture/*-free` 用例先断言未修改注册表通过 |
| P3-3 | `require_non_empty` 虽被读取，但 `check()` 固定其为 true，`false` 分支不可达 | `1d73ef0`：注释与 Schema §5 明确它是 `check()` 固定的不变量，不声称是可配置开关 |
| P3-5 | 未知 CLI 的收紧实际发生在 `58c7a69`，`b4a4c67` 仅补覆盖；记录只落在未提交台账 | 已在本节与验证记录中写清「收紧随 `58c7a69`，`b4a4c67` 补覆盖」 |

复审边界：只读，未执行 `cargo`/测试/`sacct`；`COMPLETED / 0:0` 与 artifact 沿用文档披露的 `UNVERIFIED` 状态。该结论绑定 `b4a4c67`，不得转移给 `1d73ef0`。

## 4A-2 末轮复审（2026-12-14，`1d73ef0`）

| 项目 | 值 |
|---|---|
| 审查 revision | `1d73ef0`，Slurm job `3551627` |
| 结论 | **`ACCEPT`**（0 个 P1/P2；4 个 P3） |

闭合项：校验与匹配共用 `segments()` 归一化，`"*"`、`" cursor"`、双空格、块标量尾换行、`"a/*/"`、零宽空格、`"cursor/**"`、`"/*"` 全部被拒，且无过度排除；`matches_constraints` 的 reviewer 身份等式生效；两处 CLI 排除负例改为替换条目后真正证明清单被消费；候选注册表四条排除项静态判定全部通过；840 字节与 `948fcf23…ea13` 独立重算吻合。

| 项 | 内容 | 处置 |
|---|---|---|
| P3-1 | Schema §5 与代码注释声称非空清单「必然命中」，但候选注册表就有 `grok`/`pi`/`omo`/`opencode-go`/`opencode/*-free` 等零命中条目 | `d882056`：改为「存在且可寻址」，并写明 M6 不保证覆盖全部应排除 Provider |
| P3-2 | `models_valid` 对「对调内嵌 reviewer CLI」的拒绝来自 `compatible` 而非 pin；CLI suffix 用例缺 `assert_ne!` | `d882056`：注释写明拒绝层，补防呆断言 |
| P3-3 | Provider 文法拒绝 `.`，与匹配侧字符串比较不一致；分段无长度上限 | `d882056`：接受 `.` 并复用 96 字节上限，新增点号 Provider 正例 |
| P3-4 | 两条由 `check()` 保证的恒真断言 | `d882056`：注释标明其固定字面值，保留断言 |

复审边界：只读，未执行 `cargo`/测试/`sacct`；artifact 内容沿用文档披露的 `UNVERIFIED` 状态。结论绑定 `1d73ef0`，不得转移给 `d882056`。

## 4A-2 收尾复审（2026-12-14，`d882056`）

| 项目 | 值 |
|---|---|
| 审查 revision | `d882056`，Slurm job `3551652` |
| 结论 | **`ACCEPT`**（0 个 P1/P2；1 个措辞 P3） |

闭合项：Provider 文法接受 `.` 且 provider/suffix 复用 96 字节上限，`"*"`/`"a/*/"`/`"/*"`/`"cursor/**"`/零宽仍被拒，`"deepseek.ai/*"` 可解析且可命中；注释与 Schema §5 不再声称「必然命中」；reviewer 身份用例注释区分 pin 层与 `compatible` 层；CLI suffix 负例补 `assert_ne!`；冻结摘要与 840 字节不变；41/18/3/34 与 artifact 摘要自洽。

| 项 | 内容 | 处置 |
|---|---|---|
| P3-1 | 把「校验器能力边界」写成「M6 要求本身」，与架构文档的 M6 内容覆盖要求并读会误解 | `c97b047`：Schema §5 改为「校验器只保证存在且可寻址，内容覆盖由清单数据与审查保证，M6 要求不因此缩减」，代码注释示例改为「当前无对应模型的名字」 |

**4A-2 关闭记录**：代码与契约面（M1/M3/M5/M6/M7/M9 的强制点、`registry`/`validation` 汇总、JSON 键、退出码、`gate`/`start`/`resume` 形态、冻结摘要）全部就位且有可失败用例。已知边界随 4A-2 关闭保留：M6 的清单内容覆盖由数据与审查保证、生产注册表条目 `UNVERIFIED`、M3 模型家族分离与 M8/M10 待 4A-3/4A-4。关闭绑定 `c97b047`（Slurm `3551672`）。

## 4A-3.1 复审（2026-12-14，`901fcf7`/`c9c9277`）

| 项目 | 值 |
|---|---|
| 审查 revision | `901fcf7`（代码）+ `c9c9277`（文档），Slurm job `3551742` |
| 结论 | **`AMEND_REQUIRED`**（1 个 P1；5 个 P2；9 个 P3） |

P1：无 `--profile` 时 `config validate` 不读任何文件却输出 `PASS`/退出 0，且与契约 §6 对退出 0 的定义矛盾。P2：编码缺陷被误报为路径缺陷（且声称覆盖的 §6.2/CFG-CFG-06 测试不存在）；信封与 §7 的差异未显式声明；回退上限/参数范围/槽位表仍以字面量重复声明；证据表遗漏 `3551732` 且两处退出码写成 `0:0`/`1:0`（实为 `101:0`）；矩阵声称的大小/符号链接/上限码覆盖缺乏可失败用例。P3 涉及回退成员错误路径、`document` 占位、名称文法用例、规范化失败 fail-open、缺失根路径、`PROFILE_NAME_INVALID` 语义、覆盖选项说明、证据措辞与 §7.3「按声明」。

独立复算：两份 fixture 的 `P` 长度 1877 / 1430，指纹 `f51ca976…c1e9` / `ac337320…9e6e`，重排头部键不变、保留 `description` 即变；域前缀与长度分帧与 §7.1 一致。

## 4A-3.1 复审修复复核（2026-12-14，`a1bb2ae`/`644228f`）

| 项目 | 值 |
|---|---|
| 审查 revision | `a1bb2ae`（代码）+ `644228f`（文档），Slurm job `3551785` |
| 结论 | **`ACCEPT_WITH_LIMITATIONS`**（0 个 FAIL/P1；1 个 P2；7 个 P3） |

前轮 P1-1 与 P2-1…P2-5 均判定 CLOSED（P2-3 为「效果闭合」：上限与范围已取自内嵌约束集，槽位表仍为字面量但有交叉校验）。剩余 P2 为 `3551717` 的 revision 少写一位（记录的对象不存在）。P3：无 `--profile` 的「不读取任何文件」在进程级不准确；R8 上限无用例；非普通文件用例用目录，删除 `is_file` 守卫仍会通过；槽位交叉校验无测试且 `constraints` 路径未定义；槽位表仍是字面量；`document`/ENOENT/回退路径缺断言；`parse_with` 对未验证约束可能索引越界。

## 4A-3.1 复审收尾（2026-12-14，`608ec6b`）

| 项目 | 值 |
|---|---|
| 审查 revision | `608ec6b`，Slurm job `3551919` |
| 结论 | 确定性一致性检查通过（P2-A 与全部 P3 已闭合；仅文档/测试强度调整，无安全、授权、指纹或 Runtime 契约实质变更，故不另起独立复审） |

处置：`3551717` revision 更正为 `8a59c9c5f0c1ab5715d895bd3d4e8b0c27c0feef`；`slot_names` 改为 `Option`（开发者槽位不足返回 `None`，不再索引）；新增约束表分歧、回退成员类型错误路径、`document` 路径、缺失 XDG 根四个用例；非普通文件改用 FIFO；R8 单条回退上限补第二条负例；文档改为「与内嵌约束集交叉校验」并说明 `constraints` 为内部一致性路径、无 `--profile` 只跳过 Profile 文件。

**4A-3.1 关闭记录**：Profile 文档层（严格 TOML、关闭字段集、64 KiB/UTF-8/BOM、逐分量 `NOFOLLOW`、脱敏、§7.1 规范化指纹、`STRUCTURE` 阶段）就位且有可失败用例；57 单元 / 26 CLI / 3 exit-code / 34 Python 全绿。关闭绑定 `608ec6b`（Slurm `3551919`）。

## 4A-3.2 独立复审（2026-12-14，`c7635ca`/`77aca4a`）

| 项目 | 值 |
|---|---|
| 审查 revision | `c7635ca`（代码）+ `77aca4a`（文档），Slurm job `3551965` |
| 结论 | **`ACCEPT_WITH_LIMITATIONS`**（0 个 FAIL/P1；4 个 P2；7 个 P3） |

独立验证：谓词 (a)–(d) 逐项与 `ROUTING.yaml` 一致；`E` 的域/长度分帧/键序可复算；`Model.provider` 缺失不推断；所有 15 个权威 Registry 模型均有 `provider`；`gate`/`start`/`resume` 行为未变。

P2：provenance 对未声明的 `effort`/`fallbacks` 误记 `PROFILE`；`PolicyRef` 仅凭字段即可构造，未验证策略；未注册模型字符串进入 `effective.roles[].model` 与 `fingerprint_input`，违反 CLI §9；矩阵 §12.1/§13 声称的文件与向量不存在，`CFG-FB-06`/`CFG-LIM-08` 覆盖未落地。P3：`E` 字段集与 null/物化规则在三份文档间不一致；`canonical` fail-open 为空串；`load` 文档注释错位；违规排序与「阶段 → 槽位 → 字段」不符；文档仍称授权未实现且 `policy.rs` 行号漂移；死代码豁免掩盖不可达分支；`policy = PASS` 不保证 `provider` 可解析。

## 4A-3.2 复审修复（2026-12-14，`709eb1b`）

| 项目 | 值 |
|---|---|
| 审查 revision | `709eb1b`（代码，`4ef1c03` + 传播修复）+ 文档未另起提交，Slurm job `3552182` |
| 结论 | 待复核（修复涉及授权入口与脱敏，需独立确认） |

处置：provenance 改按声明判定；`PolicyRef::new` 拒绝未通过验证的策略；未注册模型替换为 `[REDACTED_MODEL]`；`resolve` 返回 `Result`；违规按阶段排序；`E` 字段表与 null/物化规则写入 Schema §7；矩阵计划名与向量标为未落地并把 `CFG-FB-06`/`CFG-LIM-08` 绑定到真实测试；`policy = PASS` 不保证可解析的边界写明；行号引用改为函数名。

## 4A-3.2 第二轮复审（2026-12-14，`709eb1b`/`d49ce4c`）

| 项目 | 值 |
|---|---|
| 审查 revision | `709eb1b`（代码）+ `d49ce4c`（文档），Slurm job `3552182` |
| 结论 | **`ACCEPT_WITH_LIMITATIONS`**（0 个 FAIL/P1；3 个 P2 + 8 个 P3） |

已确认关闭：P2-1 provenance 只在声明时记 `PROFILE` 且断言可失败；P2-2 `PolicyRef` 私有字段 + 验证门槛；P2-3 未注册模型键脱敏；P3-1 `E` 字段集/可空/物化规则三处一致；P3-2 `resolve` 传播序列化错误；P3-3 文档注释回位；P3-5 行号引用改函数名；P3-6 死代码豁免写明防御分支；P3-7 `policy = PASS` 不保证可解析的边界。

新发现 P2：`resolve` 单独接收 `baseline`，调用方可传入与已验证策略不一致的 baseline（授权证明不结构化）；§14 仍称「全绿；§12.1 逐行可追溯」，而 §12.1 是计划名。
新发现 P3：`agent`/`provider` 仍原样输出用户文本；能力与回退的排序阶段与 Schema §6 步骤顺序相反；Architecture 仍列 `UNVERIFIED` 且把 `provenance` 画在 `effective` 内；`SerialisationError` 无 `Display`；脱敏/`PolicyRef`/排除/不安全标识符/升级用测试强度不足；`[REDACTED_MODEL]` 可能与未来 Registry 键冲突；DEVELOPMENT_STATE 与矩阵仍停在 `c7635ca`。

## 4A-3.2 第二轮复审修复（2026-12-14，`a7d49dd`）

| 项目 | 值 |
|---|---|
| 审查 revision | `a7d49dd`（`f345801` + 三个编译/断言修复），Slurm job `3552319` |
| 结论 | 待复核（改动再次触及授权入口、脱敏与 Registry 解析） |

处置：`resolve` 自行派生 baseline；`PolicyRef::new` 追加非空版本与小写十六进制；`SerialisationError` 实现 `Display`/`Error`；agent/provider 按 Registry 与内置表脱敏；能力先于回退排序；Registry 模型键改为闭合文法；§12.1 改为「计划名 / 实际测试」双列并标注 `DESIGNED`；Architecture/Schema 统一 authorization 取值与 provenance 信封位置；补齐 provenance、`PolicyRef`、脱敏、排除、不安全标识符、升级、Profile 省略与键文法测试。失败作业 `3552270`（模块路径）、`3552287`（借用）、`3552306`（断言期望）如实保留。

## 4A-3.2 第三轮复审（2026-12-14，`a7d49dd`/`e0d307b`）

| 项目 | 值 |
|---|---|
| 审查 revision | `a7d49dd`（代码）+ `e0d307b`（文档），Slurm job `3552319` |
| 结论 | **`AMEND_REQUIRED`**（2 个 P2 + 6 个 P3） |

关闭：baseline 注入（P2-A）、agent/provider 脱敏、能力/回退排序、Architecture/Schema 的 authorization 与 provenance、`SerialisationError`、`[REDACTED_MODEL]` 冲突。

P2：`Policy` 字段仍是 `pub`，任何同 crate 模块都能构造 `validation = "PASS"` 的策略并通过 `PolicyRef::new`，模块文档的保证未被类型强制；§14 仍称第三列逐行可追溯，但 `CFG-FB-04/05`、`CFG-EFFORT-01..04`、`CFG-EFFORT-07`、`CFG-CAP-03`、`CFG-MODEL-05`、`CFG-CFG-06/07/11` 的映射并未覆盖对应规则。
P3：`[REDACTED_PROVIDER]` 无文法保证；CLI 信封示例把 `fingerprint` 画进 `effective`；ROADMAP 与术语表仍停在旧 revision；回退模型脱敏、空 baseline、权威键接受等测试缺口；序列化错误丢弃违规项；`PolicyRef` 接受纯空白版本。

## 4A-3.2 第三轮复审修复（2026-12-14，`964fafa`）

| 项目 | 值 |
|---|---|
| 审查 revision | `964fafa`（`9113912` + `9f60d3c` + `026960b` + `964fafa`），Slurm job `3552534` |
| 结论 | 待复核（再次触及授权入口与 Registry 解析） |

处置：`Policy` 增加仅由 `inspect` 设置的私有标记，`PolicyRef::new` 要求该标记，测试夹具移入 `policy` 的 `#[cfg(test)]` 构造器；Provider 采用闭合文法；`PolicyRef` 拒绝首尾空白版本；补齐回退 eligible、回退标识符、Architect/Reviewer/Scientist 强制 effort、`DECLARED` 能力、原始 `model_id`、回退脱敏与空 baseline 测试；§12.1 第三列重新生成；CLI 信封说明补齐；ROADMAP 与术语表更新。失败作业 `3552459`（未使用导入）、`3552467`（夹具前缀/共用模型）、`3552513`（行尾限定）如实保留。

## 4A-3.2 第四轮复审（2026-12-14，`964fafa`/`b25a7db`）

| 项目 | 值 |
|---|---|
| 审查 revision | `964fafa`（代码）+ `b25a7db`（文档），Slurm job `3552534` |
| 结论 | **`AMEND_REQUIRED`**（1 个 P2 + 2 个 P3 + 6 处覆盖映射残留） |

关闭：`Policy` 字面量/`Default`/反序列化构造路径、`PolicyRef` 各拒绝分支、Registry Provider 文法、矩阵计划/实际双列的主映射。
P2：`Policy` 的 `version`/`fingerprint`/`validation` 仍是 `pub`，同 crate 模块可先 `inspect` 一个失败策略再改写为 `PASS`，`PolicyRef::new` 仍会接受；`was_inspected` 对任何可取到的值恒真。
P3：CLI 信封仍把 `fingerprint`/`fingerprint_input` 嵌在 `effective` 内，与 Architecture/resolver 不一致；矩阵术语表仍写 `a7d49dd`；EFFORT-05/06/09、CAP-04、MODEL-05、LIM-04/05、CFG-11 的映射未断言对应规则。

## 4A-3.2 第四轮复审修复（2026-12-14，`b8b0387`）

| 项目 | 值 |
|---|---|
| 审查 revision | `b8b0387`（`ecb67fd` + `b8b0387`），Slurm job `3552725` |
| 结论 | 待复核（授权入口字段可见性变更） |

处置：`Policy` 决策字段改为私有并只读访问，`inspect` 为唯一生产构造器，测试构造器移入 `#[cfg(test)]`；Registry 拒绝 `EFFORT_UNVERIFIED` 的已声明支持；新增 E1 与 `PolicyRef` 拒绝分支测试；§12.1 的六处映射改写并注明全局上界/码可见性；CLI 信封改为 `effective` = `E`，自指字段与 `provenance` 留信封层。失败作业 `3552721`（`gate` 直接读私有 `roles`）如实保留。

## 4A-3.2 第五轮复核（2026-12-14，`b8b0387`/`d7eb6be`）

| 项目 | 值 |
|---|---|
| 审查 revision | `b8b0387`（代码）+ `d7eb6be`（文档），Slurm job `3552725` |
| 结论 | **`ACCEPT_WITH_LIMITATIONS`（4A-3.2 关闭；0 个 P1/P2）** |

关闭：第四轮 P2-1（`Policy` 决策字段私有 + `inspect` 唯一构造器，failed → PASS 改写无法再构造 `PolicyRef`）与 P2-2（MODEL-05/EFFORT-05/06/09/CAP-04/LIM-04/05/CFG-11 六处映射）。独立验证：JSON 键集不变；`runtime` 不在 `PolicyRef` 证明内；权威 Registry 15 项全部通过 `EFFORT_UNVERIFIED` 守卫；CLI 信封 `effective` 成员集与 `effective::Effective` 一致；`3552725` 摘要与文件一致。

P3（随 4A-3.3）：`DEVELOPMENT_STATE` 的轮次摘要仍停在第三轮；CFG-FB-01 未引用角色级回退上限测试；CFG-EFFORT-06 引用的是 Registry 结构守卫而非 resolver 码；CFG-CAP-04 未在 resolver 层断言 `tool_permissions`；信封顶层 `profile`/`policy`/`constraints`/`authorization` 摘要未说明；`runtime` 的 crate 可见性应在注释中明确不属 `inspect` 证明。

## 4A-3.3 首轮复审（2026-12-14，`fd359b8`/`0c7e090`）

| 项目 | 值 |
|---|---|
| 审查 revision | `fd359b8`（代码）+ `0c7e090`（文档），Slurm job `3552986` |
| 结论 | **`ACCEPT_WITH_LIMITATIONS`（0 个 P1；2 个 P2 + 11 个 P3）** |

关闭：信封 `effective` = `E`、自指字段在信封层、指纹复算、脱敏路径、list 的 `NOFOLLOW` 与逐条失败隔离、`gate`/`policy` 回归、矩阵 `IMPLEMENTED` 行均有实际测试。
P2：`config explain` 对未授权 Profile 返回 0（与 `validate`/`show` 的 2 不一致，逐字段查询可被误读为整体通过）；`models list --role` 在过滤后才标注 `MODEL_ID_UNSAFE`，不安全标识符被过滤成空列表。
P3：explain 子树报 `BUILTIN`、未知字段信封保留 `AUTHORIZED`、`profiles list` 对未来错误变体失败开放、list 缺 `sources`/`policy`/`constraints`、`agents list` 把未知 CLI 探成 Codex、`profile` 的 `null` 键被省略且无测试、契约 §8.1/§8.6/§8.7/§2/§3.2/§7 与实现不符、证据台账把 `3552881` 当作失败作业且漏记 `3552963`、`roles list` 无表-约束集守卫。

## 4A-3.3 首轮复审修复（2026-12-14，`c389e9c`）

| 项目 | 值 |
|---|---|
| 审查 revision | `c389e9c`（`5b6d775` + `856706c` + `c389e9c`），Slurm job `3553254` |
| 结论 | 待复核 |

处置：explain 改用与 `validate`/`show` 相同的授权退出谓词，并把 `state`/`validation`/`authorization` 一起置失败；`safe_model_id` 移到 `--role` 过滤之前；`profiles list` 枚举错误一律失败关闭并补 GLOBAL `sources` 与 policy/constraints 摘要；`roles list` 复用 `profile::load` 的表-约束集守卫；`agents list` 的未知 CLI 只报 `AGENT_UNREGISTERED` 不再探 Codex；契约与 Schema 的触发范围、结构失败键集、`pending`、路径形状、覆盖列同步。失败作业 `3553212`（未使用绑定）、`3553225`（explain fixture 名称）如实保留。

## 4A-3.3 第二轮复审（2026-12-14，`c389e9c`）

| 项目 | 值 |
|---|---|
| 审查 revision | `c389e9c`，Slurm job `3553254` |
| 结论 | **`ACCEPT_WITH_LIMITATIONS`（0 个 P1；1 个新 P2）** |

关闭：首轮两个 P2（explain 三条路径的退出码、`--role` 下的 `MODEL_ID_UNSAFE`）与 9 个 P3；`lookup_path` 的数字下标与对象键回退、`profiles list`/`roles list`/`agents list` 的新守卫均确认。
新 P2：只接受标量把带 provenance 的 `required_capabilities`/`fallbacks` 也判为 `CONFIG_FIELD_UNKNOWN`，与 Architecture §4.7「每个生效字段可逐字段复现」冲突；空回退数组没有索引绕行。
P3：`CONFIG_FIELD_UNKNOWN` 的 Schema 触发文本未随契约更新、P3-2 修复未被断言、证据台账落后一个 revision 且 `3552963` 的 manifest 摘要误记为 artifact id、§7 路径枚举仍缺文档层、§8.6 缺 `RESOLVE` 失败态的 `pending`、`AGENT_UNREGISTERED` 路径过粗、文本模式数组打印描述不符。

## 4A-3.3 第二轮复审修复（2026-12-14，`5984036`）

| 项目 | 值 |
|---|---|
| 审查 revision | `5984036`（`88bcafb` + `5984036`），Slurm job `3553349` |
| 结论 | 待复核 |

处置：explain 只拒绝对象子树，标量与数组叶子（含空回退数组）返回其已脱敏的值；新增 `roles.R2_ARCHITECT.required_capabilities` 与 `roles.R0_CONTROLLER.fallbacks` 断言；未知字段测试断言 `validation = FAIL`/`authorization = NOT_AUTHORIZED`；Schema §8 与契约同步数组叶子规则、文档层路径、`RESOLVE` 阶段 `pending`、文本模式数组输出；`AGENT_UNREGISTERED` 路径改为 `agents.<cli>`；证据台账补 `3553254`/`3553349`、失败中间作业并更正 `3552963` 的 manifest 摘要。失败作业 `3553329`（数组测试选了未声明 capabilities 的槽位）如实保留。
