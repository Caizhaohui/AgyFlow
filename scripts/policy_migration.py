#!/usr/bin/env python3
"""Safe, atomic, rollback-capable migration of the global collaboration policy.

The migration only replaces the four policy documents. It never modifies OMA
Runtime source, databases, leases, workers, Slurm jobs, or credentials.

Usage:
    scripts/migrate_policy_v42.sh plan
    scripts/migrate_policy_v42.sh apply --confirm
    scripts/migrate_policy_v42.sh rollback --backup DIR
    scripts/migrate_policy_v42.sh verify
"""

from __future__ import annotations

import argparse
import atexit
import datetime
import hashlib
import json
import os
import pathlib
import secrets
import shlex
import shutil
import socket
import sqlite3
import stat
import subprocess
import sys
import tempfile
import typing

REPO = pathlib.Path(__file__).resolve().parent.parent
CONFIG_DIR = pathlib.Path(
    os.environ.get("AI_COLLAB_POLICY_DIR", pathlib.Path.home() / ".config/ai-collaboration-v4")
)
CANDIDATE = pathlib.Path(
    os.environ.get(
        "AGYFLOW_CANDIDATE_DIR",
        os.environ.get("AGYCOLLAB_CANDIDATE_DIR", REPO / "policy/v4.2-candidate"),
    )
)
BINARY_OVERRIDE = os.environ.get("AGYFLOW_BIN") or os.environ.get("AGYCOLLAB_BIN")
DIGEST_OVERRIDE = os.environ.get("AGYFLOW_BIN_SHA256") or os.environ.get(
    "AGYCOLLAB_BIN_SHA256"
)
BIN = pathlib.Path(BINARY_OVERRIDE) if BINARY_OVERRIDE else None
# Keep the original state root so prior migration locks and recovery markers remain visible.
STATE_DIR = pathlib.Path(
    os.environ.get("XDG_STATE_HOME", pathlib.Path.home() / ".local/state")
) / "agy-collab"
LOCK_DIR = STATE_DIR / "policy-migration.lock.d"
RECOVERY = STATE_DIR / "policy-migration-recovery.json"
FILES = ("POLICY_V4.md", "ROUTING.yaml", "MODEL_REGISTRY.yaml", "RUNTIME_BINDING.yaml")
RUNTIME_FILES = ("scripts/oma_cli.py", "scripts/oma_runtime.py", "src/oma/lease.py")


class VerifiedBinary(typing.NamedTuple):
    """The Slurm-verified artifact and the private staged copy used for execution."""

    original: pathlib.Path
    executable: pathlib.Path
    digest: str
    staging_root: pathlib.Path | None = None


_VERIFIED_BIN_DIRS: list[pathlib.Path] = []


def _cleanup_verified_bin_dirs() -> None:
    for directory in _VERIFIED_BIN_DIRS:
        shutil.rmtree(directory, ignore_errors=True)
    _VERIFIED_BIN_DIRS.clear()


def _stage_verified_binary(
    name: str, data: bytes, root: str | None
) -> pathlib.Path:
    """Copy verified executable bytes to a private location for every subprocess."""
    directory = pathlib.Path(
        tempfile.mkdtemp(prefix="agyflow-verified-bin-", dir=root)
    )
    _VERIFIED_BIN_DIRS.append(directory)
    if len(_VERIFIED_BIN_DIRS) == 1:
        atexit.register(_cleanup_verified_bin_dirs)
    staged = directory / name
    descriptor, temp_name = tempfile.mkstemp(dir=directory)
    try:
        with os.fdopen(descriptor, "wb") as handle:
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.chmod(temp_name, 0o700)
        os.replace(temp_name, staged)
    except BaseException:
        try:
            os.unlink(temp_name)
        except FileNotFoundError:
            pass
        raise
    return staged


def fail(message: str) -> None:
    print(f"BLOCKED: {message}", file=sys.stderr)
    raise SystemExit(2)


def utc_iso() -> str:
    return datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def verified_environment() -> dict[str, str]:
    """Minimal environment for running the Slurm-verified executable.

    The digest binds file bytes only, so loader and interpreter overrides are
    dropped rather than inherited from the operator's shell.
    """
    environment = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}
    home = os.environ.get("HOME", "")
    if os.path.isabs(home) and os.path.isdir(home):
        environment["HOME"] = home
    return environment


def open_dir_nofollow(path: pathlib.Path) -> int:
    absolute = pathlib.Path(os.path.abspath(path))
    fd = os.open("/", os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
    try:
        for part in absolute.parts[1:]:
            next_fd = os.open(
                part,
                os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC,
                dir_fd=fd,
            )
            os.close(fd)
            fd = next_fd
    except BaseException:
        os.close(fd)
        raise
    return fd


def read_from_dir(directory: pathlib.Path, name: str) -> bytes:
    directory_fd = open_dir_nofollow(directory)
    try:
        file_fd = os.open(
            name, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=directory_fd
        )
        with os.fdopen(file_fd, "rb") as handle:
            return handle.read()
    finally:
        os.close(directory_fd)


def write_exclusive(path: pathlib.Path, data: bytes, mode: int = 0o644) -> None:
    fd = os.open(
        path,
        os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC,
        mode,
    )
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.chmod(path, mode)
    except BaseException:
        try:
            path.unlink()
        except FileNotFoundError:
            pass
        raise


def atomic_write(path: pathlib.Path, data: bytes, mode: int = 0o644) -> None:
    directory_fd = open_dir_nofollow(path.parent)
    temp_name = f".{path.name}.tmp-{secrets.token_hex(8)}"
    try:
        temp_fd = os.open(
            temp_name,
            os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC,
            mode,
            dir_fd=directory_fd,
        )
        try:
            with os.fdopen(temp_fd, "wb") as handle:
                handle.write(data)
                handle.flush()
                os.fsync(handle.fileno())
        except BaseException:
            try:
                os.unlink(temp_name, dir_fd=directory_fd)
            except FileNotFoundError:
                pass
            raise
        os.chmod(temp_name, mode, dir_fd=directory_fd, follow_symlinks=False)
        os.replace(temp_name, path.name, src_dir_fd=directory_fd, dst_dir_fd=directory_fd)
        os.fsync(directory_fd)
    finally:
        try:
            os.unlink(temp_name, dir_fd=directory_fd)
        except FileNotFoundError:
            pass
        os.close(directory_fd)


def require_canonical_dir(path: pathlib.Path) -> pathlib.Path:
    if not path.is_absolute():
        fail(f"path is not absolute: {path}")
    try:
        resolved = path.resolve(strict=True)
    except OSError:
        fail(f"directory is unavailable: {path}")
    if resolved != path or not resolved.is_dir():
        fail(f"path is not an absolute canonical directory: {path}")
    return resolved


def require_readable_regular(path: pathlib.Path) -> pathlib.Path:
    # The artifact mount may be noexec; the staged preflight decides whether
    # the bytes can run, so only readability is required here.
    try:
        resolved = path.resolve(strict=True)
    except OSError:
        fail(f"artifact is unavailable: {path}")
    if resolved.is_symlink() or not resolved.is_file() or not os.access(resolved, os.R_OK):
        fail(f"artifact is not a readable regular file: {path}")
    return resolved


def trusted_staging_root(path: pathlib.Path) -> bool:
    """Mirror the Slurm verifier's trust checks for a staging root."""
    requested = pathlib.Path(os.path.abspath(path))
    try:
        resolved = requested.resolve(strict=True)
    except (OSError, RuntimeError):
        return False
    if resolved != requested or not resolved.is_dir():
        return False
    uid = os.geteuid()
    for directory in (resolved, *resolved.parents):
        try:
            metadata = directory.lstat()
        except OSError:
            return False
        mode = metadata.st_mode
        owned_private = metadata.st_uid in (0, uid) and mode & 0o022 == 0
        root_sticky = (
            metadata.st_uid == 0
            and stat.S_ISDIR(mode)
            and mode & 0o1002 == 0o1002
        )
        if not stat.S_ISDIR(mode) or not (owned_private or root_sticky):
            return False
        if directory == pathlib.Path("/"):
            break
    if any(
        os.path.lexists(directory / ".git")
        for directory in (resolved, *resolved.parents)
    ):
        return False
    try:
        repository_probe = subprocess.run(
            ["/usr/bin/git", "rev-parse", "--is-inside-work-tree"],
            cwd=resolved,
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
    except OSError:
        return False
    if repository_probe.returncode == 0:
        return False
    return repository_probe.stderr.startswith(b"fatal: not a git repository")


def validate_inputs(
    create_state: bool = True,
    binary: pathlib.Path | None = None,
    digest: str | None = None,
) -> VerifiedBinary:
    selected_override = BIN if binary is None else binary
    if selected_override is None:
        fail(
            "set AGYFLOW_BIN to the job-specific verified executable "
            "(AGYCOLLAB_BIN is accepted as a legacy alias)"
        )
    expected_digest = (digest or DIGEST_OVERRIDE or "").strip().lower() or None
    if expected_digest is None:
        fail(
            "set AGYFLOW_BIN_SHA256 to the published_verified_sha256 from the "
            "Slurm verification log (AGYCOLLAB_BIN_SHA256 is accepted as a "
            "legacy alias)"
        )
    if len(expected_digest) != 64 or not all(
        char in "0123456789abcdef" for char in expected_digest
    ):
        fail(f"AGYFLOW_BIN_SHA256 is not a 64-digit hex digest: {expected_digest}")
    resolved_original = require_readable_regular(selected_override)
    artifact_bytes = resolved_original.read_bytes()
    actual_digest = sha256_bytes(artifact_bytes)
    if not secrets.compare_digest(actual_digest, expected_digest):
        fail(
            "executable does not match the Slurm-verified digest: "
            f"expected {expected_digest} got {actual_digest}"
        )
    staged_binary: pathlib.Path | None = None
    staging_failure = "no staging root was usable"
    # Explicitly try the scratch roots the Slurm verifier approves, so a noexec
    # TMPDIR cannot block rollback while an executable root is available. Every
    # root passes the same ownership, permission, and alias checks first. An
    # explicit directory lets a login node whose /tmp is noexec reuse the
    # compute node's executable filesystem.
    staging_roots: list[str] = []
    explicit_staging_root = os.environ.get("AGYFLOW_STAGING_DIR")
    if explicit_staging_root:
        staging_roots.append(explicit_staging_root)
    staging_roots.extend(("/tmp/opencode", "/tmp", "/var/tmp"))
    for staging_root in staging_roots:
        # Validate, use, and record the same absolute spelling: a raw path with
        # a symlink followed by ".." normalizes differently from how the
        # filesystem would traverse it.
        staging_root_path = pathlib.Path(os.path.abspath(staging_root))
        if not trusted_staging_root(staging_root_path):
            staging_failure = f"staging root is not trusted: {staging_root_path}"
            continue
        try:
            candidate_binary = _stage_verified_binary(
                resolved_original.name, artifact_bytes, str(staging_root_path)
            )
        except OSError as error:
            staging_failure = f"cannot stage: {error}"
            continue
        staged_digest = sha256_bytes(candidate_binary.read_bytes())
        if not secrets.compare_digest(staged_digest, actual_digest):
            shutil.rmtree(candidate_binary.parent, ignore_errors=True)
            fail("staged executable does not match the Slurm-verified digest")
        try:
            preflight = subprocess.run(
                [str(candidate_binary), "--version"],
                capture_output=True,
                text=True,
                check=False,
                env=verified_environment(),
            )
        except OSError as error:
            staging_failure = f"cannot launch staged copy: {error}"
            shutil.rmtree(candidate_binary.parent, ignore_errors=True)
            continue
        if preflight.returncode != 0:
            staging_failure = (
                f"staged executable failed its preflight run "
                f"(exit {preflight.returncode})"
            )
            shutil.rmtree(candidate_binary.parent, ignore_errors=True)
            continue
        staged_binary = candidate_binary
        used_staging_root = staging_root_path
        break
    if staged_binary is None:
        fail(
            "no executable staging location is available; no policy files were "
            f"modified ({staging_failure})"
        )
    require_canonical_dir(CONFIG_DIR)
    require_canonical_dir(CANDIDATE)
    for base, label in ((CONFIG_DIR, "active"), (CANDIDATE, "candidate")):
        for name in FILES:
            try:
                read_from_dir(base, name)
            except OSError:
                fail(f"{label} policy file is missing, a symlink, or not regular: {base / name}")
    if create_state:
        try:
            STATE_DIR.mkdir(parents=True, exist_ok=True, mode=0o700)
        except OSError:
            fail(f"cannot create state directory: {STATE_DIR}")
        require_canonical_dir(STATE_DIR)
    return VerifiedBinary(
        original=resolved_original,
        executable=staged_binary,
        digest=actual_digest,
        staging_root=used_staging_root,
    )


def run_policy(policy_dir: pathlib.Path | None, binary: pathlib.Path) -> dict:
    command = [str(binary), "policy"]
    if policy_dir is not None:
        command += ["--policy-dir", str(policy_dir)]
    command.append("--json")
    result = subprocess.run(
        command,
        capture_output=True,
        text=True,
        check=False,
        env=verified_environment(),
    )
    if not result.stdout.strip():
        fail(f"policy command produced no JSON for {policy_dir or 'active policy'}")
    try:
        return json.loads(result.stdout)
    except json.JSONDecodeError:
        fail(f"policy command produced invalid JSON for {policy_dir or 'active policy'}")


def binding_fields(path: pathlib.Path) -> dict[str, str] | None:
    try:
        text = read_from_dir(path.parent, path.name).decode("utf-8")
    except (OSError, UnicodeDecodeError):
        return None
    fields: dict[str, str] = {}
    for line in text.splitlines():
        if not line or line.startswith(" ") or line.startswith("#") or ":" not in line:
            continue
        key, value = line.split(":", 1)
        key = key.strip()
        if key in fields:
            return None
        fields[key] = value.strip().strip("\"'")
    return fields


def binding_root_from(path: pathlib.Path) -> pathlib.Path | None:
    fields = binding_fields(path)
    if fields is None:
        return None
    if fields.get("schema") != "v4.runtime-binding":
        return None
    if fields.get("version") != "1":
        return None
    if fields.get("framework_id") != "ANTIGRAVITY_MULTI_AGENT_V4":
        return None
    if fields.get("controller_policy") != "STRICT_ANTIGRAVITY_CONTROLLER":
        return None
    value = fields.get("deployed_runtime_path")
    if not value:
        return None
    path = pathlib.Path(value)
    if not path.is_absolute():
        return None
    try:
        resolved = path.resolve(strict=True)
    except OSError:
        return None
    if resolved != path or not resolved.is_dir():
        return None
    for name in RUNTIME_FILES:
        entry = resolved / name
        if entry.is_symlink() or not entry.is_file():
            return None
    return resolved


def runtime_root() -> pathlib.Path | None:
    return binding_root_from(CONFIG_DIR / "RUNTIME_BINDING.yaml")


def runtime_activity(root: pathlib.Path | str | None) -> tuple[str, int, int]:
    if root is None:
        return ("BINDING_INVALID", 0, 0)
    root = pathlib.Path(root)
    database = root / "state/oma.db"
    if database.is_symlink() or not database.is_file():
        return ("DB_MISSING", 0, 0)
    wal = database.with_name(database.name + "-wal")
    if wal.exists():
        if wal.is_symlink() or wal.stat().st_size > 0:
            return ("WAL_ACTIVE", 0, 0)
    uri = database.resolve().as_uri() + "?mode=ro&immutable=1"
    try:
        connection = sqlite3.connect(uri, uri=True, timeout=5)
        try:
            connection.execute("PRAGMA query_only=ON")
            leases = connection.execute(
                "select count(*) from leases where active=1 "
                "and (released_at is null or released_at='')"
            ).fetchone()[0]
            tasks = connection.execute(
                "select count(*) from tasks where status not in "
                "('COMPLETED','CANCELLED','REJECTED','FAILED')"
            ).fetchone()[0]
        finally:
            connection.close()
    except sqlite3.Error:
        return ("DB_ERROR", 0, 0)
    return ("OK", int(leases), int(tasks))


def runtime_process(proc_root: pathlib.Path | str = "/proc") -> str:
    """Inspect process command lines without relying on PATH utilities."""
    try:
        entries = list(os.scandir(proc_root))
    except OSError:
        return "UNKNOWN"
    target = b"oma_runtime.py"
    for entry in entries:
        if not entry.name.isdigit():
            continue
        try:
            with open(
                pathlib.Path(entry.path) / "cmdline", "rb"
            ) as command_line:
                arguments = [
                    argument
                    for argument in command_line.read().split(b"\0")
                    if argument
                ]
        except OSError:
            continue
        if any(argument == target or argument.endswith(b"/" + target)
               for argument in arguments):
            return "RUNNING"
    return "NOT_RUNNING"


def runtime_quiescent(
    root: pathlib.Path | str | None = None,
) -> tuple[bool, str, int, int]:
    if root is None:
        root = runtime_root()
    state, leases, tasks = runtime_activity(root)
    process = runtime_process()
    ok = state == "OK" and leases == 0 and tasks == 0 and process == "NOT_RUNNING"
    return (ok, state, leases, tasks)


def binding_state(state: dict) -> str | None:
    runtime = state.get("runtime")
    return runtime.get("binding") if isinstance(runtime, dict) else None


def candidate_state(binary: pathlib.Path) -> dict:
    state = run_policy(CANDIDATE, binary)
    if state.get("version") != "4.2":
        fail(f"candidate version is not 4.2: {state.get('version')}")
    if state.get("validation") != "PASS":
        fail(f"candidate validation is not PASS: {state.get('validation')}")
    if binding_state(state) != "PASS":
        fail("candidate runtime binding is not PASS")
    if len(str(state.get("fingerprint") or "")) != 64:
        fail("candidate fingerprint is invalid")
    return state


def active_state(binary: pathlib.Path) -> dict:
    return run_policy(CONFIG_DIR, binary)


def print_state(label: str, state: dict) -> None:
    print(
        f"{label:<16} : version={state.get('version')} "
        f"validation={state.get('validation')} "
        f"fingerprint={state.get('fingerprint')}"
    )


def plan(
    binary: pathlib.Path | None = None, digest: str | None = None
) -> bool:
    verified = validate_inputs(create_state=False, binary=binary, digest=digest)
    return _plan_verified(verified)


def _plan_verified(verified: VerifiedBinary) -> bool:
    candidate = candidate_state(verified.executable)
    active = active_state(verified.executable)
    if binding_state(active) != "PASS":
        fail("active runtime binding is not PASS")
    candidate_root = (candidate.get("runtime") or {}).get("root")
    active_root = (active.get("runtime") or {}).get("root")
    if candidate_root != active_root:
        fail("candidate Runtime binding root differs from the active Runtime")
    candidate_binding_root = binding_root_from(CANDIDATE / "RUNTIME_BINDING.yaml")
    if candidate_binding_root is None or str(candidate_binding_root) != candidate_root:
        fail("candidate Runtime binding failed canonical validation")
    validated_root = runtime_root()
    if validated_root is None or str(validated_root) != active_root:
        fail("active Runtime binding failed canonical validation")
    ok, activity_state, leases, tasks = runtime_quiescent(validated_root)
    print(f"policy directory : {CONFIG_DIR}")
    print(f"candidate        : {CANDIDATE}")
    print_state("candidate state", candidate)
    print_state("active state", active)
    print(f"runtime activity : {activity_state} {leases} {tasks}")
    print(f"oma_runtime.py   : {runtime_process()}")
    for name in FILES:
        try:
            active_hash = sha256_bytes(read_from_dir(CONFIG_DIR, name))
            candidate_hash = sha256_bytes(read_from_dir(CANDIDATE, name))
        except OSError:
            fail(f"policy file became unreadable during plan: {name}")
        print(f"file             : {name} active={active_hash} candidate={candidate_hash}")
    if ok:
        print("gate             : PASS (no active lease, task, WAL writer, or runtime process)")
    else:
        print("gate             : BLOCKED (activity, WAL writer, or runtime process is uncertain)")
    return ok


def acquire_lock() -> None:
    try:
        LOCK_DIR.mkdir(mode=0o700)
    except FileExistsError:
        fail(
            f"another migration holds {LOCK_DIR}; remove it only after confirming no migration is running"
        )
    except OSError:
        fail(f"cannot create migration lock: {LOCK_DIR}")
    atomic_write(
        LOCK_DIR / "owner",
        json.dumps(
            {
                "pid": os.getpid(),
                "started_at_utc": utc_iso(),
                "host": socket.gethostname(),
            },
            indent=2,
        ).encode("utf-8"),
        0o600,
    )


def release_lock() -> None:
    try:
        (LOCK_DIR / "owner").unlink()
    except FileNotFoundError:
        pass
    try:
        LOCK_DIR.rmdir()
    except FileNotFoundError:
        pass


def read_recovery() -> dict | None:
    if not RECOVERY.exists():
        return None
    try:
        return json.loads(read_from_dir(STATE_DIR, RECOVERY.name).decode("utf-8"))
    except (OSError, json.JSONDecodeError, UnicodeDecodeError):
        fail(f"unreadable recovery marker: {RECOVERY}")


def check_recovery() -> None:
    marker = read_recovery()
    if marker is None:
        return
    if marker.get("state") in ("IN_PROGRESS", "ROLLBACK_IN_PROGRESS"):
        backup = marker.get("backup_dir")
        fail(f"unfinished migration or rollback; run rollback --backup {backup}")
    RECOVERY.unlink(missing_ok=True)


def backup_current(backup_dir: pathlib.Path) -> dict[str, str]:
    digests: dict[str, str] = {}
    for name in FILES:
        data = read_from_dir(CONFIG_DIR, name)
        write_exclusive(backup_dir / name, data)
        if sha256_bytes(read_from_dir(backup_dir, name)) != sha256_bytes(data):
            fail(f"backup verification failed for {name}")
        digests[name] = sha256_bytes(data)
    return digests


def make_stage(stage_dir: pathlib.Path, before_version: str) -> dict[str, str]:
    digests: dict[str, str] = {}
    for name in FILES:
        data = read_from_dir(CANDIDATE, name)
        if name == "RUNTIME_BINDING.yaml":

            def key(line: str) -> str:
                if not line or line[0].isspace() or ":" not in line:
                    return ""
                return line.split(":", 1)[0].strip()

            lines = [
                line
                for line in data.decode("utf-8").splitlines()
                if key(line) != "migrated_from"
            ]
            now = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
            output: list[str] = []
            inserted = False
            for line in lines:
                if key(line) == "activated_at_local":
                    output.append(f'activated_at_local: "{now}"')
                else:
                    output.append(line)
                if key(line) == "policy_document_version" and not inserted:
                    output.append(f'migrated_from: "V{before_version}"')
                    inserted = True
            data = ("\n".join(output) + "\n").encode("utf-8")
        write_exclusive(stage_dir / name, data)
        digests[name] = sha256_bytes(data)
    return digests


def install_files(files: dict[str, bytes]) -> None:
    for name in FILES:
        if name not in files:
            fail(f"install set is missing {name}")
    config_fd = open_dir_nofollow(CONFIG_DIR)
    try:
        for name in FILES:
            data = files[name]
            temp_name = f".{name}.tmp-{secrets.token_hex(8)}"
            target = os.open(
                temp_name,
                os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC,
                0o600,
                dir_fd=config_fd,
            )
            try:
                with os.fdopen(target, "wb") as handle:
                    handle.write(data)
                    handle.flush()
                    os.fsync(handle.fileno())
            except BaseException:
                try:
                    os.unlink(temp_name, dir_fd=config_fd)
                except FileNotFoundError:
                    pass
                raise
            try:
                os.chmod(temp_name, 0o644, dir_fd=config_fd, follow_symlinks=False)
                os.rename(temp_name, name, src_dir_fd=config_fd, dst_dir_fd=config_fd)
            except BaseException:
                try:
                    os.unlink(temp_name, dir_fd=config_fd)
                except FileNotFoundError:
                    pass
                raise
        os.fsync(config_fd)
    finally:
        os.close(config_fd)


def verify_state(expected: dict, binary: pathlib.Path) -> tuple[bool, dict]:
    state = active_state(binary)
    expected_binding = expected.get("binding")
    if expected_binding is None:
        expected_binding = binding_state(expected)
    binding_ok = expected_binding is None or binding_state(state) == expected_binding
    ok = (
        state.get("version") == expected.get("version")
        and state.get("validation") == expected.get("validation")
        and state.get("fingerprint") == expected.get("fingerprint")
        and binding_ok
    )
    return (ok, state)


def manifest_path(backup_dir: pathlib.Path) -> pathlib.Path:
    return backup_dir / "MANIFEST.json"


def rollback_command(
    binary: pathlib.Path,
    digest: str,
    backup_dir: pathlib.Path,
    staging_root: pathlib.Path | None = None,
) -> str:
    command = (
        f"AGYFLOW_BIN={shlex.quote(str(binary))} "
        f"AGYFLOW_BIN_SHA256={shlex.quote(digest)} "
    )
    if staging_root is not None:
        # The apply needed a non-default staging root (for example a noexec
        # /tmp on a login node), so the saved rollback must reuse it.
        command += f"AGYFLOW_STAGING_DIR={shlex.quote(str(staging_root))} "
    return command + shlex.join(
        [
            str(REPO / "scripts/migrate_policy_v42.sh"),
            "rollback",
            "--backup",
            str(backup_dir),
        ]
    )


def _git_revision() -> str | None:
    try:
        result = subprocess.run(
            ["git", "-C", str(REPO), "rev-parse", "HEAD"],
            capture_output=True,
            text=True,
            check=False,
        )
    except FileNotFoundError:
        return None
    return result.stdout.strip() or None


def write_manifest(
    backup_dir: pathlib.Path,
    *,
    binary: pathlib.Path,
    digest: str,
    staging_root: pathlib.Path | None,
    state: str,
    before: dict,
    before_files: dict[str, str],
    target: dict,
    target_files: dict[str, str],
    stage_dir: pathlib.Path,
) -> None:
    data = {
        "schema": "agy-collab.policy-migration",
        "version": 1,
        "state": state,
        "timestamp_utc": utc_iso(),
        "host": socket.gethostname(),
        "agy_collab_revision": _git_revision(),
        "migration_script_sha256": sha256_bytes(pathlib.Path(__file__).read_bytes()),
        "config_dir": str(CONFIG_DIR),
        "candidate_dir": str(CANDIDATE),
        "staging_dir": str(stage_dir),
        "backup_dir": str(backup_dir),
        "deployed_fingerprint": target.get("fingerprint"),
        "before": {
            "version": before.get("version"),
            "validation": before.get("validation"),
            "fingerprint": before.get("fingerprint"),
            "binding": binding_state(before),
            "files": before_files,
        },
        "target": {
            "version": target.get("version"),
            "validation": target.get("validation"),
            "fingerprint": target.get("fingerprint"),
            "binding": binding_state(target),
            "files": target_files,
        },
        "rollback_command": rollback_command(
            binary, digest, backup_dir, staging_root
        ),
    }
    if state == "COMPLETE":
        data["after"] = {
            "version": target.get("version"),
            "validation": target.get("validation"),
            "fingerprint": target.get("fingerprint"),
            "binding": binding_state(target),
            "files": target_files,
        }
    atomic_write(
        manifest_path(backup_dir),
        json.dumps(data, indent=2).encode("utf-8") + b"\n",
        0o644,
    )


def write_recovery(
    backup_dir: pathlib.Path, fingerprint: str, state: str = "IN_PROGRESS"
) -> None:
    atomic_write(
        RECOVERY,
        json.dumps(
            {
                "schema": "agy-collab.policy-migration-recovery",
                "version": 1,
                "state": state,
                "backup_dir": str(backup_dir),
                "target_fingerprint": fingerprint,
                "timestamp_utc": utc_iso(),
            },
            indent=2,
        ).encode("utf-8")
        + b"\n",
        0o600,
    )


def clear_recovery(backup_dir: pathlib.Path | None = None) -> None:
    marker = read_recovery()
    if marker is None:
        return
    if backup_dir is not None and marker.get("backup_dir") != str(backup_dir):
        fail(
            "recovery marker belongs to another backup: "
            f"{marker.get('backup_dir')} != {backup_dir}"
        )
    RECOVERY.unlink(missing_ok=True)


def rollback_from(backup_dir: pathlib.Path, binary: pathlib.Path) -> None:
    manifest_file = manifest_path(backup_dir)
    if not manifest_file.is_file() or manifest_file.is_symlink():
        fail(f"rollback requires a verified manifest: {manifest_file}")
    try:
        manifest = json.loads(read_from_dir(backup_dir, "MANIFEST.json").decode("utf-8"))
    except (OSError, json.JSONDecodeError, UnicodeDecodeError):
        fail(f"rollback manifest is unreadable: {manifest_file}")
    before = manifest.get("before")
    if not isinstance(before, dict):
        fail("rollback manifest has no verified before state")
    expected_files = before.get("files")
    if not isinstance(expected_files, dict):
        fail("rollback manifest has no before file digests")
    marker = read_recovery()
    if marker is not None and marker.get("backup_dir") != str(backup_dir):
        fail(
            "recovery marker belongs to another backup: "
            f"{marker.get('backup_dir')} != {backup_dir}"
        )
    backup_data: dict[str, bytes] = {}
    for name in FILES:
        expected = expected_files.get(name)
        if not expected:
            fail(f"rollback manifest is missing digest for {name}")
        data = read_from_dir(backup_dir, name)
        actual = sha256_bytes(data)
        if actual != expected:
            fail(f"rollback backup is corrupt: {name} expected {expected} got {actual}")
        backup_data[name] = data
    quiet, activity_state, leases, tasks = runtime_quiescent()
    if not quiet:
        fail(
            "Runtime is not quiescent; refusing rollback "
            f"({activity_state} {leases} {tasks})"
        )
    write_recovery(backup_dir, str(before.get("fingerprint") or ""), "ROLLBACK_IN_PROGRESS")
    install_files(backup_data)
    ok, state = verify_state(before, binary)
    if not ok:
        fail(
            "restored files do not match the recorded before fingerprint: "
            f"expected {before.get('fingerprint')} got {state.get('fingerprint')}"
        )
    manifest["state"] = "ROLLED_BACK"
    manifest["rolled_back_at_utc"] = utc_iso()
    atomic_write(manifest_file, json.dumps(manifest, indent=2).encode("utf-8") + b"\n")
    clear_recovery(backup_dir)
    print(
        f"restored policy : version={state.get('version')} "
        f"validation={state.get('validation')} fingerprint={state.get('fingerprint')}"
    )


def apply(confirm: bool) -> None:
    if not confirm:
        fail("apply requires --confirm")
    verified = validate_inputs()
    acquire_lock()
    try:
        check_recovery()
        if not _plan_verified(verified):
            fail("migration gate is blocked")
        before = active_state(verified.executable)
        before_version = str(before.get("version") or "unknown")
        active_root = (before.get("runtime") or {}).get("root")
        backup_dir = pathlib.Path(
            tempfile.mkdtemp(
                prefix=f"backup-v{before_version.replace('.', '')}-", dir=CONFIG_DIR
            )
        )
        os.chmod(backup_dir, 0o700)
        before_files = backup_current(backup_dir)
        # Retain a digest-verified copy beside the policy backup so the saved
        # rollback no longer depends on a prunable build artifact.
        retained_binary = backup_dir / "agyflow-verified-binary"
        retained_bytes = verified.original.read_bytes()
        if sha256_bytes(retained_bytes) != verified.digest:
            fail("verified artifact changed while preparing the backup")
        atomic_write(retained_binary, retained_bytes, 0o700)
        stage_dir = pathlib.Path(tempfile.mkdtemp(prefix="deploy-v42-", dir=STATE_DIR))
        os.chmod(stage_dir, 0o700)
        target_files = make_stage(stage_dir, before_version)
        target = run_policy(stage_dir, verified.executable)
        if target.get("version") != "4.2" or target.get("validation") != "PASS":
            fail("staged policy is not V4.2 PASS")
        if binding_state(target) != "PASS":
            fail("staged runtime binding is not PASS")
        if (target.get("runtime") or {}).get("root") != active_root:
            fail("staged Runtime binding root differs from the active Runtime")
        staged_binding_root = binding_root_from(stage_dir / "RUNTIME_BINDING.yaml")
        if staged_binding_root is None or str(staged_binding_root) != active_root:
            fail("staged Runtime binding failed canonical validation")
        if len(str(target.get("fingerprint") or "")) != 64:
            fail("staged fingerprint is invalid")
        write_manifest(
            backup_dir,
            binary=retained_binary,
            digest=verified.digest,
            staging_root=verified.staging_root,
            state="IN_PROGRESS",
            before=before,
            before_files=before_files,
            target=target,
            target_files=target_files,
            stage_dir=stage_dir,
        )
        validated_root = runtime_root()
        if validated_root is None or str(validated_root) != active_root:
            fail("active Runtime binding failed canonical validation before install")
        quiet, activity_state, leases, tasks = runtime_quiescent(validated_root)
        if not quiet:
            write_manifest(
                backup_dir,
                binary=retained_binary,
                digest=verified.digest,
                staging_root=verified.staging_root,
                state="ABORTED",
                before=before,
                before_files=before_files,
                target=target,
                target_files=target_files,
                stage_dir=stage_dir,
            )
            fail(
                "Runtime is no longer quiescent; no live policy file was replaced "
                f"({activity_state} {leases} {tasks})"
            )
        write_recovery(backup_dir, str(target["fingerprint"]))
        stage_data = {name: read_from_dir(stage_dir, name) for name in FILES}
        for name in FILES:
            if sha256_bytes(stage_data[name]) != target_files[name]:
                fail(f"staged file changed before install: {name}")
        try:
            install_files(stage_data)
        except BaseException as error:
            try:
                rollback_from(backup_dir, verified.executable)
            except BaseException:
                pass
            fail(f"install failed: {error}; rollback attempted")
        try:
            ok, state = verify_state(target, verified.executable)
        except BaseException as error:
            try:
                rollback_from(backup_dir, verified.executable)
            except BaseException:
                pass
            fail(f"post-migration verification raised: {error}; rollback attempted")
        if not ok:
            try:
                rollback_from(backup_dir, verified.executable)
            except BaseException:
                pass
            fail("post-migration verification failed; rollback attempted")
        write_manifest(
            backup_dir,
            binary=retained_binary,
            digest=verified.digest,
            staging_root=verified.staging_root,
            state="COMPLETE",
            before=before,
            before_files=before_files,
            target=target,
            target_files=target_files,
            stage_dir=stage_dir,
        )
        clear_recovery(backup_dir)
        print("migrated active policy to V4.2")
        print(f"backup          : {backup_dir}")
        print(f"manifest        : {manifest_path(backup_dir)}")
        print(f"fingerprint     : {state.get('fingerprint')}")
        print(
            f"rollback        : {rollback_command(retained_binary, verified.digest, backup_dir, verified.staging_root)}"
        )
    finally:
        release_lock()


def rollback(backup: pathlib.Path | None) -> None:
    if backup is None:
        fail("rollback requires --backup; use the path recorded in MANIFEST.json")
    verified = validate_inputs()
    acquire_lock()
    try:
        quiet, activity_state, leases, tasks = runtime_quiescent()
        if not quiet:
            fail(
                "Runtime is not quiescent; refusing rollback "
                f"({activity_state} {leases} {tasks})"
            )
        backup = require_canonical_dir(backup)
        rollback_from(backup, verified.executable)
    finally:
        release_lock()


def verify() -> None:
    verified = validate_inputs(create_state=False)
    state = active_state(verified.executable)
    print_state("active state", state)
    print(f"runtime binding  : {state.get('runtime', {}).get('binding')}")
    status = subprocess.run(
        [str(verified.executable), "status", "--policy-dir", str(CONFIG_DIR), "--json"],
        capture_output=True,
        text=True,
        check=False,
        env=verified_environment(),
    )
    if status.stdout.strip():
        try:
            data = json.loads(status.stdout)
            print(f"project          : {data['project']['root']}")
            print(f"initialized      : {data['initialized']}")
            print(f"blocked          : {data['blocked_reason']}")
        except (json.JSONDecodeError, KeyError):
            pass
    if state.get("version") != "4.2" or state.get("validation") != "PASS":
        raise SystemExit(2)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    subparsers.add_parser("plan")
    apply_parser = subparsers.add_parser("apply")
    apply_parser.add_argument("--confirm", action="store_true")
    rollback_parser = subparsers.add_parser("rollback")
    rollback_parser.add_argument("--backup", type=pathlib.Path)
    subparsers.add_parser("verify")
    arguments = parser.parse_args()
    if arguments.command == "plan":
        raise SystemExit(0 if plan() else 2)
    if arguments.command == "apply":
        apply(arguments.confirm)
        return
    if arguments.command == "rollback":
        rollback(arguments.backup)
        return
    if arguments.command == "verify":
        verify()
        return


if __name__ == "__main__":
    main()
