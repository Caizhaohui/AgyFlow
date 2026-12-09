#!/bin/bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(git -C "$SCRIPT_DIR/.." rev-parse --show-toplevel)"
cd "$REPO_ROOT"
export GIT_NO_REPLACE_OBJECTS=1

SOURCE_STATUS="$(git status --porcelain --untracked-files=no)"
if [[ -n "$SOURCE_STATUS" ]]; then
    printf '%s\n' "Slurm verification submission requires no tracked checkout changes; untracked files are excluded from the pinned archive" >&2
    exit 1
fi

SOURCE_REVISION="$(git rev-parse --verify HEAD)"
mkdir -p -- "$REPO_ROOT/target"
SUBMIT_SCRIPT="$(mktemp "${TMPDIR:-/tmp}/agyflow-slurm-verify.XXXXXX")"
cleanup_submit_script() {
    rm -f -- "$SUBMIT_SCRIPT"
}
trap cleanup_submit_script EXIT
git show "$SOURCE_REVISION:scripts/slurm_verify.sh" > "$SUBMIT_SCRIPT"
chmod 700 "$SUBMIT_SCRIPT"
VERIFIER_SHA256="$(sha256sum "$SUBMIT_SCRIPT" | awk '{print $1}')"
AGYFLOW_SOURCE_REVISION="$SOURCE_REVISION" \
AGYFLOW_VERIFIER_SHA256="$VERIFIER_SHA256" \
    sbatch --export=ALL --chdir="$REPO_ROOT" "$SUBMIT_SCRIPT"
