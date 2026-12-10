# R2-A 全局策略 V4.2 迁移记录

日期：2026-12-08（Asia/Shanghai）。授权开关：`POLICY_UNIFICATION_MODE: unify_global_to_v4_2`。Runtime 修改范围：`OMA_RUNTIME_SCOPE: adapter_and_contract_only`，即只升级策略数据配置，不修改 OMA 源码、数据库、租约或运行中任务。

## 1. 迁移前状态

| 项目 | 值 |
|---|---|
| 活动策略目录 | `~/.config/ai-collaboration-v4/` |
| 活动策略版本 | `4.0` |
| 活动策略校验 | `FAIL` |
| 活动策略指纹 | `9fe98b972cafd45abf0c4ef6fffd2257814dbc293736bdd5a048a7455c85e251` |
| 候选包 | `policy/v4.2-candidate/` |
| 候选版本 | `4.2` |
| 候选校验 | `PASS` |
| 首次迁移时候选指纹 | `f20f8487b78498ad244cf5ba9d01715b4beecf873483287043f21f9c2bec67e7` |
| Runtime 活动租约 | `0` |
| Runtime 非终态任务 | `0` |
| `oma_runtime.py` 进程 | 未运行 |
| 其它活动进程 | 1 个 `agy` TUI 和若干 fastBact Slurm 作业；迁移未触碰它们 |

## 2. 迁移门禁

迁移实现为 [`scripts/policy_migration.py`](../scripts/policy_migration.py)，入口为 [`scripts/migrate_policy_v42.sh`](../scripts/migrate_policy_v42.sh)。脚本只替换四个策略文档，不执行 Runtime 代码。

AgyFlow rename 后，`plan`、`apply`、`rollback` 与 `verify` 都要求显式设置
`AGYFLOW_BIN` 为 Slurm 日志中的 job-specific verified artifact，并设置
`AGYFLOW_BIN_SHA256` 为同一作业 `published_verified_sha256` 行的值。两者
必须来自同一 Slurm 作业；旧变量 `AGYCOLLAB_BIN` 与
`AGYCOLLAB_BIN_SHA256` 仅作为兼容别名。不会再默认选择可能过期的
`target/release/agyflow`。

`plan` 门禁：

1. 活动目录、候选目录、状态目录、CLI 二进制均为绝对规范路径，目录不是符号链接。
2. 候选包四文件与活动四文件均为普通文件，不是符号链接。
3. `agyflow policy --policy-dir <candidate> --json` 返回 `version = 4.2`、`validation = PASS`、64 位指纹。迁移 wrapper 不做 PATH 查找：默认只接受 `/usr/bin/python3` 或 `/usr/local/bin/python3`；其他环境必须显式设置绝对路径 `AGYFLOW_PYTHON`。
4. Runtime 数据库只读查询使用 `mode=ro&immutable=1`，SQLite URI 由 `Path.as_uri()` 转义。只有以下条件全部满足才返回 `OK`：
   - binding 路径为绝对规范目录；
   - 数据库存在且不是符号链接；
   - `-wal` 不存在或为 0 字节；
   - 查询成功，活动租约数为 0，非终态任务数为 0。
5. `BINDING_INVALID`、`DB_MISSING`、`WAL_ACTIVE`、`DB_ERROR` 任一出现都阻断迁移。
6. 进程检查直接扫描 `/proc/*/cmdline` 中的 `oma_runtime.py`，返回 `RUNNING`、`NOT_RUNNING` 或 `UNKNOWN`；只有 `NOT_RUNNING` 允许继续。该扫描只覆盖迁移执行节点，且只能看见当前 UID 有权限读取 cmdline 的进程；跨节点或 `hidepid` 环境下的 `NOT_RUNNING` 不构成全主机静默证明。数据库租约、任务和 WAL 检查仍是主防线，OMA writer TOCTOU 仍为独立限制。

`apply --confirm` 门禁：

1. 获取 `mkdir` 互斥锁 `~/.local/state/agy-collab/policy-migration.lock.d`；apply 与 rollback 共用同一把锁。锁已存在时 fail closed。
2. 若存在 `policy-migration-recovery.json` 且状态为 `IN_PROGRESS` 或 `ROLLBACK_IN_PROGRESS`，拒绝继续并给出回滚命令。
3. 重新执行 `plan` 全部门禁。
4. 使用 `mkdtemp` 创建独占备份与 staging 目录，权限 0700。
5. 通过 `O_NOFOLLOW` 目录文件描述符复制现行四文件到备份，逐文件校验 SHA-256。
6. 通过 `O_NOFOLLOW` 读取候选文件，在 staging 中更新 `activated_at_local`、加入 `migrated_from`，再校验 staging 的 `4.2 / PASS`。
7. 在第一次替换前写入 `MANIFEST.json`（`state = IN_PROGRESS`）；在最终活动检查通过后、第一次替换前写入 `IN_PROGRESS` recovery marker。清单包含 before/target 文件哈希、binding 状态、脚本 SHA-256、revision 和回滚命令。
8. 安装前再次检查 Runtime 活动；非 `OK 0 0` 或进程非 `NOT_RUNNING` 时，不替换任何活动文件，并把清单标记为 `ABORTED`。该检查是只读快照加进程名检查，无法与 OMA 写入者形成互斥锁；从最后检查到四次 rename 之间仍存在写入者启动的窗口，标记为 `UNVERIFIED` 限制。
9. 使用 `O_DIRECTORY|O_NOFOLLOW` 打开活动目录，通过 `O_EXCL|O_NOFOLLOW` 临时文件和同目录 `rename` 原子替换四个文件。
10. 安装后校验活动策略 `4.2 / PASS`、`runtime.binding = PASS` 与目标指纹；任一步失败尝试自动从备份回滚。
11. 成功后把清单更新为 `state = COMPLETE`，删除 recovery marker。

`rollback --backup DIR` 门禁：

1. 获取同一把迁移锁。
2. 必须提供 `MANIFEST.json`。
3. **在覆盖任何活动文件之前**，检查 recovery marker 是否属于所选备份；若存在但指向其他备份，立即失败且不修改活动文件。
4. 逐文件比较备份内容与 `before.files` 中的 SHA-256；任一不匹配立即失败。
5. 重新检查 Runtime 静默；非静默立即失败，不写 marker、不修改活动文件。
6. 写入 `ROLLBACK_IN_PROGRESS` marker。
7. 通过同样的文件描述符方式恢复四文件。
8. 恢复后校验 `before.version`、`before.validation`、`before.fingerprint`；旧备份没有 `binding` 字段时跳过 binding 比较，新备份同时校验 binding。
9. 成功后把清单标记为 `ROLLED_BACK`，仅当 marker 指向同一备份时清理。

脚本不提供 `--force` 覆盖安全门禁。

## 3. 迁移执行历史

### 3.1 第一次迁移：V4.0 → V4.2

- 时间：`2026-12-08T05:56:01Z`。
- 备份：`~/.config/ai-collaboration-v4/backup-v40-20261208T055601Z/`。
- 清单：同目录 `MANIFEST.json`。
- AgyCollab revision：`242f16c267005a75c0be4b61c40033eeb00f8d64`。
- 迁移后指纹：`7c11d3dfc0a47a83c98ebbdad0f8be4c90919bb346b992cf6a74731999c11b41`。
- 说明：首次迁移使用的脚本当时尚未纳入 Git，随后才提交；首次迁移脚本的精确字节为 `UNVERIFIED`。

### 3.2 修正性迁移：绑定说明

第一次迁移后发现 `RUNTIME_BINDING.yaml` 的 `operational_limitations` 仍写着 “candidate binding; deployment requires separate authorization”，在已部署状态下是错误陈述。

- 时间：`2026-12-08T06:01:11Z`。
- 备份：`~/.config/ai-collaboration-v4/backup-v42-20261208T060111Z/`。
- 清单：同目录 `MANIFEST.json`。
- AgyCollab revision：`2ec33b514b13dc2cfd2e38eff071eb0227e41bbb`。
- 迁移后指纹：`5c7ec2bc1b309d2583a2741a0c70b9b0034a38af9902e7bd3c9755b88d506e99`。

### 3.3 加固性迁移：移除候选状态行与加固脚本

独立审查发现活动 `POLICY_V4.md` 仍写着 `Status: CANDIDATE_NOT_DEPLOYED`，且迁移脚本存在原子性与 TOCTOU 问题。修正候选策略与脚本后重新迁移：

- 时间：`2026-12-08T06:29:44Z`。
- 备份：`~/.config/ai-collaboration-v4/backup-v42-akg0agwv/`。
- 清单：同目录 `MANIFEST.json`，`state = COMPLETE`。
- AgyCollab revision：`aa02d02e039700e99571917c4203960860c62f7b`。
- 实际执行的迁移脚本 SHA-256：`9a03fdcef553e8dce5ac9f747c2f0c1b00e244c50fa6a27078f6e24927902e2c`。
- 随后仅调整回滚提示输出，最终 `policy_migration.py` SHA-256 为 `16ccce256585c36c501067a4ff0b20e60614ec65a4fc012f136be17f7ea7b465`。
- 最终活动指纹：`16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2`。

## 4. 最终活动状态

| 项目 | 值 |
|---|---|
| 活动版本 | `4.2` |
| 活动校验 | `PASS` |
| 活动指纹 | `16b73f3e042328521db1844ec2195179995bae6e987ecdba4aa78dc8b39847e2` |
| Runtime 绑定 | `PASS` |
| 当前候选指纹 | repository candidate；含未部署的 `R2_ARCHITECT effort: high` 加固 |

活动部署尚未迁移该新增 routing 字段。使用硬化学法校验时，活动包会在 `Authoritative role mapping...conflicts with V4.2` 上 `FAIL`。这是预期的 fail-closed 迁移前状态；不得未经授权直接更新活动策略。

最终活动文件哈希：

| 文件 | SHA-256 |
|---|---|
| `POLICY_V4.md` | `3c62e9e84fb980d45a012ee33f7dbadd99b3872b6364604b1ed06f215a3ef617` |
| `ROUTING.yaml` | `604334c9fb7b342b4d2ed86d3ca7ac1c2dce4ea1284d6e1df827787fd57490c8` |
| `MODEL_REGISTRY.yaml` | `5ab003bb279165107bc08659f7b7298f9bce17f6a7db6f7fde8ca8c38641bc53` |
| `RUNTIME_BINDING.yaml` | `52e13f1e1ad1416b1677b14ec3e8ad6fa79f94c445567c8f8aec947681e536db` |

`RUNTIME_BINDING.yaml` 与候选文件的差异：`activated_at_local` 更新为 `2026-12-08T14:29:43+08:00`，加入 `migrated_from: "V4.2"`。因此部署指纹 `16b73f3e...` 与候选指纹 `12196272...` 不同。

## 5. 回滚

回滚到最初 V4.0：

```bash
AGYFLOW_BIN="/absolute/path/from/verified_binary_for_AGYFLOW_BIN" \
AGYFLOW_BIN_SHA256="<published_verified_sha256>" \
  scripts/migrate_policy_v42.sh rollback \
  --backup ~/.config/ai-collaboration-v4/backup-v40-20261208T055601Z
```

回滚到绑定说明修正前的 V4.2（指纹 `7c11d3...`）：

```bash
AGYFLOW_BIN="/absolute/path/from/verified_binary_for_AGYFLOW_BIN" \
AGYFLOW_BIN_SHA256="<published_verified_sha256>" \
  scripts/migrate_policy_v42.sh rollback \
  --backup ~/.config/ai-collaboration-v4/backup-v42-20261208T060111Z
```

回滚到加固前的 V4.2（指纹 `5c7ec2...`）：

```bash
AGYFLOW_BIN="/absolute/path/from/verified_binary_for_AGYFLOW_BIN" \
AGYFLOW_BIN_SHA256="<published_verified_sha256>" \
  scripts/migrate_policy_v42.sh rollback \
  --backup ~/.config/ai-collaboration-v4/backup-v42-akg0agwv
```

回滚必须显式指定 `--backup`。脚本会先校验备份哈希，再写 `ROLLBACK_IN_PROGRESS` marker，最后覆盖活动文件。旧备份没有 `binding` 字段时按 version/validation/fingerprint 校验；新备份同时校验 binding。apply 会拒绝 `IN_PROGRESS` 与 `ROLLBACK_IN_PROGRESS` 两种 recovery marker。manifest、marker 与锁 owner 写入使用目录描述符。

## 6. 只读检查的副作用控制

早期 Runtime 活动检查使用 `mode=ro` 打开 WAL 数据库，SQLite 在 `state/` 下创建了 0 字节 `oma.db-wal` 和 32 KB `oma.db-shm`。数据库文件本身的大小与 mtime 未变，但该行为不符合“无副作用”要求。已修正：

- 删除早期检查产生的 0 字节 `-wal` 和 `-shm`；删除前确认没有 OMA 进程持有数据库。
- 后续检查改用 `mode=ro&immutable=1`，SQLite URI 由 `Path.as_uri()` 转义。
- 非空 `-wal`、缺失 binding、缺失数据库、SQLite 错误都 fail closed。
- 加固后再次运行 `plan`，`oma.db` 大小仍为 466,944 字节，mtime 仍为 `2026-12-01 03:17:34`，目录下无 `-wal`/`-shm`。

## 7. 迁移后仍未闭合的阻断

全局活动策略现在是唯一的 V4.2 数据配置，但 Runtime 执行层没有修改：

- `src/oma/routes.py` 的 R3/R4 仍是 GLM-5.3，回退仍是 Antigravity Claude。
- `registry/models.json` 仍是 2026-11-22 的旧语义。
- `oma_runtime.py` 租约标签仍写 `glm-5.3`。
- 两级 Developer fallback、项目级只读状态、原子所有权与会话绑定仍未实现。

因此硬化学法下的 `agyflow gate --json` 在真实环境返回 `DENY`。除以下 Runtime 契约阻断外，若活动策略尚未迁移显式 Architect effort，则还会有策略校验阻断：

```text
RUNTIME_PROJECT_UNVERIFIED
RUNTIME_OWNERSHIP_UNVERIFIED
RUNTIME_SESSION_UNVERIFIED
RUNTIME_CONFORMANCE_UNVERIFIED
RUNTIME_COMPATIBILITY_UNVERIFIED
RUNTIME_CONTRACT_UNIMPLEMENTED
```

在 Runtime 按 [R2 Runtime 接口契约](R2_RUNTIME_INTERFACE_CONTRACT.md) 提供只读状态与原子交接，并完成执行层对齐之前，不得启动真实 Controller 或 Worker。策略文件统一不等于运行时授权。
