#!/bin/bash
#SBATCH --job-name=agyflow-verify
#SBATCH --partition=qfree
#SBATCH --cpus-per-task=4
#SBATCH --mem=8G
#SBATCH --time=00:30:00
#SBATCH --output=target/slurm-%j.log

set -euo pipefail
ORIGINAL_PATH="${AGYFLOW_SUBMIT_ORIGINAL_PATH:-${PATH:-/usr/bin:/bin}}"
PATH=/usr/bin:/bin
export PATH
# Loader overrides would otherwise affect the verifier's own setup commands.
# Keep the caller spelling aside and re-admit only validated directories later.
ORIGINAL_LD_LIBRARY_PATH="${AGYFLOW_SUBMIT_ORIGINAL_LD_LIBRARY_PATH:-${LD_LIBRARY_PATH:-}}"
unset LD_LIBRARY_PATH
# Repository overrides must not redirect the verifier's Git discovery: all
# Git calls operate on explicit -C/cwd paths against REPO_ROOT.
unset GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR GIT_INDEX_FILE GIT_OBJECT_DIRECTORY \
    GIT_NAMESPACE GIT_CEILING_DIRECTORIES GIT_ALTERNATE_OBJECT_DIRECTORIES || true
GIT_BIN=/usr/bin/git
SHA256SUM_BIN=/usr/bin/sha256sum
AWK_BIN=/usr/bin/awk
READLINK_BIN=/usr/bin/readlink
for host_tool in "$GIT_BIN" "$SHA256SUM_BIN" "$AWK_BIN" "$READLINK_BIN"; do
    if [[ ! -x "$host_tool" ]]; then
        printf 'required trusted host tool is unavailable: %s\n' "$host_tool" >&2
        exit 1
    fi
done
export GIT_NO_REPLACE_OBJECTS=1
EXPECTED_VERIFIER_SHA256="${AGYFLOW_VERIFIER_SHA256:?Submit with scripts/submit_slurm_verify.sh to pin the verifier}"
ACTUAL_VERIFIER_SHA256="$("$SHA256SUM_BIN" "${BASH_SOURCE[0]}" | "$AWK_BIN" '{print $1}')"
if [[ "$ACTUAL_VERIFIER_SHA256" != "$EXPECTED_VERIFIER_SHA256" ]]; then
    printf '%s\n' "submitted verifier bytes differ from the pinned verifier" >&2
    exit 1
fi
printf 'verifier_script_sha256=%s\n' "$ACTUAL_VERIFIER_SHA256"
SOURCE_REVISION="${AGYFLOW_SOURCE_REVISION:?Submit with scripts/submit_slurm_verify.sh to pin the source revision}"
SOURCE_REVISION="$(
    GIT_NO_REPLACE_OBJECTS=1 GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
        "$GIT_BIN" rev-parse --verify "${SOURCE_REVISION}^{commit}"
)"
REPO_ROOT="$(
    GIT_NO_REPLACE_OBJECTS=1 GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
        "$GIT_BIN" rev-parse --show-toplevel
)"
export AGYFLOW_SOURCE_REVISION="$SOURCE_REVISION"
export AGYFLOW_REPO_ROOT="$REPO_ROOT"
export AGYFLOW_GIT_BIN="$GIT_BIN"

is_git_worktree() {
    local result
    if result="$(
        LC_ALL=C \
            GIT_CONFIG_NOSYSTEM=1 \
            GIT_CONFIG_GLOBAL=/dev/null \
            GIT_DISCOVERY_ACROSS_FILESYSTEM=1 \
            GIT_OPTIONAL_LOCKS=0 \
            "$GIT_BIN" -C "$1" rev-parse --is-inside-work-tree 2>&1
    )"; then
        return 0
    fi
    [[ "$result" != fatal:\ not\ a\ git\ repository* ]]
}

# A PATH directory is admitted only when every build tool it exposes resolves
# to a real executable outside the checkout and outside any Git worktree.
admits_tool_directory() {
    local tool tool_target
    for tool in \
        cargo cargo-clippy cargo-fmt rustup rustc rustdoc rustfmt clippy-driver \
        git cc gcc c++ g++ clang clang++ ar ld; do
        if [[ ! -x "$1/$tool" ]]; then
            continue
        fi
        tool_target="$("$READLINK_BIN" -f -- "$1/$tool")" || tool_target=""
        if [[ -z "$tool_target" || ! -x "$tool_target" ]]; then
            printf '%s\n' "rejecting tool directory: $1/$tool does not resolve to an executable" >&2
            return 1
        fi
        case "$tool_target" in
            "$REPO_ROOT"|"$REPO_ROOT"/*)
                printf '%s\n' "rejecting tool directory: $1/$tool resolves inside the checkout at $tool_target" >&2
                return 1
                ;;
        esac
        if is_git_worktree "$(dirname -- "$tool_target")"; then
            printf '%s\n' "rejecting tool directory: $1/$tool resolves inside a Git worktree at $tool_target" >&2
            return 1
        fi
    done
    return 0
}

SAFE_HOST_PATH=""
while IFS= read -r path_dir; do
    if [[ -z "$path_dir" || ! -d "$path_dir" ]]; then
        continue
    fi
    canonical_dir="$("$READLINK_BIN" -f -- "$path_dir")" || canonical_dir=""
    if [[ -z "$canonical_dir" || ! -d "$canonical_dir" ]]; then
        continue
    fi
    case "$canonical_dir" in
        "$REPO_ROOT"|"$REPO_ROOT"/*) continue ;;
    esac
    if is_git_worktree "$canonical_dir"; then
        continue
    fi
    case ":$SAFE_HOST_PATH:" in
        *":$canonical_dir:"*) ;;
        *) SAFE_HOST_PATH="${SAFE_HOST_PATH:+$SAFE_HOST_PATH:}$canonical_dir" ;;
    esac
done < <(printf '%s\n' "$ORIGINAL_PATH" | tr ':' '\n')
# Module-supplied toolchains and linkers may need shared libraries. Keep only
# entries that resolve outside the checkout and outside Git worktrees.
AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH=""
if [[ -n "${ORIGINAL_LD_LIBRARY_PATH:-}" ]]; then
    while IFS= read -r library_dir; do
        if [[ -z "$library_dir" || ! -d "$library_dir" ]]; then
            continue
        fi
        canonical_library_dir="$("$READLINK_BIN" -f -- "$library_dir")" \
            || canonical_library_dir=""
        if [[ -z "$canonical_library_dir" || ! -d "$canonical_library_dir" ]]; then
            continue
        fi
        case "$canonical_library_dir" in
            "$REPO_ROOT"|"$REPO_ROOT"/*)
                printf '%s\n' "rejecting toolchain library path inside the checkout: $canonical_library_dir" >&2
                continue
                ;;
        esac
        if is_git_worktree "$canonical_library_dir"; then
            printf '%s\n' "rejecting toolchain library path inside a Git worktree: $canonical_library_dir" >&2
            continue
        fi
        AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH="${AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH:+$AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH:}$canonical_library_dir"
    done < <(printf '%s\n' "$ORIGINAL_LD_LIBRARY_PATH" | tr ':' '\n')
fi
export AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH
TOOLCHAIN_LIBRARY_ENV=()
if [[ -n "$AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH" ]]; then
    TOOLCHAIN_LIBRARY_ENV+=("LD_LIBRARY_PATH=$AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH")
    printf 'toolchain_library_path=%s\n' "$AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH"
fi
# The filtered caller PATH is used only to discover the Python interpreter and
# toolchain binaries; verifier setup utilities stay on the fixed system PATH
# so unpinned checkout tools cannot execute before snapshot integrity passes.
PYTHON_DISCOVERY_PATH="${SAFE_HOST_PATH:+$SAFE_HOST_PATH:}/usr/bin:/bin"
PYTHON_BIN=""
python_discovery_failure="Python 3.11+ is required for Slurm verification"
while IFS= read -r discovery_dir; do
    if [[ -z "$discovery_dir" || ! -x "$discovery_dir/python3" ]]; then
        continue
    fi
    # Resolve and validate each interpreter with fixed host tools before the
    # first execution; a PATH entry may symlink into an unpinned checkout.
    candidate="$("$READLINK_BIN" -f -- "$discovery_dir/python3")" || candidate=""
    if [[ -z "$candidate" || ! -x "$candidate" ]]; then
        python_discovery_failure="python3 in $discovery_dir does not resolve to an executable"
        continue
    fi
    case "$candidate" in
        "$REPO_ROOT"|"$REPO_ROOT"/*)
            python_discovery_failure="python3 in $discovery_dir resolves inside the checkout"
            continue
            ;;
    esac
    if is_git_worktree "$(dirname -- "$candidate")"; then
        python_discovery_failure="python3 in $discovery_dir resolves inside a Git worktree"
        continue
    fi
    if [[ "${#TOOLCHAIN_LIBRARY_ENV[@]}" -gt 0 ]]; then
        if env "${TOOLCHAIN_LIBRARY_ENV[@]}" \
            "$candidate" -I -c 'import sys; raise SystemExit(0 if sys.version_info >= (3, 11) else 1)'; then
            PYTHON_BIN="$candidate"
            break
        fi
    elif "$candidate" -I -c 'import sys; raise SystemExit(0 if sys.version_info >= (3, 11) else 1)'; then
        PYTHON_BIN="$candidate"
        break
    fi
    python_discovery_failure="python3 at $candidate does not satisfy the Python 3.11+ requirement"
done < <(printf '%s\n' "$PYTHON_DISCOVERY_PATH" | tr ':' '\n')
if [[ -z "$PYTHON_BIN" ]]; then
    printf '%s\n' "$python_discovery_failure" >&2
    exit 1
fi
export AGYFLOW_PYTHON_BIN="$PYTHON_BIN"
printf 'python_interpreter=%s\n' "$PYTHON_BIN"
# The selected interpreter may need the validated loader path; every later
# Python and Rust command then inherits only those checked directories.
if [[ -n "$AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH" ]]; then
    export LD_LIBRARY_PATH="$AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH"
fi

hostname
printf 'source_revision=%s\n' "$SOURCE_REVISION"
RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
if [[ "$RUSTUP_HOME" != /* ]]; then
    RUSTUP_HOME="$REPO_ROOT/$RUSTUP_HOME"
fi
export RUSTUP_HOME
ORIGINAL_CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
if [[ "$ORIGINAL_CARGO_HOME" != /* ]]; then
    ORIGINAL_CARGO_HOME="$REPO_ROOT/$ORIGINAL_CARGO_HOME"
fi
export AGYFLOW_ORIGINAL_CARGO_HOME="$ORIGINAL_CARGO_HOME"
ORIGINAL_CARGO_HOME_CANONICAL="$("$READLINK_BIN" -f -- "$ORIGINAL_CARGO_HOME")" \
    || ORIGINAL_CARGO_HOME_CANONICAL=""
case "$ORIGINAL_CARGO_HOME_CANONICAL" in
    "$REPO_ROOT"|"$REPO_ROOT"/*)
        # Its config files would feed untracked checkout settings into the
        # pinned build, so the verifier refuses rather than reading them.
        printf '%s\n' "refusing a CARGO_HOME inside the checkout: $ORIGINAL_CARGO_HOME_CANONICAL" >&2
        exit 1
        ;;
esac
unset AGYFLOW_RUSTUP_TOOLCHAIN
AGYFLOW_CARGO_PATH=""
# The validated user toolchain keeps the highest precedence so a system Cargo
# cannot shadow the rustup-managed toolchain the verifier previously used.
HOME_CARGO_BIN="$("$READLINK_BIN" -f -- "$HOME/.cargo/bin" 2>/dev/null)" || HOME_CARGO_BIN=""
if [[ -n "$HOME_CARGO_BIN" && -d "$HOME_CARGO_BIN" ]]; then
    case "$HOME_CARGO_BIN" in
        "$REPO_ROOT"|"$REPO_ROOT"/*) HOME_CARGO_BIN="" ;;
    esac
    if [[ -n "$HOME_CARGO_BIN" ]] && is_git_worktree "$HOME_CARGO_BIN"; then
        HOME_CARGO_BIN=""
    fi
    if [[ -n "$HOME_CARGO_BIN" ]] && ! admits_tool_directory "$HOME_CARGO_BIN"; then
        HOME_CARGO_BIN=""
    fi
fi
if [[ -n "$HOME_CARGO_BIN" ]]; then
    AGYFLOW_CARGO_PATH="$HOME_CARGO_BIN"
fi
# Toolchain directories come from the filtered caller PATH (module-supplied
# toolchains stay usable), with every entry still passing the tool checks.
while IFS= read -r path_dir; do
    if [[ -z "$path_dir" || ! -d "$path_dir" ]]; then
        continue
    fi
    canonical_dir="$("$READLINK_BIN" -f -- "$path_dir")" || canonical_dir=""
    if [[ -z "$canonical_dir" || ! -d "$canonical_dir" ]]; then
        continue
    fi
    case "$canonical_dir" in
        "$REPO_ROOT"|"$REPO_ROOT"/*)
            # Live-checkout tools are not pinned inputs.
            continue
            ;;
    esac
    if admits_tool_directory "$canonical_dir"; then
        case ":$AGYFLOW_CARGO_PATH:" in
            *":$canonical_dir:"*) ;;
            *) AGYFLOW_CARGO_PATH="${AGYFLOW_CARGO_PATH:+$AGYFLOW_CARGO_PATH:}$canonical_dir" ;;
        esac
    fi
done < <(printf '%s\n' "$SAFE_HOST_PATH" | tr ':' '\n')
AGYFLOW_CARGO_PATH="${AGYFLOW_CARGO_PATH:+$AGYFLOW_CARGO_PATH:}/usr/bin:/bin"
export AGYFLOW_CARGO_PATH
printf 'isolated_cargo_path=%s\n' "$AGYFLOW_CARGO_PATH"
RUSTUP_ENV=()
CHECKOUT_REVISION="$(
    GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
        "$GIT_BIN" rev-parse --verify HEAD
)"
if [[ "$CHECKOUT_REVISION" != "$SOURCE_REVISION" ]]; then
    # The pinned commit and its archive are authoritative; a moved checkout
    # does not affect them, so record the difference and continue.
    printf 'checkout revision %s differs from submitted revision %s; verifying the pinned commit only\n' \
        "$CHECKOUT_REVISION" "$SOURCE_REVISION"
fi
TEMP_ROOT="$(
"$PYTHON_BIN" -I - <<'PY'
import os
import pathlib
import stat
import subprocess
import tempfile

uid = os.geteuid()
# Use only fixed, well-known scratch roots; inherited TMPDIR may point into
# production directories that mere ownership does not authorize for testing.
candidates = ["/tmp/opencode", "/tmp", "/var/tmp"]
seen = set()

def inside_git_repository(directory):
    result = subprocess.run(
        [os.environ["AGYFLOW_GIT_BIN"], "rev-parse", "--is-inside-work-tree"],
        cwd=directory,
        env={
            "PATH": "/usr/bin:/bin",
            "LC_ALL": "C",
            "GIT_OPTIONAL_LOCKS": "0",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_DISCOVERY_ACROSS_FILESYSTEM": "1",
        },
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        check=False,
    )
    if result.returncode == 0:
        return True
    return not result.stderr.startswith(b"fatal: not a git repository")

for candidate in candidates:
    if not candidate:
        continue
    requested = pathlib.Path(os.path.abspath(candidate))
    try:
        parent = requested.resolve(strict=True)
    except (OSError, RuntimeError):
        continue
    if parent != requested or parent in seen or not parent.is_dir():
        continue
    seen.add(parent)
    trusted = True
    for directory in (parent, *parent.parents):
        try:
            metadata = directory.lstat()
        except OSError:
            trusted = False
            break
        mode = metadata.st_mode
        owned_private = metadata.st_uid in (0, uid) and mode & 0o022 == 0
        root_sticky = (
            metadata.st_uid == 0
            and stat.S_ISDIR(mode)
            and mode & 0o1002 == 0o1002
        )
        if not stat.S_ISDIR(mode) or not (owned_private or root_sticky):
            trusted = False
            break
        if directory == pathlib.Path("/"):
            break
    if not trusted or any(
        os.path.lexists(directory / ".git")
        for directory in (parent, *parent.parents)
    ) or any(
        os.path.lexists(directory / ".cargo/config.toml")
        or os.path.lexists(directory / ".cargo/config")
        for directory in (parent, *parent.parents)
    ) or inside_git_repository(parent):
        continue
    try:
        with tempfile.TemporaryDirectory(prefix="agyflow-tmp-probe-", dir=parent) as temp:
            probe = pathlib.Path(temp) / ".exec-probe"
            probe.write_text("#!/bin/sh\nexit 0\n")
            probe.chmod(0o700)
            result = subprocess.run(
                [str(probe)],
                env={"PATH": "/usr/bin:/bin"},
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                check=False,
            )
            if result.returncode == 0:
                print(parent)
                break
    except OSError:
        continue
else:
    raise SystemExit("no trusted executable temporary directory is available")
PY
)"
export TMPDIR="$TEMP_ROOT"
printf 'temporary_root=%s\n' "$TEMP_ROOT"
# No working-tree status check: Git could run configured clean filters from the
# live checkout. The pinned commit archive and its integrity check are the
# authoritative source inputs.
printf '%s\n' "source_snapshot_policy=archive of pinned HEAD only; working tree and untracked files excluded"
PRIVATE_CARGO_HOME_TO_CLEAN=""
PRIVATE_CHECK_TARGET_TO_CLEAN=""
PRIVATE_RELEASE_TARGET_TO_CLEAN=""
SOURCE_SNAPSHOT_DIR="$(
    mktemp -d "$TEMP_ROOT/agyflow-source.XXXXXX"
)"
cleanup_private_resources() {
    local status=$?
    trap - EXIT
    for private_target in \
        "${PRIVATE_CHECK_TARGET_TO_CLEAN:-}" \
        "${PRIVATE_RELEASE_TARGET_TO_CLEAN:-}"; do
        [[ -z "$private_target" ]] && continue
        case "$private_target" in
            "$TEMP_ROOT"/agyflow-slurm-check.*|"$TEMP_ROOT"/agyflow-slurm-release.*)
                rm -rf -- "$private_target" || status=$?
                ;;
            *)
                printf '%s\n' "Refusing to remove unexpected private target path" >&2
                status=1
                ;;
        esac
    done
    if [[ -n "${SOURCE_SNAPSHOT_DIR:-}" ]]; then
        case "$SOURCE_SNAPSHOT_DIR" in
            "$TEMP_ROOT"/agyflow-source.*)
                rm -rf -- "$SOURCE_SNAPSHOT_DIR" || status=$?
                ;;
            *)
                printf '%s\n' "Refusing to remove unexpected source snapshot path" >&2
                status=1
                ;;
        esac
    fi
    if [[ -n "${PRIVATE_CARGO_HOME_TO_CLEAN:-}" ]]; then
        case "$PRIVATE_CARGO_HOME_TO_CLEAN" in
            "$TEMP_ROOT"/agyflow-cargo-home.*)
                rm -rf -- "$PRIVATE_CARGO_HOME_TO_CLEAN" || status=$?
                ;;
            *)
                printf '%s\n' "Refusing to remove unexpected private Cargo home" >&2
                status=1
                ;;
        esac
    fi
    exit "$status"
}
trap cleanup_private_resources EXIT
export AGYFLOW_SOURCE_SNAPSHOT_DIR="$SOURCE_SNAPSHOT_DIR"
# Materialize the pinned tree from its blobs and modes. `git archive` would
# honor export-ignore/export-subst rules and could omit tracked files.
"$PYTHON_BIN" -I - <<'PY'
import os
import pathlib
import subprocess

def precise_git_environment():
    """Isolated Git environment for plumbing calls on the pinned tree."""
    return {
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
        "GIT_OPTIONAL_LOCKS": "0",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": "/dev/null",
        "GIT_NO_REPLACE_OBJECTS": "1",
        "GIT_NO_LAZY_FETCH": "1",
        "GIT_DISCOVERY_ACROSS_FILESYSTEM": "1",
    }

snapshot = pathlib.Path(os.environ["AGYFLOW_SOURCE_SNAPSHOT_DIR"])
repository = os.environ["AGYFLOW_REPO_ROOT"]
revision = os.environ["AGYFLOW_SOURCE_REVISION"]
git = os.environ["AGYFLOW_GIT_BIN"]
tree = subprocess.run(
    [git, "ls-tree", "-rz", "--full-tree", revision],
    cwd=repository,
    env=precise_git_environment(),
    check=True,
    stdout=subprocess.PIPE,
).stdout
for record in tree.split(b"\0"):
    if not record:
        continue
    metadata, relative = record.split(b"\t", 1)
    mode, kind, object_id = metadata.decode("ascii").split(" ")
    if kind != "blob":
        raise SystemExit(
            f"unsupported non-blob tree entry: {os.fsdecode(relative)}"
        )
    if mode not in ("100644", "100755", "120000"):
        raise SystemExit(
            f"unsupported Git file mode {mode}: {os.fsdecode(relative)}"
        )
    target = snapshot / os.fsdecode(relative)
    target.parent.mkdir(parents=True, exist_ok=True)
    content = subprocess.run(
        [git, "cat-file", "blob", object_id],
        cwd=repository,
        env=precise_git_environment(),
        check=True,
        stdout=subprocess.PIPE,
    ).stdout
    if mode == "120000":
        os.symlink(os.fsdecode(content), target)
    else:
        target.write_bytes(content)
        target.chmod(0o755 if mode == "100755" else 0o644)
print("source_snapshot_materialized=exact pinned Git tree blobs")
PY
printf 'source_snapshot=%s\n' "$SOURCE_SNAPSHOT_DIR"
"$PYTHON_BIN" -I - <<'PY'
import os
import pathlib
import subprocess
import stat

snapshot = pathlib.Path(os.environ["AGYFLOW_SOURCE_SNAPSHOT_DIR"])
repository = os.environ["AGYFLOW_REPO_ROOT"]
revision = os.environ["AGYFLOW_SOURCE_REVISION"]
tree = subprocess.run(
    [os.environ["AGYFLOW_GIT_BIN"], "ls-tree", "-rz", "--full-tree", revision],
    cwd=repository,
    env={
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
        "GIT_OPTIONAL_LOCKS": "0",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": "/dev/null",
        "GIT_NO_REPLACE_OBJECTS": "1",
        "GIT_NO_LAZY_FETCH": "1",
        "GIT_DISCOVERY_ACROSS_FILESYSTEM": "1",
    },
    check=True,
    stdout=subprocess.PIPE,
).stdout
expected_files = {}
expected_directories = set()
for record in tree.split(b"\0"):
    if not record:
        continue
    metadata, relative = record.split(b"\t", 1)
    mode, kind, object_id = metadata.decode("ascii").split(" ")
    if kind != "blob":
        raise SystemExit(f"unsupported non-blob tree entry: {os.fsdecode(relative)}")
    if mode not in ("100644", "100755", "120000"):
        raise SystemExit(f"unsupported Git file mode {mode}: {os.fsdecode(relative)}")
    expected_files[relative] = (mode, object_id)
    components = relative.split(b"/")
    for index in range(1, len(components)):
        expected_directories.add(b"/".join(components[:index]))

actual_files = {}
actual_directories = set()
for root, directories, files in os.walk(snapshot, followlinks=False):
    root_path = pathlib.Path(root)
    for name in list(directories):
        path = root_path / name
        relative = os.fsencode(path.relative_to(snapshot).as_posix())
        if path.is_symlink():
            actual_files[relative] = path
            directories.remove(name)
        else:
            actual_directories.add(relative)
    for name in files:
        path = root_path / name
        actual_files[os.fsencode(path.relative_to(snapshot).as_posix())] = path

if set(actual_files) != set(expected_files):
    missing = set(expected_files) - set(actual_files)
    extra = set(actual_files) - set(expected_files)
    raise SystemExit(
        "snapshot paths differ from the pinned Git tree "
        f"(missing={len(missing)}, extra={len(extra)})"
    )
if actual_directories != expected_directories:
    missing = expected_directories - actual_directories
    extra = actual_directories - expected_directories
    raise SystemExit(
        "snapshot directories differ from the pinned Git tree "
        f"(missing={len(missing)}, extra={len(extra)})"
    )

for relative, (mode, object_id) in expected_files.items():
    path = actual_files[relative]
    metadata = path.lstat()
    content = subprocess.run(
        [os.environ["AGYFLOW_GIT_BIN"], "cat-file", "blob", object_id],
        cwd=repository,
        env={
            "PATH": "/usr/bin:/bin",
            "LC_ALL": "C",
            "GIT_OPTIONAL_LOCKS": "0",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_NO_REPLACE_OBJECTS": "1",
            "GIT_NO_LAZY_FETCH": "1",
            "GIT_DISCOVERY_ACROSS_FILESYSTEM": "1",
        },
        check=True,
        stdout=subprocess.PIPE,
    ).stdout
    if mode == "120000":
        if (
            not stat.S_ISLNK(metadata.st_mode)
            or os.fsencode(os.readlink(path)) != content
        ):
            raise SystemExit(
                f"snapshot symlink differs from the Git blob: {os.fsdecode(relative)}"
            )
        try:
            resolved_link = path.resolve(strict=True)
        except OSError as error:
            raise SystemExit(
                "snapshot symlink does not resolve inside the pinned tree: "
                f"{os.fsdecode(relative)}"
            ) from error
        if resolved_link != snapshot and snapshot not in resolved_link.parents:
            raise SystemExit(
                f"snapshot symlink escapes the pinned tree: {os.fsdecode(relative)}"
            )
    else:
        expected_executable = mode == "100755"
        actual_executable = bool(metadata.st_mode & 0o111)
        if (
            not stat.S_ISREG(metadata.st_mode)
            or actual_executable != expected_executable
            or path.read_bytes() != content
        ):
            raise SystemExit(
                f"snapshot file differs from the Git blob: {os.fsdecode(relative)}"
            )

print("source_snapshot_integrity=exact pinned Git tree")

config_dir = snapshot / ".cargo"
if os.path.lexists(config_dir):
    metadata = config_dir.lstat()
    if not stat.S_ISDIR(metadata.st_mode):
        raise SystemExit("pinned .cargo path must be a real directory")
for name in ("config.toml", "config"):
    path = config_dir / name
    if os.path.lexists(path) and not stat.S_ISREG(path.lstat().st_mode):
        raise SystemExit(f"pinned Cargo configuration must be a regular file: {path}")
PY
CARGO_TEST_HOME_DIR="$SOURCE_SNAPSHOT_DIR/.agyflow-test-home"
mkdir -p -- "$CARGO_TEST_HOME_DIR"
export CARGO_TEST_HOME_DIR
AGYFLOW_CARGO_BUILD_TARGET="${CARGO_BUILD_TARGET:-}"
export AGYFLOW_CARGO_BUILD_TARGET
RUSTUP_BIN="$(PATH="$AGYFLOW_CARGO_PATH" type -P rustup || true)"
CARGO_BIN="$(PATH="$AGYFLOW_CARGO_PATH" type -P cargo || true)"
RUSTC_BIN="$(PATH="$AGYFLOW_CARGO_PATH" type -P rustc || true)"
USES_RUSTUP_PROXY=false
for selected_binary in "$CARGO_BIN" "$RUSTC_BIN"; do
    if [[ -n "$RUSTUP_BIN" && -n "$selected_binary" && \
        "$RUSTUP_BIN" -ef "$selected_binary" ]]; then
        USES_RUSTUP_PROXY=true
        break
    fi
done
if [[ "$USES_RUSTUP_PROXY" == true ]]; then
    AGYFLOW_RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-}"
    if [[ -z "$AGYFLOW_RUSTUP_TOOLCHAIN" ]]; then
        # Always probe the pinned snapshot: live checkout toolchain files must
        # not influence selection. Directory overrides are supplied explicitly
        # through RUSTUP_TOOLCHAIN at submission time.
        AGYFLOW_RUSTUP_SELECTION="$(
            cd "$SOURCE_SNAPSHOT_DIR"
            env -i \
                "HOME=$CARGO_TEST_HOME_DIR" \
                "PATH=$AGYFLOW_CARGO_PATH" \
                "RUSTUP_HOME=$RUSTUP_HOME" \
                "${TOOLCHAIN_LIBRARY_ENV[@]}" \
                "LC_ALL=C" \
                "$RUSTUP_BIN" show active-toolchain
        )"
        AGYFLOW_RUSTUP_TOOLCHAIN="$(
            AGYFLOW_RUSTUP_SELECTION="$AGYFLOW_RUSTUP_SELECTION" \
            AGYFLOW_REPO_ROOT="$REPO_ROOT" \
            AGYFLOW_SOURCE_SNAPSHOT_DIR="$SOURCE_SNAPSHOT_DIR" \
            "$PYTHON_BIN" -I - <<'PY'
import os
import pathlib
import re
import stat

selection = os.environ["AGYFLOW_RUSTUP_SELECTION"].strip()
match = re.fullmatch(r"(\S+)(?: \((.*)\))?", selection)
if match is None:
    raise SystemExit("rustup returned an unrecognized active-toolchain selection")
toolchain, reason = match.groups()
if reason and reason.startswith("overridden by "):
    source = reason.removeprefix("overridden by ").strip()
    if len(source) >= 2 and source[0] == source[-1] and source[0] in ("'", '"'):
        source = source[1:-1]
    source_path = pathlib.Path(os.path.abspath(source))
    repository = pathlib.Path(os.environ["AGYFLOW_REPO_ROOT"]).resolve(strict=True)
    snapshot = pathlib.Path(os.environ["AGYFLOW_SOURCE_SNAPSHOT_DIR"]).resolve(strict=True)
    is_toolchain_name = source_path.name in (
        "rust-toolchain",
        "rust-toolchain.toml",
    )
    if is_toolchain_name and (
        source_path == snapshot or snapshot in source_path.parents
    ):
        # Selected from the pinned snapshot, whose bytes the integrity check
        # already verified.
        if not stat.S_ISREG(source_path.lstat().st_mode):
            raise SystemExit("pinned toolchain file is not a regular file")
    else:
        try:
            relative = source_path.relative_to(repository)
        except ValueError:
            relative = None
        is_toolchain_file = relative is not None and relative.name in (
            "rust-toolchain",
            "rust-toolchain.toml",
        )
        if is_toolchain_file:
            pinned_file = snapshot / relative
            try:
                source_metadata = source_path.lstat()
                metadata = pinned_file.lstat()
            except OSError as error:
                raise SystemExit(
                    "checkout toolchain file is absent from the pinned snapshot"
                ) from error
            if (
                not stat.S_ISREG(source_metadata.st_mode)
                or not stat.S_ISREG(metadata.st_mode)
                or pinned_file.read_bytes() != source_path.read_bytes()
            ):
                raise SystemExit(
                    "checkout toolchain file differs from the pinned snapshot"
                )
print(toolchain)
PY
        )"
    fi
    if [[ -z "$AGYFLOW_RUSTUP_TOOLCHAIN" ]]; then
        printf '%s\n' "Unable to resolve the selected checkout Rust toolchain" >&2
        exit 1
    fi
    export AGYFLOW_RUSTUP_TOOLCHAIN
    RUSTUP_ENV=("RUSTUP_TOOLCHAIN=$AGYFLOW_RUSTUP_TOOLCHAIN")
    printf 'rustup_toolchain=%s\n' "$AGYFLOW_RUSTUP_TOOLCHAIN"
    # The shims passed the PATH checks; validate the toolchain binaries the
    # shims actually launch so a development-checkout toolchain fails closed.
    for toolchain_tool in cargo rustc rustdoc; do
        toolchain_binary="$(
            if [[ "${#TOOLCHAIN_LIBRARY_ENV[@]}" -gt 0 ]]; then
                env "${TOOLCHAIN_LIBRARY_ENV[@]}" \
                    "$RUSTUP_BIN" which --toolchain "$AGYFLOW_RUSTUP_TOOLCHAIN" "$toolchain_tool" 2>/dev/null
            else
                "$RUSTUP_BIN" which --toolchain "$AGYFLOW_RUSTUP_TOOLCHAIN" "$toolchain_tool" 2>/dev/null
            fi
        )" || toolchain_binary=""
        if [[ -n "$toolchain_binary" ]]; then
            # Canonicalize before the location checks: a toolchain-side symlink
            # may point into the checkout or a Git worktree.
            toolchain_binary="$("$READLINK_BIN" -f -- "$toolchain_binary")" \
                || toolchain_binary=""
        fi
        if [[ -z "$toolchain_binary" || ! -x "$toolchain_binary" ]]; then
            printf '%s\n' "unable to resolve the selected toolchain binary: $toolchain_tool" >&2
            exit 1
        fi
        case "$toolchain_binary" in
            "$REPO_ROOT"|"$REPO_ROOT"/*)
                printf '%s\n' "refusing a toolchain binary inside the checkout: $toolchain_binary" >&2
                exit 1
                ;;
        esac
        if is_git_worktree "$(dirname -- "$toolchain_binary")"; then
            printf '%s\n' "refusing a toolchain binary inside a Git worktree: $toolchain_binary" >&2
            exit 1
        fi
        if [[ "$toolchain_tool" == cargo ]]; then
            TOOLCHAIN_BIN_DIR="$(dirname -- "$toolchain_binary")"
        fi
    done
    # `cargo fmt` and `cargo clippy` run these binaries from the same toolchain
    # bin directory, so they need the identical location checks.
    for toolchain_tool in rustfmt cargo-fmt cargo-clippy clippy-driver; do
        toolchain_binary="$TOOLCHAIN_BIN_DIR/$toolchain_tool"
        if [[ ! -e "$toolchain_binary" ]]; then
            continue
        fi
        toolchain_binary="$("$READLINK_BIN" -f -- "$toolchain_binary")" \
            || toolchain_binary=""
        if [[ -z "$toolchain_binary" || ! -x "$toolchain_binary" ]]; then
            printf '%s\n' "refusing an unusable toolchain binary: $toolchain_tool" >&2
            exit 1
        fi
        case "$toolchain_binary" in
            "$REPO_ROOT"|"$REPO_ROOT"/*)
                printf '%s\n' "refusing a toolchain binary inside the checkout: $toolchain_binary" >&2
                exit 1
                ;;
        esac
        if is_git_worktree "$(dirname -- "$toolchain_binary")"; then
            printf '%s\n' "refusing a toolchain binary inside a Git worktree: $toolchain_binary" >&2
            exit 1
        fi
    done
    printf '%s\n' "rustup_toolchain_binary_validation=cargo rustc rustdoc outside the checkout and Git worktrees"
else
    unset AGYFLOW_RUSTUP_TOOLCHAIN
    RUSTUP_ENV=()
    printf '%s\n' "rustup_toolchain=not-needed; selected cargo and rustc are standalone binaries"
fi
# Probe the host triple only after the selected toolchain was validated, and
# from the pinned snapshot with the same toolchain environment as the build.
AGYFLOW_HOST_TRIPLE="$(
    cd "$SOURCE_SNAPSHOT_DIR"
    env -i \
        "HOME=$CARGO_TEST_HOME_DIR" \
        "PATH=$AGYFLOW_CARGO_PATH" \
        "RUSTUP_HOME=$RUSTUP_HOME" \
        "${RUSTUP_ENV[@]}" \
        "${TOOLCHAIN_LIBRARY_ENV[@]}" \
        "LC_ALL=C" \
        rustc -vV 2>/dev/null | "$AWK_BIN" '/^host: / {print $2}'
)" || AGYFLOW_HOST_TRIPLE=""
export AGYFLOW_HOST_TRIPLE
printf 'rustc_host_triple=%s\n' "${AGYFLOW_HOST_TRIPLE:-UNVERIFIED}"
cd "$SOURCE_SNAPSHOT_DIR"
PRIVATE_CARGO_HOME_TO_CLEAN=""
PRIVATE_CARGO_HOME_TO_CLEAN="$(mktemp -d "$TEMP_ROOT/agyflow-cargo-home.XXXXXX")"
mkdir -p -- "$PRIVATE_CARGO_HOME_TO_CLEAN"
SHARED_CARGO_CACHE_LOCKS=true
cargo_home_canonical="$("$READLINK_BIN" -f -- "$ORIGINAL_CARGO_HOME")" || cargo_home_canonical=""
case "$cargo_home_canonical" in
    "$REPO_ROOT"|"$REPO_ROOT"/*)
        # A Cargo home inside the checkout would feed live, untracked bytes
        # into the pinned build.
        SHARED_CARGO_CACHE_LOCKS=false
        ;;
esac
if [[ "$SHARED_CARGO_CACHE_LOCKS" == true ]]; then
    for cache in registry git; do
        if [[ -d "$ORIGINAL_CARGO_HOME/$cache" ]]; then
            cache_canonical="$("$READLINK_BIN" -f -- "$ORIGINAL_CARGO_HOME/$cache")" \
                || cache_canonical=""
            case "$cache_canonical" in
                "$REPO_ROOT"|"$REPO_ROOT"/*)
                    SHARED_CARGO_CACHE_LOCKS=false
                    break
                    ;;
            esac
        fi
    done
fi
for lock in .package-cache .package-cache-mutate; do
    if [[ ! -f "$ORIGINAL_CARGO_HOME/$lock" || -L "$ORIGINAL_CARGO_HOME/$lock" ]]; then
        SHARED_CARGO_CACHE_LOCKS=false
    fi
done
if [[ "$SHARED_CARGO_CACHE_LOCKS" == true ]]; then
    # Sharing a cache exposes everything beneath it, so nested symlinks that
    # resolve into the live checkout would feed unpinned files to Cargo.
    CARGO_CACHE_CHECKOUT_LINKS="$(
        AGYFLOW_CACHE_ROOTS="$ORIGINAL_CARGO_HOME/registry:$ORIGINAL_CARGO_HOME/git" \
        AGYFLOW_REPO_ROOT="$REPO_ROOT" \
            "$PYTHON_BIN" -I - <<'PY'
import os
import pathlib

repository = pathlib.Path(os.environ["AGYFLOW_REPO_ROOT"]).resolve(strict=True)
found = False
for root in os.environ["AGYFLOW_CACHE_ROOTS"].split(":"):
    if not root or not os.path.isdir(root):
        continue
    for directory, directories, files in os.walk(root, followlinks=False):
        for name in directories:
            path = pathlib.Path(directory) / name
            if path.is_symlink():
                # The scan cannot see through a linked directory, so any such
                # link forces the private copy before Cargo can use it.
                found = True
                continue
        for name in files:
            path = pathlib.Path(directory) / name
            if not path.is_symlink():
                continue
            try:
                target = path.resolve(strict=True)
            except OSError:
                continue
            if target == repository or repository in target.parents:
                found = True
print("true" if found else "false")
PY
    )"
    if [[ "$CARGO_CACHE_CHECKOUT_LINKS" == true ]]; then
        printf '%s\n' "cargo cache contains links into the checkout; using a private copy" >&2
        SHARED_CARGO_CACHE_LOCKS=false
    fi
fi
if [[ "$SHARED_CARGO_CACHE_LOCKS" == true ]]; then
    for cache in registry git; do
        if [[ -d "$ORIGINAL_CARGO_HOME/$cache" ]]; then
            ln -s -- "$ORIGINAL_CARGO_HOME/$cache" "$PRIVATE_CARGO_HOME_TO_CLEAN/$cache"
        fi
    done
    for lock in .package-cache .package-cache-mutate; do
        ln -s -- "$ORIGINAL_CARGO_HOME/$lock" "$PRIVATE_CARGO_HOME_TO_CLEAN/$lock"
    done
    CARGO_CACHE_MODE="shared cache with common Cargo lock files"
else
    for cache in registry git; do
        cache_path="$ORIGINAL_CARGO_HOME/$cache"
        if [[ ! -d "$cache_path" ]]; then
            continue
        fi
        if [[ -L "$cache_path" ]]; then
            cache_source="$(readlink -f -- "$cache_path")" || cache_source=""
            if [[ -z "$cache_source" || ! -d "$cache_source" ]]; then
                printf '%s\n' "unable to resolve the shared Cargo cache: $cache_path" >&2
                exit 1
            fi
        else
            cache_source="$cache_path"
        fi
        cache_source_canonical="$("$READLINK_BIN" -f -- "$cache_source")" \
            || cache_source_canonical=""
        case "$cache_source_canonical" in
            "$REPO_ROOT"|"$REPO_ROOT"/*)
                printf '%s\n' "cargo_cache_bootstrap=checkout-local cache $cache excluded from the pinned build"
                continue
                ;;
        esac
        mkdir -p -- "$PRIVATE_CARGO_HOME_TO_CLEAN/$cache"
        cp -R --no-dereference --preserve=all \
            "$cache_source/." "$PRIVATE_CARGO_HOME_TO_CLEAN/$cache/"
        AGYFLOW_CACHE_COPY="$PRIVATE_CARGO_HOME_TO_CLEAN/$cache" \
            "$PYTHON_BIN" -I - <<'PY'
import os
import pathlib

cache_copy = pathlib.Path(os.environ["AGYFLOW_CACHE_COPY"])
for root, directories, files in os.walk(cache_copy, followlinks=False):
    root_path = pathlib.Path(root)
    for name in list(directories):
        path = root_path / name
        if path.is_symlink():
            path.unlink()
            directories.remove(name)
    for name in files:
        path = root_path / name
        if path.is_symlink():
            path.unlink()
PY
    done
    CARGO_CACHE_MODE="job-private cache copy (shared Cargo lock files unavailable)"
fi
export PRIVATE_CARGO_HOME_TO_CLEAN
CARGO_REGISTRY_SETTINGS="$(
    "$PYTHON_BIN" -I - <<'PY'
import os
import pathlib
import tomllib
import urllib.parse

original_cargo_home = pathlib.Path(os.environ["AGYFLOW_ORIGINAL_CARGO_HOME"])
cargo_home = pathlib.Path(os.environ["PRIVATE_CARGO_HOME_TO_CLEAN"])

def toml_string(value):
    encoded = ['"']
    for char in value:
        if char == '"':
            encoded.append('\\"')
        elif char == "\\":
            encoded.append("\\\\")
        elif char == "\b":
            encoded.append("\\b")
        elif char == "\t":
            encoded.append("\\t")
        elif char == "\n":
            encoded.append("\\n")
        elif char == "\f":
            encoded.append("\\f")
        elif char == "\r":
            encoded.append("\\r")
        elif ord(char) < 0x20 or char == "\x7f":
            encoded.append(f"\\u{ord(char):04X}")
        else:
            encoded.append(char)
    encoded.append('"')
    return "".join(encoded)

def registry_host(url):
    if not isinstance(url, str):
        return None
    parsed = urllib.parse.urlsplit(url.removeprefix("sparse+"))
    if parsed.scheme != "https" or not parsed.hostname:
        return None
    if (
        parsed.username
        or parsed.password
        or parsed.query
        or parsed.fragment
        or "\n" in url
        or "\r" in url
    ):
        return None
    return parsed.hostname

def is_default_crates_io(url):
    if not isinstance(url, str):
        return False
    parsed = urllib.parse.urlsplit(url.removeprefix("sparse+"))
    if (
        parsed.scheme != "https"
        or parsed.username
        or parsed.password
        or parsed.query
        or parsed.fragment
        or not parsed.hostname
    ):
        return False
    try:
        port = parsed.port
    except ValueError:
        return False
    if port is not None:
        return False
    path = parsed.path.rstrip("/")
    host = parsed.hostname.lower()
    return (host == "index.crates.io" and path == "") or (
        host == "github.com" and path == "/rust-lang/crates.io-index"
    )

configured_url = None
configured_local_source = None
configured_protocol = None
configured_source_name = None
scalar_build_target = None
array_build_targets = []
configured_sources = {}
configured_registries = {}
source_origins = {}

def effective_config_file(directory, allow_config_symlinks):
    """Return a config path Cargo would read; pinned snapshot links fail closed."""
    legacy = directory / ".cargo/config"
    toml_path = directory / ".cargo/config.toml"
    for candidate in (legacy, toml_path):
        if not os.path.lexists(candidate):
            continue
        if allow_config_symlinks:
            try:
                resolved = candidate.resolve(strict=True)
            except OSError as error:
                raise SystemExit(
                    f"unable to resolve an ancestor Cargo configuration: {candidate}"
                ) from error
            if not resolved.is_file():
                raise SystemExit(
                    f"ancestor Cargo configuration is not a regular file: {candidate}"
                )
            return candidate
        if not candidate.is_symlink() and candidate.is_file():
            return candidate
    return None

# Cargo home settings have the lowest precedence; each checkout ancestor
# overrides the ones above it, so they are merged outermost first.
legacy_config = original_cargo_home / "config"
preferred_config = (
    legacy_config
    if os.path.lexists(legacy_config)
    else original_cargo_home / "config.toml"
)
config_paths = [preferred_config] if os.path.lexists(preferred_config) else []
# Repository-level settings come from the verified snapshot; ancestor
# directories are host-level inputs the checkout build would also inherit.
snapshot = pathlib.Path(os.environ["AGYFLOW_SOURCE_SNAPSHOT_DIR"])
repository = pathlib.Path(os.environ["AGYFLOW_REPO_ROOT"])
checkout_directories = [
    *((directory, True) for directory in reversed(list(repository.parents))),
    (snapshot, False),
]
for checkout_directory, allow_config_symlinks in checkout_directories:
    checkout_config = effective_config_file(
        checkout_directory, allow_config_symlinks
    )
    if checkout_config is not None:
        config_paths.append(checkout_config)
for config_path in config_paths:
    config_origin = config_path.parent.parent
    try:
        resolved_config = config_path.resolve(strict=True)
    except OSError as error:
        raise SystemExit(
            f"unable to resolve the Cargo configuration Cargo would use: {config_path}"
        ) from error
    if resolved_config == repository or repository in resolved_config.parents:
        # Reading through a host symlink into the live checkout would let
        # untracked settings steer a supposedly pinned build.
        raise SystemExit(
            "host Cargo configuration resolves inside the live checkout: "
            f"{config_path} -> {resolved_config}"
        )
    try:
        config = tomllib.loads(resolved_config.read_text())
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise SystemExit(
            f"unable to read the Cargo configuration Cargo would use: {config_path}"
        ) from error
    sources = config.get("source", {})
    if isinstance(sources, dict):
        for source_name, source_config in sources.items():
            if isinstance(source_config, dict):
                configured_sources.setdefault(source_name, {}).update(source_config)
                origins = source_origins.setdefault(source_name, {})
                for key in ("directory", "local-registry"):
                    if isinstance(source_config.get(key), str):
                        origins[key] = config_origin
    build = config.get("build", {})
    if isinstance(build, dict) and "target" in build:
        target_value = build["target"]
        if isinstance(target_value, str):
            # Scalar settings override lower-precedence layers.
            scalar_build_target = target_value
        elif isinstance(target_value, list):
            # Arrays are joined across layers, so keep every contribution.
            array_build_targets.extend(target_value)
    registries = config.get("registries", {})
    if isinstance(registries, dict):
        for registry_name, registry_config in registries.items():
            if isinstance(registry_config, dict):
                configured_registries.setdefault(registry_name, {}).update(
                    registry_config
                )
    crates_io_registry = registries.get("crates-io", {}) if isinstance(registries, dict) else {}
    if isinstance(crates_io_registry, dict):
        protocol = crates_io_registry.get("protocol")
        if isinstance(protocol, str):
            # Later (higher-precedence) config layers override earlier ones.
            configured_protocol = protocol

crates_io = configured_sources.get("crates-io", {})
configured_url = crates_io.get("registry")
if isinstance(configured_url, str):
    configured_source_name = "crates-io"
if configured_url is not None and not isinstance(configured_url, str):
    raise SystemExit("Cargo source registry must be a URL string")
replacement = crates_io.get("replace-with")
if replacement is not None and not isinstance(replacement, str):
    raise SystemExit("Cargo source replacement must be a source name")
if replacement:
    def resolve_source_chain(start_name):
        visited = set()
        name = start_name
        while True:
            if name in visited:
                raise SystemExit("Cargo source replacement chain contains a cycle")
            visited.add(name)
            source_config = configured_sources.get(name)
            if source_config is None:
                named_registry = configured_registries.get(name)
                if named_registry is not None:
                    index = named_registry.get("index")
                    if isinstance(index, str):
                        return ("registry", None, index, name)
                    raise SystemExit(
                        f"named Cargo registry has no string index: {name}"
                    )
                raise SystemExit(f"Cargo source replacement target is undefined: {name}")
            # Cargo follows a replacement before interpreting the terminal
            # source, so a source with both replace-with and a local path uses
            # the redirect target.
            next_replacement = source_config.get("replace-with")
            if next_replacement is not None:
                if not isinstance(next_replacement, str):
                    raise SystemExit("Cargo source replacement must be a source name")
                name = next_replacement
                continue
            for key in ("directory", "local-registry"):
                if isinstance(source_config.get(key), str):
                    return ("local", key, source_config[key], name)
            registry_url = source_config.get("registry")
            if isinstance(registry_url, str):
                return ("registry", None, registry_url, name)
            raise SystemExit(f"Cargo source replacement target defines no usable source: {name}")

    def snapshot_mapped_source(spelled_path, unavailable_message):
        mapped = snapshot / spelled_path.relative_to(repository)
        try:
            resolved = mapped.resolve(strict=True)
        except OSError as error:
            raise SystemExit(f"{unavailable_message}: {mapped}") from error
        if (
            resolved != snapshot
            and snapshot not in resolved.parents
        ):
            raise SystemExit(
                "configured local Cargo source escapes the pinned snapshot"
            )
        return resolved

    chain_kind, chain_key, chain_value, chain_name = resolve_source_chain(replacement)
    if chain_kind == "local":
        source_origin = source_origins.get(chain_name, {}).get(
            chain_key, original_cargo_home.parent
        )
        local_source_path = pathlib.Path(chain_value)
        if source_origin == snapshot:
            # Snapshot-declared paths resolve inside the pinned snapshot;
            # checkout-spelled paths map back before following any symlinks.
            mapped = (
                local_source_path
                if local_source_path.is_absolute()
                else snapshot / local_source_path
            )
            if mapped.is_absolute() and mapped.is_relative_to(repository):
                local_source_path = snapshot_mapped_source(
                    mapped,
                    "configured local Cargo source is unavailable in the "
                    "pinned snapshot",
                )
            else:
                try:
                    local_source_path = mapped.resolve(strict=True)
                except OSError as error:
                    raise SystemExit(
                        "configured local Cargo source is unavailable in the "
                        f"pinned snapshot: {mapped}"
                    ) from error
                if (
                    local_source_path != snapshot
                    and snapshot not in local_source_path.parents
                ):
                    raise SystemExit(
                        "configured local Cargo source escapes the pinned snapshot"
                    )
        else:
            if not local_source_path.is_absolute():
                local_source_path = source_origin / local_source_path
            if (
                local_source_path.is_absolute()
                and local_source_path.is_relative_to(repository)
            ):
                # Spelled under the live checkout: map into the pinned
                # snapshot without touching the live tree, because a sparse
                # checkout may not have the directory materialized.
                local_source_path = snapshot_mapped_source(
                    local_source_path,
                    "configured local Cargo source is unavailable in the "
                    "pinned snapshot",
                )
            else:
                try:
                    resolved = local_source_path.resolve(strict=True)
                except OSError as error:
                    raise SystemExit(
                        f"configured local Cargo source is unavailable: {local_source_path}"
                    ) from error
                if (
                    resolved == repository
                    or repository in resolved.parents
                ):
                    # Resolved into the live checkout through host
                    # indirection; only pinned snapshot bytes may satisfy it.
                    local_source_path = snapshot_mapped_source(
                        resolved,
                        "configured local Cargo source is unavailable in the "
                        "pinned snapshot",
                    )
                else:
                    local_source_path = resolved
        if not local_source_path.is_dir():
            raise SystemExit("configured local Cargo source is not a directory")
        # Even an external source directory can hide checkout bytes behind a
        # nested symlink, so scan the tree before handing it to Cargo. A
        # directory link is rejected outright: this scan does not traverse it.
        for source_directory, source_directories, source_files in os.walk(
            local_source_path, followlinks=False
        ):
            for name in source_directories:
                entry = pathlib.Path(source_directory) / name
                if entry.is_symlink():
                    raise SystemExit(
                        "configured local Cargo source contains a directory "
                        f"symlink: {entry}"
                    )
            for name in source_files:
                entry = pathlib.Path(source_directory) / name
                if not entry.is_symlink():
                    continue
                try:
                    entry_target = entry.resolve(strict=True)
                except OSError:
                    continue
                if (
                    entry_target == repository
                    or repository in entry_target.parents
                ):
                    raise SystemExit(
                        "configured local Cargo source contains a link into "
                        f"the live checkout: {entry}"
                    )
        configured_local_source = (chain_key, local_source_path)
    else:
        configured_url = chain_value
        configured_source_name = chain_name

protocol_override = os.environ.get("CARGO_REGISTRIES_CRATES_IO_PROTOCOL")
effective_protocol = protocol_override or configured_protocol
if effective_protocol not in (None, "git", "sparse"):
    raise SystemExit("crates.io protocol must be either 'git' or 'sparse'")

def target_is_host_only(value):
    host_targets = {"host-tuple"}
    host_triple = os.environ.get("AGYFLOW_HOST_TRIPLE", "").strip()
    if host_triple:
        host_targets.add(host_triple)
    if isinstance(value, str):
        return value in host_targets
    if isinstance(value, list) and value:
        return all(item in host_targets for item in value)
    return False

environment_target = os.environ.get("AGYFLOW_CARGO_BUILD_TARGET", "").strip()
if environment_target:
    # Cargo's environment override takes precedence over configuration, so it
    # alone decides the effective target when set.
    if not target_is_host_only(environment_target):
        raise SystemExit(
            "CARGO_BUILD_TARGET selects a non-host build target, which the "
            "verifier does not exercise"
        )
elif (scalar_build_target is not None and not target_is_host_only(
    scalar_build_target
)) or any(
    not target_is_host_only(value) for value in array_build_targets
):
    # The generated config keeps only registry settings, so a pinned
    # non-host target would silently build the host instead.
    raise SystemExit(
        "pinned Cargo configuration selects a non-host build target, which "
        "the verifier does not exercise"
    )

def registry_protocol(url):
    if url.startswith("sparse+"):
        return "sparse"
    if is_default_crates_io(url):
        # The built-in crates.io source serves index.crates.io over the sparse
        # protocol and the GitHub mirror over the Git protocol.
        parsed = urllib.parse.urlsplit(url.removeprefix("sparse+"))
        return "sparse" if parsed.hostname.lower() == "index.crates.io" else "git"
    return "git"

override_url = os.environ.get("AGYFLOW_CARGO_REGISTRY_URL")
if override_url:
    if registry_host(override_url) is None:
        raise SystemExit(
            "AGYFLOW_CARGO_REGISTRY_URL must be a credential-free HTTPS URL"
        )
    if configured_local_source is not None:
        raise SystemExit(
            "AGYFLOW_CARGO_REGISTRY_URL conflicts with a configured local Cargo source"
        )
    if (
        configured_url
        and not is_default_crates_io(configured_url)
        and is_default_crates_io(override_url)
    ):
        raise SystemExit(
            "AGYFLOW_CARGO_REGISTRY_URL selects crates.io but the pinned Cargo "
            "configuration redirects crates.io to a different registry"
        )
    derived_protocol = registry_protocol(override_url)
    if effective_protocol is not None and effective_protocol != derived_protocol:
        raise SystemExit(
            "AGYFLOW_CARGO_REGISTRY_URL conflicts with the configured crates.io protocol"
        )
    effective_protocol = derived_protocol
    selected_url = override_url
elif configured_url:
    # An explicitly configured source is honored even when its cache is cold;
    # the online bootstrap may populate it and offline validation fails closed.
    if effective_protocol is None:
        effective_protocol = registry_protocol(configured_url)
    selected_url = configured_url
else:
    # Without an explicit configuration, keep Cargo's default source; stale
    # cache directory names must not switch the verifier to a guessed mirror.
    selected_url = None
if effective_protocol is None and selected_url:
    effective_protocol = registry_protocol(selected_url)

lines = ["[net]", "git-fetch-with-cli = true", "offline = true", ""]
label = "crates.io default"
if configured_local_source is not None:
    source_key, source_path = configured_local_source
    lines = [
        "[source.crates-io]",
        'replace-with = "agyflow-configured-local-source"',
        "",
        "[source.agyflow-configured-local-source]",
        f"{source_key} = {toml_string(str(source_path))}",
        "",
        "[net]",
        "git-fetch-with-cli = true",
        "offline = true",
        "",
    ]
    label = f"local {source_key}"
elif selected_url and (
    not is_default_crates_io(selected_url)
    or (
        not override_url
        and configured_source_name not in (None, "crates-io")
    )
):
    host = registry_host(selected_url)
    if host is None:
        raise SystemExit("selected Cargo registry must be a credential-free HTTPS URL")
    source_name = configured_source_name or "agyflow-selected-registry"
    if source_name == "crates-io":
        lines = [
            "[source.crates-io]",
            f"registry = {toml_string(selected_url)}",
            "",
            "[net]",
            "git-fetch-with-cli = true",
            "offline = true",
            "",
        ]
    else:
        lines = [
            "[source.crates-io]",
            f"replace-with = {toml_string(source_name)}",
            "",
            f"[source.{toml_string(source_name)}]",
            f"registry = {toml_string(selected_url)}",
            "",
            "[net]",
            "git-fetch-with-cli = true",
            "offline = true",
            "",
        ]
    label = host
lines = ["[cache]", 'auto-clean-frequency = "never"', "", *lines]
if effective_protocol is not None:
    lines = [
        "[registries.crates-io]",
        f"protocol = {toml_string(effective_protocol)}",
        "",
        *lines,
    ]
(cargo_home / "config.toml").write_text("\n".join(lines))
print(label)
if effective_protocol:
    print(effective_protocol)
PY
)"
CARGO_REGISTRY_LABEL="${CARGO_REGISTRY_SETTINGS%%$'\n'*}"
CARGO_CONFIG_FILE="$PRIVATE_CARGO_HOME_TO_CLEAN/config.toml"
CARGO_CONFIG_ARGS=(--config "$CARGO_CONFIG_FILE")
for pinned_cargo_config in \
    "$SOURCE_SNAPSHOT_DIR/.cargo/config" \
    "$SOURCE_SNAPSHOT_DIR/.cargo/config.toml"; do
    if [[ -e "$pinned_cargo_config" || -L "$pinned_cargo_config" ]]; then
        rm -- "$pinned_cargo_config"
    fi
done
if [[ -d "$SOURCE_SNAPSHOT_DIR/.cargo" ]]; then
    rmdir --ignore-fail-on-non-empty "$SOURCE_SNAPSHOT_DIR/.cargo"
fi
printf '%s\n' "cargo_configuration_policy=isolated home; only selected registry and target-directory settings retained"
if [[ "$CARGO_REGISTRY_SETTINGS" == *$'\n'* ]]; then
    CARGO_REGISTRY_PROTOCOL="${CARGO_REGISTRY_SETTINGS#*$'\n'}"
else
    CARGO_REGISTRY_PROTOCOL="unspecified"
fi
printf 'cargo_registry_source=%s\n' "$CARGO_REGISTRY_LABEL"
printf 'cargo_registry_protocol=%s\n' "$CARGO_REGISTRY_PROTOCOL"
PUBLISHED_ARTIFACT_ROOT="$(
    AGYFLOW_REPO_ROOT="$REPO_ROOT" "$PYTHON_BIN" -I - <<'PY'
import os
import pathlib
import stat

repository = pathlib.Path(os.environ["AGYFLOW_REPO_ROOT"]).resolve(strict=True)
artifact_root = repository / ".agyflow-verified-artifacts"
try:
    metadata = artifact_root.lstat()
except FileNotFoundError:
    try:
        artifact_root.mkdir(mode=0o700)
    except FileExistsError:
        pass
    metadata = artifact_root.lstat()
if (
    not stat.S_ISDIR(metadata.st_mode)
    or metadata.st_uid != os.geteuid()
    or metadata.st_mode & 0o022
):
    raise SystemExit("verified artifact root must be a private user-owned directory")
try:
    resolved = artifact_root.resolve(strict=True)
except OSError as error:
    raise SystemExit("persistent artifact root is unavailable") from error
if resolved != artifact_root or resolved.parent != repository:
    raise SystemExit("verified artifact root must be a canonical checkout directory")
print(resolved)
PY
)"
export PUBLISHED_ARTIFACT_ROOT
printf 'verified_artifact_root=%s\n' "$PUBLISHED_ARTIFACT_ROOT"
printf 'cargo_cache_mode=%s\n' "$CARGO_CACHE_MODE"
printf '%s\n' "cargo_environment=isolated HOME and CARGO_HOME; pinned snapshot config; inherited flags and wrappers cleared"
CARGO_ENV_BASE=(
    env -i
    "HOME=$CARGO_TEST_HOME_DIR"
    "PATH=$AGYFLOW_CARGO_PATH"
    "RUSTUP_HOME=$RUSTUP_HOME"
    "${RUSTUP_ENV[@]}"
    "${TOOLCHAIN_LIBRARY_ENV[@]}"
    "CARGO_HOME=$PRIVATE_CARGO_HOME_TO_CLEAN"
    "GIT_CONFIG_NOSYSTEM=1"
    "GIT_CONFIG_GLOBAL=/dev/null"
    "GIT_NO_REPLACE_OBJECTS=1"
    "TMPDIR=$TEMP_ROOT"
    "LC_ALL=C"
)
CARGO_ENV=("${CARGO_ENV_BASE[@]}" "CARGO_NET_OFFLINE=true")
# The online cache-miss retry is the only command that may carry approved
# network settings; build and test environments stay isolated from them.
ONLINE_FETCH_ENV=("${CARGO_ENV_BASE[@]}" "CARGO_NET_OFFLINE=false")
for network_variable in \
    HTTP_PROXY http_proxy HTTPS_PROXY https_proxy ALL_PROXY all_proxy \
    NO_PROXY no_proxy CARGO_HTTP_PROXY CARGO_HTTP_CAINFO \
    SSL_CERT_FILE SSL_CERT_DIR CURL_CA_BUNDLE; do
    if [[ -n "${!network_variable:-}" ]]; then
        ONLINE_FETCH_ENV+=("$network_variable=${!network_variable}")
    fi
done
"${CARGO_ENV[@]}" rustc --version
printf '%s\n' "cargo_cache_bootstrap=check locked dependencies offline first; network is used only on cache miss"
if "${CARGO_ENV[@]}" cargo "${CARGO_CONFIG_ARGS[@]}" fetch --locked --offline; then
    printf 'cargo_cache_bootstrap=warm cache satisfied the locked dependencies\n'
elif "${ONLINE_FETCH_ENV[@]}" \
    cargo "${CARGO_CONFIG_ARGS[@]}" --config net.offline=false fetch --locked; then
    printf 'cargo_cache_bootstrap=fetched locked dependencies with approved network settings\n'
else
    printf '%s\n' "cargo fetch failed; validating the warm cache against the lockfile" >&2
    if ! "${CARGO_ENV[@]}" cargo "${CARGO_CONFIG_ARGS[@]}" tree \
        --locked --offline > /dev/null; then
        printf '%s\n' "locked dependencies are neither cached nor fetchable; verification blocked" >&2
        exit 1
    fi
    printf 'cargo_cache_bootstrap=warm cache satisfied the locked dependencies\n'
fi
PRIVATE_CHECK_TARGET_TO_CLEAN=""
PRIVATE_CHECK_TARGET_TO_CLEAN="$(
    mktemp -d "$TEMP_ROOT/agyflow-slurm-check.XXXXXX"
)"
export PRIVATE_CHECK_TARGET_TO_CLEAN
CARGO_BUILD_ENV=("${CARGO_ENV[@]}" "CARGO_TARGET_DIR=$PRIVATE_CHECK_TARGET_TO_CLEAN")
"${CARGO_BUILD_ENV[@]}" cargo "${CARGO_CONFIG_ARGS[@]}" fmt --all --check
"${CARGO_BUILD_ENV[@]}" cargo "${CARGO_CONFIG_ARGS[@]}" clippy \
    --all-targets --locked -- -D warnings
"${CARGO_BUILD_ENV[@]}" cargo "${CARGO_CONFIG_ARGS[@]}" test --locked
env -i \
    "HOME=$CARGO_TEST_HOME_DIR" \
    "PATH=/usr/bin:/bin" \
    "${TOOLCHAIN_LIBRARY_ENV[@]}" \
    "TMPDIR=$TEMP_ROOT" \
    "LC_ALL=C" \
    "$PYTHON_BIN" -I -m unittest discover \
    --start-directory "$SOURCE_SNAPSHOT_DIR/tests" \
    --pattern 'test_*.py' \
    -v
AGYFLOW_VERIFICATION_ID="$("$PYTHON_BIN" -I -c 'import uuid; print(uuid.uuid4().hex)')"
export AGYFLOW_VERIFICATION_ID
PRIVATE_RELEASE_TARGET_TO_CLEAN=""
AGYFLOW_PRIVATE_TARGET_DIR="$(
    mktemp -d "$TEMP_ROOT/agyflow-slurm-release.XXXXXX"
)"
PRIVATE_RELEASE_TARGET_TO_CLEAN="$AGYFLOW_PRIVATE_TARGET_DIR"
export PRIVATE_RELEASE_TARGET_TO_CLEAN
export AGYFLOW_PRIVATE_TARGET_DIR
AGYFLOW_RELEASE_BINARY="$(
"$PYTHON_BIN" -I - <<'PY'
import json
import os
import pathlib
import subprocess
import sys

release_target_directory = pathlib.Path(
    os.environ["AGYFLOW_PRIVATE_TARGET_DIR"]
).resolve(strict=True)
build_environment = {
    "HOME": os.environ["CARGO_TEST_HOME_DIR"],
    "PATH": os.environ["AGYFLOW_CARGO_PATH"],
    "RUSTUP_HOME": os.environ.get(
        "RUSTUP_HOME", f"{pathlib.Path.home() / '.rustup'}"
    ),
    "CARGO_HOME": os.environ["PRIVATE_CARGO_HOME_TO_CLEAN"],
    "CARGO_NET_OFFLINE": "true",
    "CARGO_TARGET_DIR": str(release_target_directory),
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_NO_REPLACE_OBJECTS": "1",
    "TMPDIR": os.environ["TMPDIR"],
    "LC_ALL": "C",
}
if os.environ.get("AGYFLOW_RUSTUP_TOOLCHAIN"):
    build_environment["RUSTUP_TOOLCHAIN"] = os.environ["AGYFLOW_RUSTUP_TOOLCHAIN"]
if os.environ.get("AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH"):
    build_environment["LD_LIBRARY_PATH"] = os.environ[
        "AGYFLOW_TOOLCHAIN_LD_LIBRARY_PATH"
    ]
build = subprocess.Popen(
    [
        "cargo",
        "--config",
        str(pathlib.Path(os.environ["PRIVATE_CARGO_HOME_TO_CLEAN"]) / "config.toml"),
        "build",
        "--release",
        "--locked",
        "--message-format=json",
    ],
    stdout=subprocess.PIPE,
    text=True,
    env=build_environment,
)
binary = None
for line in build.stdout:
    message = json.loads(line)
    if message.get("reason") == "compiler-message":
        rendered = message.get("message", {}).get("rendered")
        if rendered:
            print(rendered, end="", file=sys.stderr)
    target = message.get("target", {})
    if (
        message.get("reason") == "compiler-artifact"
        and target.get("name") == "agyflow"
        and "bin" in target.get("kind", [])
        and message.get("executable")
    ):
        binary = message["executable"]
if build.wait() != 0:
    raise SystemExit("release build failed")
if binary is None:
    raise SystemExit("Cargo did not report the agyflow release executable")
binary = pathlib.Path(binary).resolve(strict=True)
try:
    binary_relative_path = binary.relative_to(release_target_directory)
except ValueError:
    raise SystemExit("release executable is outside the job-private target directory")
print(binary)
PY
)"
export AGYFLOW_RELEASE_BINARY
PYTHONOPTIMIZE=1 "$PYTHON_BIN" -I -O - <<'PY'
import hashlib
import json
import os
import pathlib
import re
import shutil
import shlex
import stat
import subprocess
import sys
import tempfile
import tomllib

repo = pathlib.Path(os.environ["AGYFLOW_SOURCE_SNAPSHOT_DIR"]).resolve(strict=True)
binary = pathlib.Path(os.environ["AGYFLOW_RELEASE_BINARY"]).resolve(strict=True)
private_target_directory = pathlib.Path(
    os.environ["AGYFLOW_PRIVATE_TARGET_DIR"]
).resolve(strict=True)
try:
    binary_relative_path = binary.relative_to(private_target_directory)
except ValueError:
    raise SystemExit("release executable is outside the job-private target directory")
source_policy = repo / "policy/v4.2-candidate"

def check(condition, message):
    if not condition:
        raise SystemExit(message)

def inside_git_repository(directory):
    result = subprocess.run(
        [os.environ["AGYFLOW_GIT_BIN"], "rev-parse", "--is-inside-work-tree"],
        cwd=directory,
        env={
            "PATH": "/usr/bin:/bin",
            "LC_ALL": "C",
            "GIT_OPTIONAL_LOCKS": "0",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_DISCOVERY_ACROSS_FILESYSTEM": "1",
        },
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        check=False,
    )
    if result.returncode == 0:
        return True
    return not result.stderr.startswith(b"fatal: not a git repository")

def isolated_temporary_directory():
    parent = pathlib.Path(os.environ["TMPDIR"])
    check(parent.is_absolute() and parent.resolve(strict=True) == parent,
          "fixture parent is not a canonical absolute directory")
    uid = os.geteuid()
    for directory in (parent, *parent.parents):
        metadata = directory.lstat()
        mode = metadata.st_mode
        owned_private = metadata.st_uid in (0, uid) and mode & 0o022 == 0
        root_sticky = (
            metadata.st_uid == 0
            and stat.S_ISDIR(mode)
            and mode & 0o1002 == 0o1002
        )
        check(
            stat.S_ISDIR(mode) and (owned_private or root_sticky),
            "fixture path traverses an untrusted directory",
        )
        if directory == pathlib.Path("/"):
            break
    check(
        not any(
            os.path.lexists(directory / ".git")
            for directory in (parent, *parent.parents)
        ) and not inside_git_repository(parent),
        "fixture parent is inside a Git repository",
    )
    try:
        temporary = tempfile.TemporaryDirectory(
            prefix="agyflow-slurm-verify-", dir=parent
        )
    except OSError as error:
        raise SystemExit("unable to create fixture in the trusted temporary directory") from error
    return temporary

with isolated_temporary_directory() as temporary:
    fixture = pathlib.Path(temporary).resolve(strict=True)
    project = fixture / "project"
    home = fixture / "home"
    xdg = fixture / "xdg"
    xdg_agyflow = xdg / "agyflow"
    policy = fixture / "policy"
    runtime = fixture / "runtime"
    git_template = fixture / "git-template"
    git_hooks = fixture / "git-hooks"
    agy_stub = fixture / "agy-stub"
    agy_invocations = fixture / "agy-invocations"
    directories = (
        project,
        home,
        xdg,
        xdg_agyflow,
        policy,
        runtime / "scripts",
        runtime / "src/oma",
        git_template,
        git_hooks,
    )
    for directory in directories:
        directory.mkdir(parents=True)

    agy_stub.write_text(
        '#!/bin/sh\nprintf "%s\\n" invoked >> '
        f"{shlex.quote(str(agy_invocations))}\n"
    )
    agy_stub.chmod(0o700)
    (xdg_agyflow / "config.toml").write_text(
        "schema = 1\n\n"
        f"policy_dir = {json.dumps(str(policy), ensure_ascii=False)}\n"
        f"runtime_dir = {json.dumps(str(runtime), ensure_ascii=False)}\n"
        "[cli]\n"
        f"agy = {json.dumps(str(agy_stub), ensure_ascii=False)}\n"
    )

    for name in ("POLICY_V4.md", "ROUTING.yaml", "MODEL_REGISTRY.yaml", "RUNTIME_BINDING.yaml"):
        shutil.copyfile(source_policy / name, policy / name)
    binding_path = policy / "RUNTIME_BINDING.yaml"
    binding = binding_path.read_text()
    binding, count = re.subn(
        r"(?m)^deployed_runtime_path:.*$",
        lambda _: f"deployed_runtime_path: {json.dumps(str(runtime), ensure_ascii=False)}",
        binding,
    )
    check(count == 1, "candidate binding must contain one Runtime path")
    binding_path.write_text(binding)
    for name in ("scripts/oma_cli.py", "scripts/oma_runtime.py", "src/oma/lease.py"):
        (runtime / name).write_text("isolated fixture; never executed\n")

    environment = {
        "HOME": str(home),
        "XDG_CONFIG_HOME": str(xdg),
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": "/dev/null",
        "AGYFLOW_TEST_ISOLATE_GIT_CONFIG": "1",
        "GIT_TEMPLATE_DIR": str(git_template),
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": "core.hooksPath",
        "GIT_CONFIG_VALUE_0": str(git_hooks),
    }
    subprocess.run([agy_stub], env=environment, check=True)
    check(
        agy_invocations.read_text() == "invoked\n",
        "isolated Antigravity stub preflight did not record its invocation",
    )
    agy_invocations.unlink()
    subprocess.run(
        ["git", "init", "--quiet"],
        cwd=project,
        env=environment,
        check=True,
    )
    subprocess.run(
        ["git", "config", "--local", "core.worktree", str(project)],
        cwd=project,
        env=environment,
        check=True,
    )
    subprocess.run(
        [
            "git",
            "-c",
            "user.name=AgyFlow Fixture",
            "-c",
            "user.email=agyflow-fixture@example.invalid",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "fixture",
        ],
        cwd=project,
        env=environment,
        check=True,
    )

    def run(*arguments, expected=0, policy_override=True):
        prefix = ["--policy-dir", policy] if policy_override else []
        result = subprocess.run(
            [binary, *prefix, *arguments],
            cwd=project,
            env=environment,
            text=True,
            capture_output=True,
        )
        print(result.stdout, end="")
        if result.stderr:
            print(result.stderr, end="", file=sys.stderr)
        if result.returncode != expected:
            raise SystemExit(
                f"{arguments!r} exited {result.returncode}, expected {expected}"
            )
        return result

    init = run("init")
    check("Project metadata created" in init.stdout, "project initialization failed")
    metadata = (project / ".agyflow/project.toml").read_text()
    check(
        tomllib.loads(metadata).get("worktree") == str(project),
        "project metadata does not bind the isolated fixture path",
    )

    policy_result = run("policy", "--json")
    policy_json = json.loads(policy_result.stdout)
    check(policy_json["validation"] == "PASS", "policy validation did not pass")
    check(
        policy_json["runtime"]["binding"] == "PASS",
        "fixture Runtime binding did not pass",
    )

    status_result = run("status", "--json")
    status_json = json.loads(status_result.stdout)
    check(status_json["initialized"] is True, "fixture project is not initialized")
    check(
        status_json["policy"]["validation"] == "PASS",
        "status did not report a valid policy",
    )

    override_gate = run("gate", "--json", expected=2)
    override_json = json.loads(override_gate.stdout)
    check(
        override_json["state"] == "FAIL",
        "gate accepted a candidate policy directory override",
    )
    check(
        override_json["error"]
        == "policy directory override is not allowed for authorization commands",
        "gate override rejection was not explicit",
    )

    gate_result = run("gate", "--json", expected=2, policy_override=False)
    gate_json = json.loads(gate_result.stdout)
    check(gate_json["decision"] == "DENY", "gate did not fail closed")
    blockers = set(gate_json["blockers"])
    expected_runtime_blockers = {
        "RUNTIME_PROJECT_UNVERIFIED",
        "RUNTIME_OWNERSHIP_UNVERIFIED",
        "RUNTIME_SESSION_UNVERIFIED",
        "RUNTIME_CONFORMANCE_UNVERIFIED",
        "RUNTIME_COMPATIBILITY_UNVERIFIED",
        "RUNTIME_CONTRACT_UNIMPLEMENTED",
    }
    check(
        expected_runtime_blockers.issubset(blockers),
        "gate denial did not include all missing Runtime contract blockers",
    )
    check(
        "PROJECT_REVISION_UNAVAILABLE" not in blockers,
        "fixture Git revision is unavailable",
    )
    for command in ("start", "resume"):
        launch = run(
            command,
            "--dry-run",
            expected=2,
            policy_override=False,
        )
        check(
            "verified_launch_arguments = []" in launch.stdout,
            f"{command} dry-run reported verified launch arguments",
        )
        check(
            "antigravity_executable = "
            f"{json.dumps(str(agy_stub), ensure_ascii=False)}"
            in launch.stdout,
            f"{command} dry-run did not resolve the isolated Antigravity stub",
        )
        check(
            not agy_invocations.exists(),
            f"{command} dry-run executed the isolated Antigravity stub",
        )

    run("--version")
    check(
        not agy_invocations.exists(),
        "isolated Antigravity stub was unexpectedly executed",
    )

    # Refuse to publish anything unless the provenance inputs exist. Running
    # these guards before the artifact directory is created prevents a
    # manifest-less "verified" artifact from being left behind.
    host_triple = os.environ.get("AGYFLOW_HOST_TRIPLE", "").strip()
    check(bool(host_triple), "host triple is unavailable; refusing to publish")
    cargo_lock = pathlib.Path(
        os.environ["AGYFLOW_SOURCE_SNAPSHOT_DIR"], "Cargo.lock"
    )
    check(cargo_lock.is_file(), "pinned Cargo.lock is unavailable; refusing to publish")

    artifact_parent = pathlib.Path(os.environ["PUBLISHED_ARTIFACT_ROOT"]).resolve(
        strict=True
    )
    artifact_root = (
        artifact_parent
        / f"agyflow-verified-{os.environ['AGYFLOW_VERIFICATION_ID']}"
    )
    artifact_root.mkdir()
    published_binary = artifact_root / binary_relative_path

    def atomic_publish(source, destination):
        destination.parent.mkdir(parents=True, exist_ok=True)
        descriptor, temporary_name = tempfile.mkstemp(
            prefix=".agyflow-verified-", dir=destination.parent
        )
        temporary_binary = pathlib.Path(temporary_name)
        try:
            with os.fdopen(descriptor, "wb") as output, source.open("rb") as input_file:
                shutil.copyfileobj(input_file, output)
                os.fchmod(output.fileno(), source.stat().st_mode & 0o777)
                output.flush()
                os.fsync(output.fileno())
            os.replace(temporary_binary, destination)
            directory_fd = os.open(destination.parent, os.O_RDONLY | os.O_DIRECTORY)
            try:
                os.fsync(directory_fd)
            finally:
                os.close(directory_fd)
        finally:
            if temporary_binary.exists():
                temporary_binary.unlink()

    atomic_publish(binary, published_binary)
    private_digest = hashlib.sha256(binary.read_bytes()).hexdigest()
    published_digest = hashlib.sha256(published_binary.read_bytes()).hexdigest()
    check(
        private_digest == published_digest,
        "job-specific published artifact differs from the smoke-tested binary",
    )
PY
AGYFLOW_BIN="$(
"$PYTHON_BIN" -I - <<'PY'
import os
import pathlib

binary = pathlib.Path(os.environ["AGYFLOW_RELEASE_BINARY"]).resolve(strict=True)
private_target = pathlib.Path(
    os.environ["AGYFLOW_PRIVATE_TARGET_DIR"]
).resolve(strict=True)
relative_path = binary.relative_to(private_target)
artifact_root = pathlib.Path(os.environ["PUBLISHED_ARTIFACT_ROOT"]).resolve(strict=True)
artifact_root /= f"agyflow-verified-{os.environ['AGYFLOW_VERIFICATION_ID']}"
print(artifact_root / relative_path)
PY
)"
export AGYFLOW_BIN
# The published copy is only written, never executed: smoke testing ran the
# identical bytes from the job-private executable scratch target.
PUBLISHED_DIGEST="$("$SHA256SUM_BIN" < "$AGYFLOW_BIN" | "$AWK_BIN" '{print $1}')"
SMOKED_DIGEST="$("$SHA256SUM_BIN" < "$AGYFLOW_RELEASE_BINARY" | "$AWK_BIN" '{print $1}')"
if [[ "$PUBLISHED_DIGEST" != "$SMOKED_DIGEST" ]]; then
    printf '%s\n' "published artifact differs from the smoke-tested binary" >&2
    exit 1
fi
# Publish a self-describing manifest only after the binary and all smoke checks
# have passed. The manifest is atomic and never overwrites an existing artifact.
# Provenance lines are printed only after the manifest is durably in place, so a
# failed publication cannot be mistaken for a verified artifact.
VERIFIER_SCRIPT_SHA256="$ACTUAL_VERIFIER_SHA256" \
"$PYTHON_BIN" -I - <<'PY'
import datetime
import hashlib
import json
import os
import pathlib
import tempfile

binary = pathlib.Path(os.environ["AGYFLOW_BIN"]).resolve(strict=True)
artifact_root = binary.parent.parent
manifest_path = artifact_root / "MANIFEST.json"
if manifest_path.exists():
    raise SystemExit("verified artifact manifest already exists")

def digest(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()

cargo_lock = pathlib.Path(
    os.environ["AGYFLOW_SOURCE_SNAPSHOT_DIR"], "Cargo.lock"
)
host_triple = os.environ.get("AGYFLOW_HOST_TRIPLE", "").strip()
if not host_triple:
    raise SystemExit("host triple is unavailable; refusing to publish manifest")
if not cargo_lock.is_file():
    raise SystemExit("pinned Cargo.lock is unavailable; refusing to publish manifest")
manifest = {
    "schema": "agyflow-verified-artifact",
    "version": 1,
    "result": "PASS",
    "source_revision": os.environ["AGYFLOW_SOURCE_REVISION"],
    "verification_id": os.environ["AGYFLOW_VERIFICATION_ID"],
    "slurm_job_id": os.environ.get("SLURM_JOB_ID"),
    "verifier_script_sha256": os.environ["VERIFIER_SCRIPT_SHA256"],
    "host_triple": host_triple,
    "python_interpreter": os.environ["AGYFLOW_PYTHON_BIN"],
    "cargo_lock_sha256": digest(cargo_lock),
    "binary_relative_path": str(binary.relative_to(artifact_root)),
    "binary_sha256": digest(binary),
    "manifest_created_at_utc": datetime.datetime.now(
        datetime.timezone.utc
    ).isoformat(),
    "phases_completed": [
        "cargo_fmt",
        "cargo_clippy",
        "cargo_test",
        "python_tests",
        "release_build",
        "isolated_smoke",
    ],
}
descriptor, temporary_name = tempfile.mkstemp(
    prefix=".agyflow-manifest-", dir=artifact_root
)
try:
    with os.fdopen(descriptor, "w", encoding="utf-8") as output:
        json.dump(manifest, output, indent=2, sort_keys=True)
        output.write("\n")
        output.flush()
        os.fsync(output.fileno())
    os.replace(temporary_name, manifest_path)
    directory_fd = os.open(artifact_root, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(directory_fd)
    finally:
        os.close(directory_fd)
finally:
    temporary = pathlib.Path(temporary_name)
    if temporary.exists():
        temporary.unlink()

print(f"verified_binary_for_AGYFLOW_BIN={binary}")
print(f"published_verified_binary={binary}")
print(f"published_verified_sha256={manifest['binary_sha256']}")
print(f"published_verified_manifest={manifest_path}")
print(f"published_verified_manifest_sha256={digest(manifest_path)}")
PY
