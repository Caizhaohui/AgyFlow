# Authorization-record golden vectors (AUTH-GV-1…6)

Shared by the Rust resolver tests (`src/effective.rs::authorization_golden_vectors_match_expectations`)
and the independent Python validator (`tests/test_authorization_golden.py`).

| Directory | Vector | Expectation |
|---|---|---|
| `gv1-authorize-r3r4` | AUTH-GV-1 | `AUTHORIZED`, unique `authorization_record` for R3/R4 |
| `gv2-expired` | AUTH-GV-2 | `NOT_AUTHORIZED`, `AUTHORIZATION_RECORD_EXPIRED`, baseline fallback |
| `gv3-controller-m1` | AUTH-GV-3 | record covers R0, R0 agent is `opencode`; M1 `CONTROLLER_EXCLUSIVITY_VIOLATION` wins as validation global gate |
| `gv4-invalid-role` | AUTH-GV-4 | `AUTHORIZATION_RECORD_INVALID` + `ROLE_NOT_AUTHORIZED`, no envelope |
| `gv5a-overlap` | AUTH-GV-5 | two active overlapping records → `AUTHORIZATION_RECORD_AMBIGUOUS`, no envelope |
| `gv5b-split` | AUTH-GV-5 | two non-overlapping active records jointly covering R3/R4 → `AUTHORIZATION_RECORD_AMBIGUOUS`, no envelope |
| `gv6-toctou-runtime-v2` | AUTH-GV-6 | AgyFlow raw-byte digest fixture (`records_initial`/`records_changed`) plus `baseline/` transition fixture (`records_initial` has one existing record and its empty envelope, `records_overlap`/`records_duplicate` add one overlapping/duplicate record after validation); Runtime v2 unique-reason mapping is `BLOCKED` on contract v2 |

Each active case has a TOML `profile.toml`, a `records/` directory, `case.json`
with the fixed clock/project/final-binding context, and `expected.json`.
`worktree_id` is derived as §4.2 `sha256("agy-collab/worktree/v1\0" || "/tmp/agyflow-golden-worktree")`.

`dialect_short_hex_escape.toml` is the shared TOML 1.0 dialect fixture: both the Rust
and Python parsers must reject its `\xHH` short hexadecimal escape.

`dialect_multiline_inline_revoked.toml` and `dialect_trailing_comma_revoked.toml`
cover the remaining TOML 1.1-only inline-table forms: both validators must
reject multiline inline tables and trailing commas inside an inline table.

`dialect_seconds_free_time.toml` checks TOML 1.0 time syntax: both validators
must reject the seconds-free `12:34` value at parse time before emitting any
field or role companion diagnostics.

`dialect_seconds_60_time.toml` covers TOML 1.0 second validation: the
out-of-range `12:34:60` value must be rejected at parse time by both
validators without field or role companion diagnostics.

`dialect_year_zero_date.toml` (year 0000 date) and `dialect_big_integer.toml`
(out-of-range integer) cover TOML 1.0 value ranges: both validators must reject
them at parse/value validation time without field or role companion diagnostics.
