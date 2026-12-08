# Runtime Inventory

| 位置 | 应核对的工件 |
|---|---|
| `~/.config/ai-collaboration-v4` | `POLICY_V4.md`、`ROUTING.yaml`、`MODEL_REGISTRY.yaml`、`RUNTIME_BINDING.yaml`、`PERMISSIONS.yaml`、`QUOTA_POLICY.yaml` |
| `~/.local/share/ai-routing/oma-v4-runtime` | `scripts/oma_cli.py`、`scripts/oma_runtime.py`、`src/oma/`、`registry/models.json`、`tests/`、`state/` |
| `~/.local/share/ai-routing` | `quota_manager.py`、`claude_budget_manager.py`、`cli_adapters.py`、active deployment/staged release 目录 |
| `~/.local/state/ai-routing` | quota、Claude/DeepSeek budget 文件和锁。仅核对路径及部分元数据 |

全局 Registry YAML 与 Runtime 附带的 JSON Registry 属于不同 schema。后者为 `oma.model-registry` v1，旧 `CONTROLLER` 角色仍包含 OpenCode GLM。R1 通过全局绑定解析 YAML，并将 Runtime 有效路由标为 UNVERIFIED。详细输入、并发和失败语义见 [Reuse Matrix](R0_AUDIT_AND_ARCHITECTURE.md#runtime-reuse-matrix)。
