#!/bin/bash
# Thin wrapper for the Python migration implementation.
# Run with: scripts/migrate_policy_v42.sh {plan|apply --confirm|rollback --backup DIR|verify}
# Set AGYFLOW_PYTHON to an absolute interpreter when the hardened defaults are
# unavailable. PATH lookup is intentionally not used.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PYTHON_BIN="${AGYFLOW_PYTHON:-}"

if [[ -z "$PYTHON_BIN" ]]; then
    for candidate in /usr/bin/python3 /usr/local/bin/python3; do
        if [[ -f "$candidate" && -x "$candidate" ]]; then
            PYTHON_BIN="$candidate"
            break
        fi
    done
fi

if [[ -z "$PYTHON_BIN" || "$PYTHON_BIN" != /* ]]; then
    echo "BLOCKED: AGYFLOW_PYTHON must select an absolute Python interpreter" >&2
    exit 2
fi
if [[ ! -f "$PYTHON_BIN" || ! -x "$PYTHON_BIN" ]]; then
    echo "BLOCKED: selected Python interpreter is not an executable regular file" >&2
    exit 2
fi
if [[ "$PYTHON_BIN" == "$SCRIPT_DIR"/* ]]; then
    echo "BLOCKED: the migration interpreter must not live in the checkout" >&2
    exit 2
fi

exec "$PYTHON_BIN" "$SCRIPT_DIR/policy_migration.py" "$@"
