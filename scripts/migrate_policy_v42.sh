#!/bin/bash
# Thin wrapper for the Python migration implementation.
# Run with: scripts/migrate_policy_v42.sh {plan|apply --confirm|rollback --backup DIR|verify}
set -euo pipefail
exec python3 "$(dirname "${BASH_SOURCE[0]}")/policy_migration.py" "$@"
