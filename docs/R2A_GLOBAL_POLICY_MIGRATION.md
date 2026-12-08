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
| 候选指纹 | `f20f8487b78498ad244cf5ba9d01715b4beecf873483287043f21f9c2bec67e7` |
| Runtime 活动租约 | `0` |
| Runtime 非终态任务 | `0` |
| `oma_runtime.py` 进程 | 未运行 |
| 其它活动进程 | 1 个 `agy` TUI 和若干 fastBact Slurm 作业；迁移未触碰它们 |

## 2. 迁移门禁

迁移脚本为 [`scripts/migrate_policy_v42.sh`](../scripts/migrate_policy_v42.sh)，只替换四个策略文档，不执行 Runtime 代码。

`plan` 门禁：

1. 候选包四文件存在，均为普通文件，不是符号链接。
2. `agy-collab policy --policy-dir <candidate> --json` 返回 `version = 4.2`、`validation = PASS`、64 位指纹。
3. 活动策略目录存在，四个活动文件均为普通文件，不是符号链接。
4. Runtime 数据库只读查询：使用 `mode=ro&immutable=1`，活动租约数为 0，非终态任务数为 0。若存在非空 `-wal`（说明有活动写入者或未应用帧），直接 fail closed，不打开数据库。
5. `oma_runtime.py` 未运行。

`apply --confirm` 门禁：

1. 重新执行 `plan` 全部门禁。
2. 使用 `flock` 防止并发迁移。
3. 将现行四个文件复制到 `backup-v40-<UTC>/`，逐文件校验 SHA-256。
4. 将候选文件复制到 `~/.local/state/agy-collab/deploy-v42-<UTC>/`，并在 staging 中更新 `activated_at_local`、加入 `migrated_from: "V4.0"`。
5. 对 staging 运行 `agy-collab policy --policy-dir <stage> --json`，要求 `4.2 / PASS`。
6. 每个文件写入同目录临时文件，`chmod 0644` 后 `rename` 原子替换。
7. 迁移后再次校验 `version = 4.2`、`validation = PASS`、指纹等于 staging 指纹。
8. 任一步失败自动从备份回滚。

## 3. 迁移结果

| 项目 | 值 |
|---|---|
| 备份目录 | `~/.config/ai-collaboration-v4/backup-v40-20261208T055601Z/` |
| 迁移清单 | `backup-v40-20261208T055601Z/MANIFEST.json` |
| Staging 目录 | `~/.local/state/agy-collab/deploy-v42-20261208T055601Z/` |
| 活动版本 | `4.2` |
| 活动校验 | `PASS` |
| 活动指纹 | `7c11d3dfc0a47a83c98ebbdad0f8be4c90919bb346b992cf6a74731999c11b41` |
| Runtime 绑定 | `PASS` |
| AgyCollab revision | `242f16c267005a75c0be4b61c40033eeb00f8d64` |

已部署文件哈希：

| 文件 | SHA-256 |
|---|---|
| `POLICY_V4.md` | `f4f64562caf7ccace550a89359d64b024ed518e2f11e90dad64285a4dd93af10` |
| `ROUTING.yaml` | `604334c9fb7b342b4d2ed86d3ca7ac1c2dce4ea1284d6e1df827787fd57490c8` |
| `MODEL_REGISTRY.yaml` | `5ab003bb279165107bc08659f7b7298f9bce17f6a7db6f7fde8ca8c38641bc53` |
| `RUNTIME_BINDING.yaml` | `10e23e92c9aa20b724f9509ed98ad00a436556bc969fabe50ca17c31cda5a39d` |

`RUNTIME_BINDING.yaml` 与候选文件的差异仅在于迁移元数据：`activated_at_local` 更新为 `2026-12-08T13:56:01+08:00`，并加入 `migrated_from: "V4.0"`。因此部署指纹 `7c11d3...` 与候选指纹 `f20f84...` 不同。

## 4. 回滚验证

在临时副本上执行了完整 `apply -> rollback`：

1. 将备份中的 V4.0 四文件复制到 `/tmp/opencode/policy-migration-test/`。
2. `AI_COLLAB_POLICY_DIR=<temp> scripts/migrate_policy_v42.sh apply --confirm` 成功迁移到 V4.2。
3. `rollback` 成功恢复 V4.0，校验结果：
   - `version = 4.0`
   - `validation = FAIL`
   - `fingerprint = 9fe98b972cafd45abf0c4ef6fffd2257814dbc293736bdd5a048a7455c85e251`
   - `runtime.binding = PASS`

生产回滚命令：

```bash
scripts/migrate_policy_v42.sh rollback \
  --backup ~/.config/ai-collaboration-v4/backup-v40-20261208T055601Z
```

## 5. 只读检查的副作用控制

迁移前的 Runtime 活动检查最初使用 `mode=ro` 打开 WAL 数据库，SQLite 在该目录下创建了 0 字节 `oma.db-wal` 和 32 KB `oma.db-shm`。数据库文件本身的大小与 mtime 未变，但该行为不符合“无副作用”要求。已采取以下修正：

- 删除该次检查产生的 0 字节 `-wal` 和 `-shm`；删除前确认没有 OMA 进程持有数据库。
- 后续检查改用 `file:...?mode=ro&immutable=1`，验证不会创建边车文件。
- 若检测到非空 `-wal`，脚本直接 fail closed，不打开数据库。
- 修正后再次运行 `plan`，`oma.db` 大小仍为 466,944 字节，mtime 仍为 `2026-12-01 03:17:34`，目录下无 `-wal`/`-shm`。

## 6. 迁移后仍未闭合的阻断

全局活动策略现在是唯一的 V4.2 数据配置，但 Runtime 执行层没有修改：

- `src/oma/routes.py` 的 R3/R4 仍是 GLM-5.3，回退仍是 Antigravity Claude。
- `registry/models.json` 仍是 2026-11-22 的旧语义。
- `oma_runtime.py` 租约标签仍写 `glm-5.3`。
- 两级 Developer fallback、项目级只读状态、原子所有权与会话绑定仍未实现。

因此 `agy-collab gate --json` 在真实环境返回 `DENY`，阻断项为：

```text
RUNTIME_PROJECT_UNVERIFIED
RUNTIME_OWNERSHIP_UNVERIFIED
RUNTIME_SESSION_UNVERIFIED
RUNTIME_CONFORMANCE_UNVERIFIED
```

在 Runtime 按 [R2 Runtime 接口契约](R2_RUNTIME_INTERFACE_CONTRACT.md) 提供只读状态与原子交接，并完成执行层对齐之前，不得启动真实 Controller 或 Worker。策略文件统一不等于运行时授权。
