#!/usr/bin/env python3
"""Derive the V4.2 candidate model registry from the authoritative V4 registry.

The script performs targeted text edits so formatting and ordering stay stable.
It never reads credentials and never writes outside the candidate directory.
"""

from __future__ import annotations

import hashlib
import pathlib
import sys

SOURCE = pathlib.Path.home() / ".config/ai-collaboration-v4/MODEL_REGISTRY.yaml"
OUTPUT = (
    pathlib.Path(__file__).resolve().parent.parent
    / "policy/v4.2-candidate/MODEL_REGISTRY.yaml"
)

# (authorization_scope, fallback_eligible, enabled)
V42_SCOPE = {
    "agy_gemini_hydrogen_high": ("[]", "false", "false"),
    "agy_gemini_hydrogen_medium": ('["R0_CONTROLLER"]', "false", "true"),
    "agy_gemini_neon_high": (
        '["R7_SCIENTIFIC_ANALYST", "R8_INDEPENDENT_REVIEWER_FALLBACK"]',
        "true",
        "true",
    ),
    "agy_claude_sonnet_high": ("[]", "false", "false"),
    "agy_claude_opus_high": ("[]", "false", "false"),
    "opencode_glm_5_4": ('["R3_PRIMARY_DEVELOPER"]', "false", "true"),
    "opencode_glm_5_3": ("[]", "false", "false"),
    "opencode_glm_5_3_flash": ('["R4_SECONDARY_DEVELOPER"]', "false", "true"),
    "opencode_gemini_4_hydrogen": (
        '["R3_QUOTA_FALLBACK", "R4_QUOTA_FALLBACK"]',
        "true",
        "true",
    ),
    "opencode_gemini_3_1_pro": ("[]", "false", "false"),
    "opencode_gemini_3_8_flash": ("[]", "false", "false"),
    "codex_gpt_6_2_sol": ('["R8_INDEPENDENT_REVIEWER"]', "false", "true"),
    "codex_gpt_6_2_astra": ('["R2_ARCHITECT"]', "false", "true"),
    "opencode_deepseek_flash": (
        '["R3_SECONDARY_QUOTA_FALLBACK", "R4_SECONDARY_QUOTA_FALLBACK"]',
        "true",
        "true",
    ),
    "opencode_deepseek_v4_pro": ("[]", "false", "false"),
}

OLD_DEEPSEEK_EXCLUSION = (
    '  - provider: "deepseek/*"\n'
    '    reason: "DISABLED_BY_USER_TEMPORARILY (2026-12-02 M1R-Benchmark Routing Revision 2)"\n'
)
NEW_DEEPSEEK_EXCLUSION = (
    '  - provider: "deepseek/deepseek-v4-pro / deepseek/deepseek-v4.1-flash-free"\n'
    '    reason: "Not authorized by V4.2. Only deepseek/deepseek-flash is authorized as developer fallback 2."\n'
)


def main() -> int:
    source = SOURCE.read_text(encoding="utf-8")
    lines = source.splitlines(keepends=True)
    output: list[str] = []
    model: str | None = None

    for line in lines:
        stripped = line.rstrip("\n")
        if stripped.startswith("  ") and stripped.endswith(":") and not stripped.startswith("    "):
            model = stripped.strip()[:-1]
        if model in V42_SCOPE:
            scope, fallback, enabled = V42_SCOPE[model]
            if stripped.startswith("    authorization_scope:"):
                line = f"    authorization_scope: {scope}\n"
            elif stripped.startswith("    fallback_eligible:"):
                line = f"    fallback_eligible: {fallback}\n"
            elif stripped.startswith("    enabled:"):
                line = f"    enabled: {enabled}\n"
        output.append(line)

    text = "".join(output)
    if OLD_DEEPSEEK_EXCLUSION not in text:
        print("expected deepseek exclusion block not found", file=sys.stderr)
        return 1
    text = text.replace(OLD_DEEPSEEK_EXCLUSION, NEW_DEEPSEEK_EXCLUSION)
    text = text.replace('reason: "Excluded by V4 §1.4"', 'reason: "Excluded by V4.2 §5"')
    text = text.replace(
        'reason: "Excluded by V4 §1.4 and DISABLED_BY_USER_TEMPORARILY"',
        'reason: "Excluded by V4.2 §5"',
    )
    text = text.replace(
        'reason: "Excluded as alternate Controllers by V4 §1.4"',
        'reason: "Excluded as alternate Controllers by V4.2 §1"',
    )

    digest = hashlib.sha256(source.encode("utf-8")).hexdigest()
    header = (
        "schema: v4.model-registry\n"
        "version: 2\n"
        'candidate_for: "V4.2"\n'
        'candidate_status: "STRUCTURALLY_VALIDATED_NOT_DEPLOYED"\n'
        f'derived_from_sha256: "{digest}"\n'
        'derived_from: "~/.config/ai-collaboration-v4/MODEL_REGISTRY.yaml"\n'
        'verified_at_utc: "2026-12-08T05:30:00Z"\n'
        "verification_sources:\n"
        '  - "2026-12-08 read-only: agy models lists gemini-4-hydrogen-medium and gemini-4-neon-high"\n'
        '  - "2026-12-08 read-only: opencode models lists zhipuai-coding-plan/glm-5.4, zhipuai-coding-plan/glm-5.3-flash, google/gemini-4-hydrogen, deepseek/deepseek-flash"\n'
        '  - "2026-12-08 read-only: codex debug models --bundled lists gpt-6.2-sol and gpt-6.2-astra with high effort"\n'
        '  - "Authentication and quota state inherited from the V4.0 registry; not re-verified by this candidate"\n'
    )
    marker = "\nmodels:\n"
    split = text.find(marker)
    if split < 0:
        print("failed to locate models section", file=sys.stderr)
        return 1
    text = header + text[split + 1 :]
    if not text.startswith(header) or "\nmodels:\n" not in text:
        print("failed to replace registry header", file=sys.stderr)
        return 1

    OUTPUT.write_text(text, encoding="utf-8")
    print(f"wrote {OUTPUT} ({len(text)} bytes, source sha256 {digest})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
