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
