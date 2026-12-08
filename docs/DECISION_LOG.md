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
