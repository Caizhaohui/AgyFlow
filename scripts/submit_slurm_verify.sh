#!/bin/bash
set -euo pipefail

SUBMIT_ORIGINAL_PATH="${PATH:-/usr/bin:/bin}"
# CDPATH makes `cd` echo directories, which would corrupt SCRIPT_DIR below.
unset CDPATH
SBATCH_BIN="$(type -P sbatch || true)"
if [[ -n "$SBATCH_BIN" && "$SBATCH_BIN" != /* ]]; then
    # Anchor a relative PATH lookup to the caller directory before any cd.
    SBATCH_BIN="$PWD/$SBATCH_BIN"
fi
PATH=/usr/bin:/bin
export PATH
# Anchor relative caller PATH entries as well: the job runs with --chdir at
# the repository root and would otherwise re-resolve them there.
ANCHORED_PATH=""
while IFS= read -r path_entry; do
    if [[ -z "$path_entry" ]]; then
        continue
    fi
    if [[ "$path_entry" != /* ]]; then
        path_entry="$PWD/$path_entry"
    fi
    ANCHORED_PATH="${ANCHORED_PATH:+$ANCHORED_PATH:}$path_entry"
done < <(printf '%s\n' "$SUBMIT_ORIGINAL_PATH" | tr ':' '\n')
SUBMIT_ORIGINAL_PATH="${ANCHORED_PATH:-/usr/bin:/bin}"
# Keep the caller's loader path for the verifier's validated toolchain use, but
# anchor relative entries before the wrapper changes directory, then keep it out
# of the setup commands' environment.
ANCHORED_LD_LIBRARY_PATH=""
if [[ -n "${LD_LIBRARY_PATH:-}" ]]; then
    while IFS= read -r library_entry; do
        if [[ -z "$library_entry" ]]; then
            continue
        fi
        if [[ "$library_entry" != /* ]]; then
            library_entry="$PWD/$library_entry"
        fi
        ANCHORED_LD_LIBRARY_PATH="${ANCHORED_LD_LIBRARY_PATH:+$ANCHORED_LD_LIBRARY_PATH:}$library_entry"
    done < <(printf '%s\n' "$LD_LIBRARY_PATH" | tr ':' '\n')
fi
SUBMIT_ORIGINAL_LD_LIBRARY_PATH="$ANCHORED_LD_LIBRARY_PATH"
unset LD_LIBRARY_PATH
# Anchor relative toolchain homes to the caller directory as well.
for toolchain_home_variable in CARGO_HOME RUSTUP_HOME; do
    toolchain_home_value="${!toolchain_home_variable:-}"
    if [[ -n "$toolchain_home_value" && "$toolchain_home_value" != /* ]]; then
        export "$toolchain_home_variable=$PWD/$toolchain_home_value"
    fi
done
export AGYFLOW_SUBMIT_ORIGINAL_LD_LIBRARY_PATH="$SUBMIT_ORIGINAL_LD_LIBRARY_PATH"
# Repository overrides must not redirect the wrapper's Git queries.
unset GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR GIT_INDEX_FILE GIT_OBJECT_DIRECTORY \
    GIT_NAMESPACE GIT_CEILING_DIRECTORIES GIT_ALTERNATE_OBJECT_DIRECTORIES || true
GIT_BIN=/usr/bin/git
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(
    GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
        "$GIT_BIN" -C "$SCRIPT_DIR/.." rev-parse --show-toplevel
)"
cd "$REPO_ROOT"
REPO_ROOT="$(pwd -P)"
if [[ -z "$SBATCH_BIN" ]]; then
    printf '%s\n' "unable to resolve the Slurm sbatch client from the caller PATH" >&2
    exit 1
fi
SBATCH_BIN="$(readlink -f -- "$SBATCH_BIN")"
case "$SBATCH_BIN" in
    "$REPO_ROOT"|"$REPO_ROOT"/*)
        printf '%s\n' "refusing an sbatch client from the checkout" >&2
        exit 1
        ;;
esac
if [[ ! -x "$SBATCH_BIN" ]]; then
    printf '%s\n' "resolved sbatch client is not executable" >&2
    exit 1
fi
export GIT_NO_REPLACE_OBJECTS=1

# No working-tree status check: Git could run configured clean filters from the
# live checkout before submission. The job builds only the pinned commit
# archive and verifies it against the Git tree.
SOURCE_REVISION="$(
    GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
        "$GIT_BIN" rev-parse --verify HEAD
)"
TARGET_DIR="$REPO_ROOT/target"
if [[ -L "$TARGET_DIR" || ( -e "$TARGET_DIR" && ! -d "$TARGET_DIR" ) ]]; then
    printf '%s\n' "refusing a symlink or non-directory Slurm log root: $TARGET_DIR" >&2
    exit 1
fi
mkdir -p -- "$TARGET_DIR"
TARGET_CANONICAL="$(readlink -f -- "$TARGET_DIR")"
if [[ "$TARGET_CANONICAL" != "$TARGET_DIR" ]]; then
    printf '%s\n' "Slurm log root must be canonical: $TARGET_DIR" >&2
    exit 1
fi
SUBMIT_SCRIPT="$(mktemp "/tmp/agyflow-slurm-verify.XXXXXX")"
cleanup_submit_script() {
    rm -f -- "$SUBMIT_SCRIPT"
}
trap cleanup_submit_script EXIT
GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
    "$GIT_BIN" show "$SOURCE_REVISION:scripts/slurm_verify.sh" > "$SUBMIT_SCRIPT"
chmod 700 "$SUBMIT_SCRIPT"
VERIFIER_SHA256="$(sha256sum "$SUBMIT_SCRIPT" | awk '{print $1}')"
# --export=ALL propagates the caller environment, so strip shell startup hooks
# and exported functions here: the job's Bash would otherwise source them
# before the verifier checks its pinned bytes or resets PATH.
unset BASH_ENV ENV CDPATH GLOBIGNORE 2>/dev/null || true
while IFS= read -r exported_function; do
    export -nf "$exported_function" 2>/dev/null || true
done < <(compgen -A function)
export AGYFLOW_SUBMIT_ORIGINAL_PATH="$SUBMIT_ORIGINAL_PATH"
# Build an explicit clean submission environment: a variable list would imply
# --get-user-env, so use --export=ALL from this sanitized environment instead.
is_git_worktree() {
    local result
    if result="$(
        LC_ALL=C GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
            GIT_DISCOVERY_ACROSS_FILESYSTEM=1 GIT_OPTIONAL_LOCKS=0 \
            "$GIT_BIN" -C "$1" rev-parse --is-inside-work-tree 2>&1
    )"; then
        return 0
    fi
    [[ "$result" != fatal:\ not\ a\ git\ repository* ]]
}
SANITIZED_LD_LIBRARY_PATH=""
if [[ -n "$SUBMIT_ORIGINAL_LD_LIBRARY_PATH" ]]; then
    while IFS= read -r library_dir; do
        if [[ -z "$library_dir" || ! -d "$library_dir" ]]; then
            continue
        fi
        canonical_library_dir="$(readlink -f -- "$library_dir")" || continue
        if [[ -z "$canonical_library_dir" || ! -d "$canonical_library_dir" ]]; then
            continue
        fi
        case "$canonical_library_dir" in
            "$REPO_ROOT"|"$REPO_ROOT"/*) continue ;;
        esac
        if is_git_worktree "$canonical_library_dir"; then
            continue
        fi
        SANITIZED_LD_LIBRARY_PATH="${SANITIZED_LD_LIBRARY_PATH:+$SANITIZED_LD_LIBRARY_PATH:}$canonical_library_dir"
    done < <(printf '%s\n' "$SUBMIT_ORIGINAL_LD_LIBRARY_PATH" | tr ':' '\n')
fi
CLEAN_ENV=(env -i "PATH=/usr/bin:/bin" "LC_ALL=C")
for passthrough_variable in \
    HOME USER LOGNAME SHELL TMPDIR SLURM_CONF \
    RUSTUP_HOME CARGO_HOME RUSTUP_TOOLCHAIN \
    AGYFLOW_CARGO_REGISTRY_URL CARGO_REGISTRIES_CRATES_IO_PROTOCOL \
    CARGO_BUILD_TARGET HTTP_PROXY http_proxy HTTPS_PROXY https_proxy \
    ALL_PROXY all_proxy NO_PROXY no_proxy CARGO_HTTP_PROXY \
    CARGO_HTTP_CAINFO SSL_CERT_FILE SSL_CERT_DIR CURL_CA_BUNDLE; do
    if [[ -n "${!passthrough_variable:-}" ]]; then
        CLEAN_ENV+=("$passthrough_variable=${!passthrough_variable}")
    fi
done
if [[ -n "$SANITIZED_LD_LIBRARY_PATH" ]]; then
    CLEAN_ENV+=("LD_LIBRARY_PATH=$SANITIZED_LD_LIBRARY_PATH")
fi
CLEAN_ENV+=(
    "AGYFLOW_SOURCE_REVISION=$SOURCE_REVISION"
    "AGYFLOW_VERIFIER_SHA256=$VERIFIER_SHA256"
    "AGYFLOW_SUBMIT_ORIGINAL_PATH=$SUBMIT_ORIGINAL_PATH"
    "AGYFLOW_SUBMIT_ORIGINAL_LD_LIBRARY_PATH=$SUBMIT_ORIGINAL_LD_LIBRARY_PATH"
)
"${CLEAN_ENV[@]}" "$SBATCH_BIN" "$@" --export=ALL --chdir="$REPO_ROOT" "$SUBMIT_SCRIPT"
