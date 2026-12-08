# Antigravity-Centric Multi-Agent Continuous Development Policy (V4.2)

## Independent Review
- Reviewers must use an independent session.
- Reviewers must not have participated in implementation.
- Review evidence must bind to the Git revision.
- Material changes require review of the new Git revision.

- **Policy ID**: `ANTIGRAVITY_MULTI_AGENT_V42`
- **Operating Mode**: `DELEGATION_FIRST_STRICT_V42`
- **Controller Policy**: `STRICT_ANTIGRAVITY_CONTROLLER`
- **Status**: `CANDIDATE_NOT_DEPLOYED`
- **Authority**: Universal orchestration policy. A project's own `CONTRACT.md` or `HANDOFF.md` governs that project's scientific contracts, frozen baselines, datasets, and acceptance thresholds.

## 1. Single Controller Governance
- **Antigravity (`agy`)** with **Gemini Hydrogen Medium** is the sole Controller (`R0`).
- No Controller model fallback is authorized. If Antigravity becomes unavailable, stop new Controller decisions, let healthy authorized Workers finish, persist a checkpoint, and resume Antigravity when available.
- OpenCode, Codex, and Antigravity native subagents never assume Controller authority.
- Acquire the Runtime Controller lease before scheduling, dispatch, or state mutation. Never run two Controllers on the same project.

## 2. Authorized Role Routing
- Complex developer: OpenCode **GLM-5.4**.
- Routine developer: OpenCode **GLM-5.3 Flash**.
- Developer fallback chain, maximum two levels:
  1. OpenCode **Gemini Hydrogen**.
  2. OpenCode **DeepSeek Flash**.
  3. `BLOCKED`.
- No other developer fallback is authorized. Codex, Claude, Cursor, and Antigravity native subagents must not be used as developer fallbacks.
- Code defects, test failures, and scientific validation failures enter the bounded repair flow. They are not provider-quota exhaustion and must not trigger a fallback.
- Architect: Codex **GPT-6.2 Astra**, effort **HIGH**.
- Independent reviewer: Codex **GPT-6.2 Sol**, effort **HIGH**. Fallback: Antigravity **Gemini Neon**, effort **High**.
- Scientific analyst: Antigravity **Gemini Neon**, effort **High**. No escalation is authorized.

## 3. Policy Authority and Registry
- Role names above are logical names. Real CLI model IDs, effort values, authentication, and quota state come from the authoritative `MODEL_REGISTRY.yaml` and the Runtime.
- AgyCollab validates structural invariants only. It must not maintain a second mutable model registry.
- A project configuration must not override global routing, authorization, quotas, or credentials.
- DeepSeek Flash is authorized only as developer fallback 2 and only within an explicitly recorded budget. All other DeepSeek models remain excluded.
- Models that are not authorized by this policy are disabled in the Registry rather than left selectable.

## 4. Independent Review and Repair
- Gates: `G1 Engineering`, `G2 Algorithm`, `G3 Scientific`, `G4 Regression`, `G5 Independent Review`.
- Verdicts: `ACCEPTED`, `ACCEPTED_WITH_AUTHORIZED_LIMITATIONS`, `AMEND_REQUIRED`, `REJECTED`, `NOT_VERIFIED`.
- No self-certification. The implementing model or session cannot be the sole reviewer.
- Review evidence binds to a Git revision. Material changes require a new review of the new revision.
- Bounded repair: at most three attempts after the initial implementation. Do not reset the counter on model switch. Repair must not bypass developer authorization.

## 5. Quota and Security Boundaries
- Never invent quota percentages or reset timestamps. Distinguish `QUOTA_EXHAUSTED`, `RATE_LIMITED`, `AUTH_FAILED`, and `TRANSIENT_FAILURE`.
- Models in the same quota pool share exhaustion state. Block the pool only on confirmed exhaustion.
- Excluded providers: Cursor, Grok, OpenCode Go, unapproved paid endpoints, OmO, Pi, and all DeepSeek models except the authorized fallback.
- Never include secrets, tokens, or credentials in prompts, dispatches, logs, reports, or commits.

## 6. HPC and Monitoring
- Never run heavy compilation, tests, or benchmarks on login nodes. Use approved compute allocations.
- Crash-safe Slurm submission with durable intent, reconciliation, and no duplicate submissions.
- Antigravity coordination schedule: `600s`, at most one active schedule.
- Deterministic polling: worker process `30s`, task state `30s`, controller heartbeat `30s`, Slurm `120s`, idle backoff `1200s`.
- Deterministic polling never invokes a model. Scheduled coordination never duplicates dispatches or restarts healthy Workers.

## 7. User Intervention
User authorization is required for:
- Changing frozen scientific goals, acceptance thresholds, or ground truth.
- Unresolved scientific uncertainty requiring experimental judgment or new data.
- Exceeding authorized budget or compute boundaries.
- Interactive credentials or exclusive permissions.
- Merge, push, release, destructive data operations, or deployment of this candidate policy.
- Terminal blockers after exhausting safe alternative DAG branches.
