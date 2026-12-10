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

### AgyFlow 验证器加固复审（多轮）

rename 完成后的验证器加固由逐轮只读复审驱动，全部发现均已修复并由后续 Slurm 作业复验。主要轮次与结论：

| 轮次 | 审查者 | 范围 | 结论 | 修复要点 |
|---|---|---|---|---|
| 1–6 | Codex CLI（GPT-6.2-Sol，`sandbox_mode=read-only`） | `2d3adc4` → 各轮 HEAD | `AMEND_REQUIRED`（P2/P3） | Cargo 缓存与 registry 隔离、verified artifact 持久化与命名 mirror、迁移 staging root、tool 目录与可执行目标校验、Python 解释器早期校验、工具链优先级与二进制校验 |
| 7–9 | Codex CLI（只读） | 后续 HEAD | `AMEND_REQUIRED`（P2） | crates.io protocol 判定、测试 fixture 隔离、shell 启动钩子与 `GIT_COMMON_DIR` 清理、sparse checkout 源的词法映射、fsmonitor/clean filter 预检移除、loader 路径校验与传递 |
| 10–11 | Codex CLI（只读） | 后续 HEAD | `AMEND_REQUIRED`（P2） | snapshot 直接从 Git blob 物化（绕过 `export-ignore`/`export-subst`）、工具链探测固定于 snapshot、快照 vendor 目录 symlink 拒绝、Cargo target 分层优先级、迁移锁测试隔离、host triple 探测时机 |
| 12 | 独立只读会话（DeepSeek V4 Pro，`opencode run`，无写权限指令） | `dfca42e` 之前一代（`35f068d`） | `AMEND_REQUIRED`（2 × P2） | 已验证二进制执行环境清理（`LD_PRELOAD`/`LD_LIBRARY_PATH` 等）、快照物化与完整性校验 Git 调用的配置隔离 |
| 13 | 同一独立只读会话 | `dfca42e` | `PASS`（0 P1、0 P2；3 × P3 一致性建议） | 确认上轮两项修复正确；P3 建议随后采纳并形成 `81b7d97` |

修复后的代码 revision `81b7d9731b7926604160500b58e7713d0f5ddd5b` 由 Slurm 作业 `3518435` 完成完整验证（Rust 11 单元 + 18 CLI + 2 exit-code，Python 30 项，`COMPLETED / 0:0`）。独立只读会话的 `PASS` 结论（0 P1 / 0 P2）针对 revision `dfca42e`；其 3 项 P3 一致性建议随后采纳并形成 `81b7d97`，该修订未再单独复审，只做了 Slurm 验证。Codex 账户额度在后续复审时耗尽，因此文档 revision 也尚待一次最终只读复审。

审查边界保持与历史记录一致：只读复审不运行生产 Runtime、不执行模型推理、不修改生产策略；其结论仅覆盖被审查的 revision 与所读 diff，不能替代 Runtime conformance 或生产授权。
