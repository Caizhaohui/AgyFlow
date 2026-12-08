# AgyCollab R2 独立审查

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
