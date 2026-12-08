# 开发决策

| 决策 | 依据 |
|---|---|
| 在正式路径新建仓库 | 规格给出 `AgyCollab/`；已提供的 `06_AgyCollab/` 为空 |
| R0 门禁允许 R1，只启用检查路径 | 已看到权威配置和源码，旧主机部署与目标路由冲突 |
| Runtime 位置验证和运行状态分别报告 | `oma_cli.py status` 未提供项目范围的无写输出，lease 也没有 project_id |
| 策略 YAML 原样读取 | 权威 Registry 已存在；Rust 只保存逻辑验收规则 |
| 本地项目身份以 canonical 路径为依据 | 用户指定 common-dir 共享身份；工作树目录单独写入元数据 |
| 使用 rustix 封装 Unix 文件与进程边界 | 描述符相对读取与原子 no-clobber 发布；独立探针进程组只清理本次子进程 |
| CLI 探针使用临时 HOME | 实测 OpenCode 即使执行版本查询也尝试创建日志目录 |
| 仅交付插件清单 | 静态本机验证可复核，专用 Agent 和实际权限链仍待证明 |
| 本地提交采用项目身份 | 主机未配置可用的 Git 作者身份，使用 `AgyCollab Development <agycollab@localhost>` |
| V4.2 候选包不覆盖全局配置 | 先做只读结构校验与差异报告，部署需用户单独授权 |
| DeepSeek Flash 仅作为 Developer fallback 2 | 目标 V4.2 明确授权；候选 Registry 删除笼统 `deepseek/*` 排除，改为显式排除其它 DeepSeek 模型 |
| 非 V4.2 模型设为 disabled | 避免未授权角色被意外选择；保留条目便于审计与迁移 |
| Registry 由脚本从权威文件派生 | 减少手抄漂移；候选文件记录源 SHA-256 与生成日期 |
| Runtime 执行层只提交补丁规范 | 现行 Dispatch 仍为 V4.0 语义；修改生产 Runtime 需单独授权 |
| 新增只读 `--policy-dir` 覆盖 | 允许在不改动全局 V4.0 配置的情况下校验候选包；相对路径直接拒绝 |
| 全局策略统一为 V4.2 | 用户明确授权 `unify_global_to_v4_2`；迁移前备份四文件，原子替换，失败自动回滚 |
| 数据文件移除 `candidate_status` | 部署后该字段会变成错误陈述；候选状态保留在 README 与迁移文档 |
| R2 仅做 adapter 与契约 | 用户明确选择 `adapter_and_contract_only`；不修改 OMA 源码、数据库、租约或运行中任务 |
| 生产默认适配器 fail closed | `UnavailableRuntime` 全部返回 `UNVERIFIED`，不打开 Runtime 数据库，不猜测项目状态 |
| Mock 适配层仅用于测试 | 证明 `ALLOW` 正向路径可达，不暴露为生产绕过开关 |
| 门禁角色来自活动 Routing | 未知或 V4.0 遗留角色返回 `ROLE_UNKNOWN` / `ROLE_NOT_AUTHORIZED` |
| 策略统一不等于派发授权 | Runtime 执行层未对齐时 `gate` 保持 `DENY`，`start` / `resume` 保持 `BLOCKED` |
