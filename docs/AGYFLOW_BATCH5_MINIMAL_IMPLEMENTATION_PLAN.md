# AgyFlow Batch 5 Minimal Implementation Plan

状态：计划（实施项已获授权部分 = Phase 5.1，已完成；其余需授权）
冻结原则：不整体重构 Runtime；不创建第二套 Controller / Policy Engine / Quota Manager / Task Scheduler；复用 OMA 既有 quota、budget、dispatch、persistent task-state、recovery。

## 1. 范围与来源

| 阶段 | 交付 | 状态 |
|---|---|---|
| 5.1 Real Rust Adapter | `DeployedRuntime` + gate 接线 + Slurm 验证 | **已完成并验证**（`ffbf8d0`/`3563355`，见 REAL_RUNTIME_ADAPTER 验证报告） |
| 5.2 Runtime v2 Contract | 差距分析 + 最小补丁 P1–P4 | 计划完成（GAP_ANALYSIS），实施需授权 |
| 5.3 V4.2 Alignment | 逐项对比 + 最小对齐方案 | 本文档 §3 |
| 5.4 Profile-aware Routing | 生效链路方案 | 独立文档 PROFILE_AWARE_ROUTING_PLAN |

## 2. Phase 5.1 剩余收尾（无授权缺口）

- 无代码剩余。运维注意：现部署 V4.0 对每次 gate 探测返回 usage/退出 2（无副作用）；OMA `contract` 端点激活属 OMA 侧授权。

## 3. Phase 5.3 — OMA V4.0 → V4.2 逐项对齐（最小方案）

对比基线：部署 binding `ed80582…`/audit `5492a60…`（V4.0，`ACTIVE_MIGRATION_PENDING`）vs 仓库候选 V4.2（`AGYFLOW_RUNTIME_CONFIGURATION_COMPATIBILITY.md`、`V4.2_POLICY_ALIGNMENT.md`、`V4.2_RUNTIME_CONFORMANCE_GAP.md` 已审计的差距集合）。逐项：

| 维度 | V4.0 现状 | V4.2 目标 | 最小对齐动作 | 落点 |
|---|---|---|---|---|
| Role mapping | 硬编码 controller/worker 二元 | 六角色 ROUTING.yaml（M1/M3/M7 形状冻结） | Runtime 读取已部署的 ROUTING.yaml 并在 route 决策时校验角色存在性 | routes/decision 一个读点 |
| Coding Agent mapping | worker CLI 固定 | Agent 注册表（agy/opencode/codex）+ 能力下限 | Registry models.json 已存在；扩展 agent 能力表读取 | registry 读点 |
| Provider/Model mapping | models.json 平铺 | authorization_scope + 排除 + ID 安全（M5/M6） | 复用 AgyFlow 已验证谓词的 Runtime 移植（纯函数） | route_authorize.py |
| Reasoning effort | 无 | 强制 effort + supported/default + effort_control（E1–E3） | dispatch 参数透传 + 校验 | dispatch.py |
| Complexity routing | 无 | R3/R4 复杂度分派 | 任务元数据字段 + 查表 | task schema 追加列 |
| Ordered fallback chain | failover.py 存在 | 恰好两级、顺序即优先级（M4） | failover 输入改为 ROUTING fallback 序列 | failover.py 参数化 |
| Registry authorization | 无 | M5 scope 断言 | route_authorize.py 内 | 同 P2 |
| Worker-first | V4.0 已有 worker 派发 | 保持 | 无改动（对齐即确认） | — |
| Quota/budget | p11/pilot 脚本 + db | 保持 OMA 所有权 | 无改动（AgyFlow 不碰） | — |
| Persistent task-state/recovery | db.py + recovery 已有 | 保持 | 无改动 | — |
| Independent review | 流程性 | Reviewer 角色经 ROUTING 固化（M3） | role map 覆盖 | routes 读点 |
| Slurm validation | pytest 已有 | AgyFlow 同标准（fmt/Clippy/test 全绿 + 隔离 fixture） | 复用 submit_slurm_verify.sh 模式 | 测试 |

实施顺序 = GAP_ANALYSIS P1→P4 先行（授权前置），再按上表逐行合并进同一候选分支；每行一个隔离 commit + 对应 pytest；V4.2 活动迁移（active migration）单独立项，不在本计划内。

## 4. 里程碑与验收

1. M5-1：contract 端点 v2 字段 + 判定器（P1/P2）——AUTH-GV-6 扩展向量全绿。
2. M5-2：dispatch 接入判定器（P3）——拒绝路径用例 + 无副作用证明。
3. M5-3：对齐表逐行落地——每行 pytest + 既有测试零回归。
4. M5-4：AgyFlow `gate` 在 contract-compliant 部署上首次观察到 `negotiated_version=1`（仍 DENY：写能力未授权）。

全部在隔离候选分支 + Slurm 验证；生产部署/迁移、生产 dispatch 仍需独立授权。
