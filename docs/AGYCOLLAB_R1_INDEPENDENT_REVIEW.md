# R1 独立审查

**PASS，范围为隔离的 R1 实现。** 独立 Codex 会话 `independent_r1` 使用 GPT-6.2 Sol HIGH，审查 revision `63335c121822d5e0df423358cd57498487a26250`。审查读取了已提交的源码和 Slurm 作业 3503701 的记录，未修改实现。

首次审查对 `303388bc753357ef219f38de6bd5c3528f248b3b` 判定 FAIL，提出 Git PATH、探针使用真实 HOME 及残留进程、元数据路径竞态、代码围栏内的策略声明和文档链接五项问题。

复审确认 Git 从固定安装路径解析，探针使用临时 HOME 并在回收子进程前清理自己的组，项目元数据通过目录描述符相对访问并禁止 symlink。围栏中的策略样例会被拒绝，验证文档可从 README 打开。审查引用了准确 revision 的 17 项通过测试和 release 构建。最终报告提交只更新审查与验证文档。

生产仍为 BLOCKED。活动路由冲突、项目级只读状态与原子所有权、会话绑定、专用 Agent 和强制权限证据仍待解决。独立审查结论适用于此次 R1 实现 revision。

## AgyFlow rename 分支审查

上述 `PASS` 绑定 revision `63335c121822d5e0df423358cd57498487a26250`，不覆盖后续 rename、Clap help/version exit-code 修正及其文档。

### 首轮 Codex 审查

| 项目 | 值 |
|---|---|
| Reviewer | Codex CLI 0.172.0，GPT-6.2-Sol |
| Review session | `01a25530-3469-7dd3-b470-0cb32575ce7a` |
| Compared range | `2d3adc4bcd0263998c0fe1c2338bc892961c7a7a` → `1bfaf09ad07bf009ac90a58da26327986361610b` |
| 结论 | `AMEND_REQUIRED`，2 项 P2、1 项 P3 |
| 输出 SHA-256 | `1a831306dfe6dd13acc928daf2ab7db1aa294f8b9ab309e788a22551f6787fa0` |

发现及修正：

1. Slurm smoke 在提交目录使用真实 HOME/XDG。脚本现使用 `TemporaryDirectory` 和隔离 policy/Runtime fixture。
2. rename 后只寻找 `.agyflow` 元数据。现在只读识别 `.agycollab`，显式 `init` 会原子发布到新目录并保留 `[validation]`。
3. 旧 XDG 配置测试没有证明 fallback 生效。现在使用无效旧 schema 验证读取，并验证新配置优先级和旧文件未变化。

审查器启动时报告其沙箱为 `danger-full-access`。它没有修改 tracked files；首轮报告作为 findings 已保存，其额外验证使用临时 fixture。Follow-up 将使用显式 read-only 配置。当前 revision `b83fd6f5b07b4974cedeaff98f479d132299ee22` 的复审状态仍为 `REVIEW_PENDING`。

### 第二轮 Codex 只读审查

| 项目 | 值 |
|---|---|
| Reviewer | Codex CLI 0.172.0，GPT-6.2-Sol |
| Review session | `01a2553e-8539-73f2-afca-d3dad0f8699e` |
| Compared range | `2d3adc4bcd0263998c0fe1c2338bc892961c7a7a` → `9fb09a5` |
| 沙箱 | `read-only`；审查未运行测试 |
| 结论 | `AMEND_REQUIRED`，2 项 P2、1 项 P3 |
| 输出 SHA-256 | `58cf8e92b9f957f0feba624af27d2b678eb04c37685de0a52d9661ac6f7a3e5f` |

发现及修正：

1. Slurm 临时目录可能位于其他 Git 工作树内。Smoke 项目现在创建独立 Git repository，防止向父工作树解析。
2. TOML 重新序列化可能使有效旧文件超过读取大小限制。迁移现在发布已解析校验过的原始 UTF-8 文本，回归测试断言内容完全一致。
3. 临时路径可能通过 symlink alias 访问。脚本在生成 policy、Runtime 和项目路径前先 canonicalize fixture 根目录。

以上修正由 Slurm job `3505395` 在干净 revision `173ee0d081dab5bf4680d8db967e8fea1a8dc0ad` 验证。最终只读复审状态为 `REVIEW_PENDING`。

### AgyFlow Slurm/provenance follow-up

后续只读审查继续覆盖 rename 分支及验证 harness。修复包括：launch/Git sentinel 与实际写入位置对齐（`706cd30`）；只在 fixture 环境隔离 Git system/global config，且所有 Rust linked-worktree fixture Git 命令共用空 template 与 hooks 目录（`2559049`、`7d42f79`）；尊重 Cargo 配置的 target root，并对 release build 使用 job-private target tree、在退出时清理，仅保留 smoke-tested artifact（`a22866c`、`52f7b52`、`c001b84`、`bb5116b`、`ea2b1ab`）。

Codex 只读审查 `ea2b1ab97b9e1365a4fc966a114d8b489474390a` 时提出一项 P2：迁移说明需明确从 Slurm 日志取得 per-job artifact 并通过 `AGYFLOW_BIN` 显式选择。安装说明和迁移报告已补充该边界。作业 `3507629` 在该 code revision 上通过完整 Slurm 验证；最终文档 revision 的独立复审仍待执行。
