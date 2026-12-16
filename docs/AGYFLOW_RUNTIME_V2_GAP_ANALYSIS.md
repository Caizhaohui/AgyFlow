# AgyFlow Runtime v2 Gap Analysis

状态：`RUNTIME_V2_IMPLEMENTATION_READY_FOR_APPROVAL`（差距分析 + 最小补丁计划完成；实施仍 BLOCKED，需授权）
基线：`ffbf8d0`（Phase 5.1 Adapter 已接线）；输入契约：`docs/AGYFLOW_AUTHORIZATION_RECORD_SPEC.md` §9/§9.1、`docs/R2_RUNTIME_INTERFACE_CONTRACT.md` §7.1、`docs/AGYFLOW_PROFILE_SCHEMA_SPEC.md` §8.2。

## 1. Runtime v2 消费字段清单与现状

| 字段 | AgyFlow 侧产出（已冻结/已验证） | OMA Runtime v2 现状 | 差距 |
|---|---|---|---|
| Policy fingerprint | 四文档长度定界 SHA-256，`Policy::inspect`/`PolicyRef` | 部署 V4.0 无指纹概念；Track B 候选已含对齐元数据 | v2 请求/响应字段 + 校验逻辑 |
| Profile fingerprint | `agyflow/profile/v1` 域分隔哈希（`profile::fingerprint`） | 无 | 同上 |
| Constraints fingerprint | `948fcf23…` 冻结嵌入 | 无 | 同上 |
| Effective Configuration fingerprint | `F(E_rec, A_req)` 归一化指纹（记录翻转不触发优先级 1） | 无 | 新增响应字段 `effective_config_fingerprint` + 比对 |
| Project identity | git common dir 规范路径 SHA-256 | V4.0 lease/任务表无 `project_id` 列 | schema 列扩展 + 请求绑定 |
| Worktree identity | `agy-collab/worktree/v1` 域分隔哈希（原始字节） | 无 | 新增响应字段 `worktree` + 比对 |
| Authorization record | 目录全量校验、七码优先级、单记录信封 `id`+`sha256` | 无 | 事务内全记录集重检（§9.1）+ 唯一 reason 映射 |

## 2. Runtime 独立验证责任（v2 必须自带，不得信任 AgyFlow 回显）

1. 在派发事务内取**单次一致快照**：记录目录锚点锁 + 全部 `*.toml`/`revoked.toml` 原始字节 SHA-256（`G_snap`/`G_now` 快照代规则，授权记录规范 §9.1.1）。
2. 完整记录集重检：结构/重复 id/重叠/多贡献歧义/撤销/有效期/项目与 worktree 绑定，**即使信封无 `authorization_record`**（基线 Profile 也必须复核全局门）。
3. 唯一贡献记录重算：`contributors ≤ 1`；信封 `id`/`sha256` 与重算结果逐项相等；省略/多带/替换即失败。
4. 生命周期与撤销：`t ≥ not_before − 60s` 且 `t < expires_at + 60s`；撤销不可复用；删除记录不产生 `REVOKED`。
5. 指纹防掩盖：`request.effective_config_fingerprint ≠ F(E_rec, A_req)` → 优先级 1 `EFFECTIVE_CONFIG_MISMATCH`；仅 worktree 绑定不一致 → 优先级 2 `WORKTREE_CONFIG_MISMATCH`；其余全部 → 优先级 3 `ROUTE_UNAUTHORIZED`。同一失败恰好一个 reason。
6. 派发事务同步边界：目录同步锁贯穿至提交；有效变动回滚重试，安全失败唯一 `ROUTE_UNAUTHORIZED`（§9.1.1 已冻结的分类，Runtime 侧照抄）。

## 3. 最小补丁计划（OMA 侧，按优先级）

| # | 补丁 | 触及 | 不触及 |
|---|---|---|---|
| P1 | `contract` 端点补齐 v2 响应字段：`effective_config_fingerprint`、`worktree`，reason 追加三个 v2 码；复用 Track B `abc0c1f` 骨架（重新 proviso 恢复或从已接受 diff 重建） | `oma_cli.py`/`src/oma/contract.py`（新增） | db schema、dispatch |
| P2 | 派发事务内嵌只读快照校验器：输入（请求指纹集 + 记录目录锚点）→ 单 reason 判定；纯函数 + 黄金向量（复用 AUTH-GV-6 期望 JSON，Runtime 侧独立实现判定器） | 新模块 `src/oma/route_authorize.py` | 现有 worker/executor |
| P3 | `dispatch` 入口接入 P2 判定器：任何失败在**派发前**拒绝并输出唯一 reason；不改变任务状态机 | `dispatch.py` 一个调用点 | quota/budget 逻辑 |
| P4 | AUTH-GV-6 跨语言验证：AgyFlow Python 判据（`tests/test_authorization_golden.py` 判定核心）与 Runtime P2 判定器对同一夹具集逐项比对（含 Runtime v2 BLOCKED→unblocked 翻转） | tests | — |

明确不做：第二套 Controller/Policy Engine/Quota Manager/Task Scheduler；AgyFlow 直接读 Runtime DB；信任 AgyFlow 回显替代 Runtime 自检。

## 4. AUTH-GV-6 跨语言验证要求（现状 → 目标）

- 现状：GV6 在 AgyFlow 侧双实现（Rust+Python）比对 `EFFECTIVE_CONFIG_MISMATCH`（记录字节变更）与 `ROUTE_UNAUTHORIZED`（基线重叠/重复注入）的完整有序诊断；Runtime v2 部分**显式 BLOCKED**（`expected.json` `status=BLOCKED`）。
- 目标：P2 判定器对同一 `gv6-toctou-runtime-v2` 夹具（records_initial/overlap/duplicate/changed、请求指纹集、worktree 绑定）输出与 `expected.json` 唯一 reason 逐一相等；新增“信封 sha256 替换”“省略贡献记录”“优先级 2 仅 worktree 不匹配”三组子向量。

## 5. 授权边界

本分析未修改任何 OMA/Runtime 文件；P1–P4 全部位于 OMA 隔离候选范围，需 `AGYFLOW_RUNTIME_AUTHORIZATION_REQUEST.md` 批准后实施。AgyFlow 侧无改动。
