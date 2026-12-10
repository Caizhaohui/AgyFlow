# CLI Compatibility Matrix

只读复核日期：2026-12-08。命令均使用本机安装版，未启动模型会话或执行推理。更完整的能力和官方文档出处见 [R0 CLI 审计](R0_AUDIT_AND_ARCHITECTURE.md#cli-能力与官方文档)。

| 验证面 | 本机证据 | 状态与未验证项 |
|---|---|---|
| Antigravity 版本 | `agy changelog` 首项为 `1.5.26`；`agy --help` 未提供明确版本 flag | changelog 不是二进制版本证明，精确版本 UNVERIFIED |
| Antigravity CLI | `agy --help` 显示 `--model`、`--effort`、`--agent`、`--conversation` / `--resume`、`--continue` 和 print JSON/stream-json | argv 能力可见；Controller 的真实选择、effort 应用和 session 所有权未验证 |
| Antigravity 模型目录 | `agy models` 列出 Hydrogen、Neon、Carbon 和 Claude 型号 | 目录可见不代表授权、配额、可用性或实际调用 |
| Antigravity 插件 | `agy plugin list --json` 返回 `[]`；本地 `agy plugin validate --strict --json ./native-plugin` 退出 0，仅报告 generic icon note | 静态 manifest 校验 PASS；发现范围、运行时权限和 hook 拦截未验证 |
| OpenCode | `opencode --version` 为 `v2.4.5`；`opencode run --help` 显示 model、agent、session 和 JSON format 参数 | 静态 CLI 元数据证据；代码审计基线为 `v2.4.4`，因此当前 `v2.4.5` 在 `doctor` 中显示 `UNVERIFIED`。配额、模型 variant 的实际应用和 session 绑定未验证 |
| Codex | `codex --version` 为 `0.172.0`；`codex debug models --bundled` 列出 Sol/Astra；`codex exec review --help` 可用 | 本地 CLI 元数据 PASS；远程可用性、订阅额度和当前会话身份未验证 |
| 原生恢复 | 三个 CLI 均显示会话引用或 resume 入口 | Runtime project/worktree/revision/lease 绑定未验证 |

所有“PASS”仅代表本机静态命令证据。没有执行模型推理、真实启动、权限绕过或插件安装。路径、版本和完整边界记录在 [R0 审计](R0_AUDIT_AND_ARCHITECTURE.md)。
