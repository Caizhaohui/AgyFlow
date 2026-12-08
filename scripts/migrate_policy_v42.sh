#!/bin/bash
# Safe, atomic, rollback-capable migration of the global collaboration policy
# from V4.0 to the V4.2 candidate package.
#
# This script never modifies OMA Runtime source or databases. It only replaces
# the four policy documents under the configured policy directory.
#
# Usage:
#   scripts/migrate_policy_v42.sh plan
#   scripts/migrate_policy_v42.sh apply --confirm [--force]
#   scripts/migrate_policy_v42.sh rollback [--backup DIR]
#   scripts/migrate_policy_v42.sh verify

set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CONFIG_DIR="${AI_COLLAB_POLICY_DIR:-$HOME/.config/ai-collaboration-v4}"
CANDIDATE="${AGYCOLLAB_CANDIDATE_DIR:-$REPO/policy/v4.2-candidate}"
BIN="${AGYCOLLAB_BIN:-$REPO/target/release/agy-collab}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/agy-collab"
LOCK="$STATE_DIR/policy-migration.lock"
FILES=(POLICY_V4.md ROUTING.yaml MODEL_REGISTRY.yaml RUNTIME_BINDING.yaml)

say() { printf '%s\n' "$*"; }
warn() { printf 'WARN: %s\n' "$*" >&2; }
fail() { printf 'BLOCKED: %s\n' "$*" >&2; exit 2; }

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || fail "required command missing: $1"
}

sha() {
    sha256sum "$1" | awk '{print $1}'
}

now_utc() {
    date -u +%Y%m%dT%H%M%SZ
}

json_field() {
    # json_field <dotted.path> ; reads JSON from stdin
    python3 -c '
import json, sys
value = json.load(sys.stdin)
for part in sys.argv[1].split("."):
    if isinstance(value, dict):
        value = value.get(part)
    else:
        value = None
        break
print("" if value is None else value)
' "$1"
}

check_inputs() {
    require_cmd sha256sum
    require_cmd cp
    require_cmd mv
    require_cmd awk
    require_cmd flock
    require_cmd python3

    [ -x "$BIN" ] || fail "agy-collab binary is missing or not executable: $BIN"
    [ -d "$CONFIG_DIR" ] || fail "policy directory missing: $CONFIG_DIR"
    for file in "${FILES[@]}"; do
        [ -f "$CANDIDATE/$file" ] || fail "candidate file missing: $CANDIDATE/$file"
        [ ! -L "$CANDIDATE/$file" ] || fail "candidate file is a symlink: $CANDIDATE/$file"
        [ -f "$CONFIG_DIR/$file" ] || fail "active policy file missing: $CONFIG_DIR/$file"
        [ ! -L "$CONFIG_DIR/$file" ] || fail "active policy file is a symlink: $CONFIG_DIR/$file"
    done
}

candidate_state() {
    local json
    json=$("$BIN" policy --policy-dir "$CANDIDATE" --json 2>/dev/null) || true
    [ -n "$json" ] || fail "candidate policy command produced no JSON"
    printf '%s' "$json"
}

active_state() {
    local json
    json=$("$BIN" policy --policy-dir "$CONFIG_DIR" --json 2>/dev/null) || true
    [ -n "$json" ] || fail "active policy command produced no JSON"
    printf '%s' "$json"
}

runtime_root() {
    awk -F': ' '/^deployed_runtime_path:/{gsub(/"/, "", $2); print $2; exit}' \
        "$CONFIG_DIR/RUNTIME_BINDING.yaml"
}

runtime_activity() {
    local root
    root="$(runtime_root)"
    [ -n "$root" ] || { printf 'UNVERIFIED 0 0\n'; return; }
    python3 - "$root" <<'PY'
import pathlib
import sqlite3
import sys

root = pathlib.Path(sys.argv[1])
db = root / "state/oma.db"
if not db.exists():
    print("DB_MISSING 0 0")
    raise SystemExit(0)
wal = db.with_name(db.name + "-wal")
if wal.exists() and wal.stat().st_size > 0:
    # A non-empty WAL means an active writer or unapplied frames. Do not open
    # the database read-only in that state; fail closed instead.
    print("WAL_ACTIVE 0 0")
    raise SystemExit(0)
con = sqlite3.connect(f"file:{db}?mode=ro&immutable=1", uri=True, timeout=5)
con.execute("PRAGMA query_only=ON")
leases = con.execute(
    "select count(*) from leases where active=1 and (released_at is null or released_at='')"
).fetchone()[0]
tasks = con.execute(
    "select count(*) from tasks where status not in "
    "('COMPLETED','CANCELLED','REJECTED','FAILED')"
).fetchone()[0]
con.close()
print(f"OK {leases} {tasks}")
PY
}

plan() {
    check_inputs
    local candidate active
    candidate="$(candidate_state)"
    active="$(active_state)"

    local c_version c_validation c_fingerprint
    c_version="$(printf '%s' "$candidate" | json_field version)"
    c_validation="$(printf '%s' "$candidate" | json_field validation)"
    c_fingerprint="$(printf '%s' "$candidate" | json_field fingerprint)"
    [ "$c_version" = "4.2" ] || fail "candidate version is not 4.2: $c_version"
    [ "$c_validation" = "PASS" ] || fail "candidate validation is not PASS: $c_validation"
    [ "${#c_fingerprint}" = "64" ] || fail "candidate fingerprint is invalid"

    local a_version a_validation a_fingerprint
    a_version="$(printf '%s' "$active" | json_field version)"
    a_validation="$(printf '%s' "$active" | json_field validation)"
    a_fingerprint="$(printf '%s' "$active" | json_field fingerprint)"

    local activity leases tasks runtime_proc activity_state
    activity="$(runtime_activity)"
    activity_state="$(printf '%s' "$activity" | awk '{print $1}')"
    leases="$(printf '%s' "$activity" | awk '{print $2}')"
    tasks="$(printf '%s' "$activity" | awk '{print $3}')"
    if pgrep -f 'oma_runtime\.py' >/dev/null 2>&1; then
        runtime_proc="RUNNING"
    else
        runtime_proc="NOT_RUNNING"
    fi

    say "policy directory : $CONFIG_DIR"
    say "candidate        : $CANDIDATE"
    say "candidate state  : version=$c_version validation=$c_validation fingerprint=$c_fingerprint"
    say "active state     : version=$a_version validation=$a_validation fingerprint=$a_fingerprint"
    say "runtime activity : $activity"
    say "oma_runtime.py   : $runtime_proc"

    for file in "${FILES[@]}"; do
        say "file             : $file active=$(sha "$CONFIG_DIR/$file") candidate=$(sha "$CANDIDATE/$file")"
    done

    if [ "$activity_state" = "WAL_ACTIVE" ] || [ "$leases" != "0" ] || [ "$tasks" != "0" ] || [ "$runtime_proc" = "RUNNING" ]; then
        say "gate             : BLOCKED (active Runtime lease, task, WAL writer, or runtime process)"
        return 2
    fi
    say "gate             : PASS (no active Runtime lease, task, WAL writer, or runtime process)"
    return 0
}

backup_current() {
    local backup="$1"
    mkdir -p "$backup"
    for file in "${FILES[@]}"; do
        cp -a "$CONFIG_DIR/$file" "$backup/$file"
        [ "$(sha "$backup/$file")" = "$(sha "$CONFIG_DIR/$file")" ] \
            || fail "backup verification failed for $file"
    done
}

make_stage() {
    local stage="$1"
    mkdir -p "$stage"
    for file in "${FILES[@]}"; do
        cp "$CANDIDATE/$file" "$stage/$file"
    done
    python3 - "$stage/RUNTIME_BINDING.yaml" <<'PY'
import datetime
import pathlib
import sys

path = pathlib.Path(sys.argv[1])
lines = path.read_text(encoding="utf-8").splitlines()
now = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
out = []
inserted = False
for line in lines:
    if line.startswith("activated_at_local:"):
        out.append(f'activated_at_local: "{now}"')
    else:
        out.append(line)
    if line.startswith("policy_document_version:") and not inserted:
        out.append('migrated_from: "V4.0"')
        inserted = True
path.write_text("\n".join(out) + "\n", encoding="utf-8")
PY
}

install_atomic() {
    local source="$1"
    local name="$2"
    local tmp="$CONFIG_DIR/.$name.tmp.$$"
    cp "$source/$name" "$tmp"
    chmod 0644 "$tmp"
    mv -f "$tmp" "$CONFIG_DIR/$name"
}

apply() {
    local confirm=0 force=0
    for arg in "$@"; do
        case "$arg" in
        --confirm) confirm=1 ;;
        --force) force=1 ;;
        *) fail "unknown apply argument: $arg" ;;
        esac
    done
    [ "$confirm" = "1" ] || fail "apply requires --confirm"

    if ! plan; then
        [ "$force" = "1" ] || fail "migration gate is blocked; use --force only after explicit review"
        warn "migration gate overridden by --force"
    fi

    mkdir -p "$STATE_DIR"
    exec 9>"$LOCK"
    flock -n 9 || fail "another policy migration holds $LOCK"

    local stamp backup stage before_json after_json
    stamp="$(now_utc)"
    stage="$STATE_DIR/deploy-v42-$stamp"
    before_json="$(active_state)"
    local before_version
    before_version="$(printf '%s' "$before_json" | json_field version)"
    [ -n "$before_version" ] || before_version="unknown"
    backup="$CONFIG_DIR/backup-v${before_version//./}-$stamp"

    backup_current "$backup"
    make_stage "$stage"

    local staged_json deployed_fingerprint
    staged_json=$("$BIN" policy --policy-dir "$stage" --json 2>/dev/null) || true
    [ -n "$staged_json" ] || fail "staged policy command produced no JSON"
    [ "$(printf '%s' "$staged_json" | json_field version)" = "4.2" ] \
        || fail "staged version is not 4.2"
    [ "$(printf '%s' "$staged_json" | json_field validation)" = "PASS" ] \
        || fail "staged validation is not PASS"
    deployed_fingerprint="$(printf '%s' "$staged_json" | json_field fingerprint)"
    [ "${#deployed_fingerprint}" = "64" ] || fail "staged fingerprint is invalid"

    for file in "${FILES[@]}"; do
        install_atomic "$stage" "$file"
    done
    sync

    after_json="$(active_state)"
    local a_version a_validation a_fingerprint
    a_version="$(printf '%s' "$after_json" | json_field version)"
    a_validation="$(printf '%s' "$after_json" | json_field validation)"
    a_fingerprint="$(printf '%s' "$after_json" | json_field fingerprint)"
    if [ "$a_version" != "4.2" ] || [ "$a_validation" != "PASS" ] \
        || [ "$a_fingerprint" != "$deployed_fingerprint" ]; then
        warn "post-migration verification failed; restoring backup"
        rollback_from "$backup" || true
        fail "migration rolled back after failed verification"
    fi

    mkdir -p "$backup/after" "$backup/deployed"
    for file in "${FILES[@]}"; do
        cp -a "$CONFIG_DIR/$file" "$backup/after/$file"
        cp -a "$stage/$file" "$backup/deployed/$file"
    done

    python3 - "$backup/MANIFEST.json" "$backup" "$CONFIG_DIR" "$CANDIDATE" "$stage" \
        "$before_json" "$after_json" "$deployed_fingerprint" "$REPO" "$0" <<'PY'
import datetime
import hashlib
import json
import pathlib
import socket
import subprocess
import sys

manifest_path = pathlib.Path(sys.argv[1])
backup = pathlib.Path(sys.argv[2])
config = pathlib.Path(sys.argv[3])
candidate = pathlib.Path(sys.argv[4])
stage = pathlib.Path(sys.argv[5])
before = json.loads(sys.argv[6])
after = json.loads(sys.argv[7])
deployed_fingerprint = sys.argv[8]
repo = sys.argv[9]
script = sys.argv[10]
files = ["POLICY_V4.md", "ROUTING.yaml", "MODEL_REGISTRY.yaml", "RUNTIME_BINDING.yaml"]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def revision():
    try:
        return subprocess.check_output(
            ["git", "-C", repo, "rev-parse", "HEAD"],
            text=True, stderr=subprocess.DEVNULL
        ).strip()
    except Exception:
        return None


manifest = {
    "schema": "agy-collab.policy-migration",
    "version": 1,
    "timestamp_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
    "host": socket.gethostname(),
    "agy_collab_revision": revision(),
    "config_dir": str(config),
    "candidate_dir": str(candidate),
    "staging_dir": str(stage),
    "backup_dir": str(backup),
    "deployed_fingerprint": deployed_fingerprint,
    "before": {
        "version": before.get("version"),
        "validation": before.get("validation"),
        "fingerprint": before.get("fingerprint"),
        "files": {name: digest(backup / name) for name in files if (backup / name).exists()},
    },
    "after": {
        "version": after.get("version"),
        "validation": after.get("validation"),
        "fingerprint": after.get("fingerprint"),
        "files": {name: digest(config / name) for name in files if (config / name).exists()},
    },
    "rollback_command": f"{script} rollback --backup {backup}",
}
manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
PY

    say "migrated active policy to V4.2"
    say "backup          : $backup"
    say "manifest        : $backup/MANIFEST.json"
    say "fingerprint     : $deployed_fingerprint"
    say "rollback        : $0 rollback --backup $backup"
}

rollback_from() {
    local backup="$1"
    [ -d "$backup" ] || fail "backup directory missing: $backup"
    for file in "${FILES[@]}"; do
        [ -f "$backup/$file" ] || fail "backup file missing: $backup/$file"
        [ ! -L "$backup/$file" ] || fail "backup file is a symlink: $backup/$file"
    done
    for file in "${FILES[@]}"; do
        install_atomic "$backup" "$file"
    done
    sync
    local json
    json="$(active_state)"
    local version validation fingerprint
    version="$(printf '%s' "$json" | json_field version)"
    validation="$(printf '%s' "$json" | json_field validation)"
    fingerprint="$(printf '%s' "$json" | json_field fingerprint)"
    say "restored policy : version=$version validation=$validation fingerprint=$fingerprint"
    if [ -f "$backup/MANIFEST.json" ]; then
        local expected
        expected="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["before"]["fingerprint"] or "")' "$backup/MANIFEST.json")"
        if [ -n "$expected" ] && [ "$expected" != "$fingerprint" ]; then
            fail "rollback fingerprint mismatch: expected $expected got $fingerprint"
        fi
    fi
}

rollback() {
    local backup=""
    while [ $# -gt 0 ]; do
        case "$1" in
        --backup)
            [ $# -ge 2 ] || fail "--backup requires a directory"
            backup="$2"
            shift 2
            ;;
        *) fail "unknown rollback argument: $1" ;;
        esac
    done
    if [ -z "$backup" ]; then
        backup="$(ls -1d "$CONFIG_DIR"/backup-v40-* 2>/dev/null | sort | tail -1 || true)"
    fi
    [ -n "$backup" ] || fail "no backup directory found under $CONFIG_DIR"
    rollback_from "$backup"
}

verify() {
    check_inputs
    local json
    json="$(active_state)"
    say "version     : $(printf '%s' "$json" | json_field version)"
    say "validation  : $(printf '%s' "$json" | json_field validation)"
    say "fingerprint : $(printf '%s' "$json" | json_field fingerprint)"
    say "binding     : $(printf '%s' "$json" | json_field runtime.binding)"
    "$BIN" status --policy-dir "$CONFIG_DIR" --json 2>/dev/null | python3 -c '
import json, sys
data = json.load(sys.stdin)
print("project     :", data["project"]["root"])
print("initialized :", data["initialized"])
print("blocked     :", data["blocked_reason"])
' || true
}

case "${1:-}" in
plan) plan ;;
apply) shift; apply "$@" ;;
rollback) shift; rollback "$@" ;;
verify) verify ;;
*)
    say "usage: $0 {plan|apply --confirm [--force]|rollback [--backup DIR]|verify}"
    exit 2
    ;;
esac
