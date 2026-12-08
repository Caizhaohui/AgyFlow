# CLI Compatibility Matrix

按本机顶层帮助决定探针。更细的能力与模型目录证据集中在 [R0 CLI 矩阵](R0_AUDIT_AND_ARCHITECTURE.md#cli-能力与官方文档)。

| 验证面 | 可复核命令 | 未验证 |
|---|---|---|
| Antigravity 元数据 | `agy --help`（stderr）、`agy changelog`（stdout） | 精确二进制版本、Controller agent 实际选取、规则实际生效 |
| OpenCode 元数据 | `opencode --version`、`opencode run --help` | 当前配额、真实模型 variant 应用或调用 |
| Codex 元数据 | `codex --version`、`codex debug models --bundled` | 远程目录、订阅对当前模型的服务状态 |
| 插件 | `agy plugin validate --strict --json ./native-plugin` | 用户或工作区发现、运行及权限拦截 |
| 恢复 | 各 CLI 帮助中的原生会话引用 | Runtime 会话归属及 Git revision 绑定 |
