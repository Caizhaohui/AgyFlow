#!/bin/bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(git -C "$SCRIPT_DIR/.." rev-parse --show-toplevel)"
cd "$REPO_ROOT"

SOURCE_STATUS="$(git status --porcelain --untracked-files=all)"
if [[ -n "$SOURCE_STATUS" ]]; then
    printf '%s\n' "Slurm verification submission requires a clean checkout" >&2
    exit 1
fi

SOURCE_REVISION="$(git rev-parse --verify HEAD)"
mkdir -p -- "$REPO_ROOT/target"
exec sbatch \
    --export="ALL,AGYFLOW_SOURCE_REVISION=$SOURCE_REVISION" \
    "$SCRIPT_DIR/slurm_verify.sh"
