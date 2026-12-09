import hashlib
import os
import pathlib
import shlex
import stat
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "scripts"))
import policy_migration


def trusted_parent(parent, uid):
    for directory in (parent, *parent.parents):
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
    return True


def has_git_marker(path):
    for directory in (path, *path.parents):
        if os.path.lexists(directory / ".git"):
            return True
    return False


def inside_git_repository(directory):
    result = subprocess.run(
        ["git", "rev-parse", "--is-inside-work-tree"],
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


class PolicyBinaryBindingTests(unittest.TestCase):
    def setUp(self):
        uid = os.geteuid()
        # Fixed scratch roots only: inherited TMPDIR may point into production
        # directories that ownership alone does not authorize for testing.
        candidates = ["/tmp/opencode", "/tmp", "/var/tmp"]
        seen = set()
        self.temporary = None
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
            if (
                not trusted_parent(parent, uid)
                or has_git_marker(parent)
                or inside_git_repository(parent)
            ):
                continue
            try:
                temporary = tempfile.TemporaryDirectory(
                    prefix="agyflow-policy-test-", dir=parent
                )
            except OSError:
                continue
            self.temporary = temporary
            self.root = pathlib.Path(temporary.name)
            probe = self.root / ".exec-probe"
            try:
                probe.write_text("#!/bin/sh\nexit 0\n")
                probe.chmod(0o700)
                result = subprocess.run(
                    [str(probe)],
                    env={"PATH": "/usr/bin:/bin"},
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    check=False,
                )
            except OSError:
                temporary.cleanup()
                self.temporary = None
                continue
            probe.unlink(missing_ok=True)
            if result.returncode == 0:
                self.addCleanup(temporary.cleanup)
                break
            temporary.cleanup()
            self.temporary = None
        if self.temporary is None:
            self.fail("no trusted executable temporary directory is available")

    def test_policy_call_uses_selected_binary_not_path_lookup(self):
        selected = self.root / "selected binary"
        path_dir = self.root / "path"
        path_dir.mkdir()
        path_binary = path_dir / "agyflow"
        selected.write_text("#!/bin/sh\nprintf '{\"binary\":\"selected\"}\\n'\n")
        path_binary.write_text("#!/bin/sh\nprintf '{\"binary\":\"PATH\"}\\n'\n")
        selected.chmod(0o700)
        path_binary.chmod(0o700)

        with mock.patch.object(policy_migration, "BIN", pathlib.Path("agyflow")):
            with mock.patch.dict(os.environ, {"PATH": str(path_dir)}):
                result = policy_migration.run_policy(None, selected.resolve())

        self.assertEqual(result, {"binary": "selected"})

    def test_rollback_command_binds_and_quotes_selected_binary(self):
        binary = self.root / "verified binary"
        digest = "a" * 64
        backup = self.root / "policy backup"

        command = policy_migration.rollback_command(binary, digest, backup)
        words = shlex.split(command)

        self.assertEqual(words[0], f"AGYFLOW_BIN={binary}")
        self.assertEqual(words[1], f"AGYFLOW_BIN_SHA256={digest}")
        self.assertEqual(words[-2:], ["--backup", str(backup)])
        self.assertEqual(words[2], str(policy_migration.REPO / "scripts/migrate_policy_v42.sh"))

    def test_migration_requires_an_explicit_verified_binary(self):
        with mock.patch.object(policy_migration, "BIN", None):
            with self.assertRaises(SystemExit) as raised:
                policy_migration.validate_inputs(create_state=False)

        self.assertEqual(raised.exception.code, 2)

    def test_migration_requires_the_verified_digest(self):
        with mock.patch.object(policy_migration, "BIN", self.root / "binary"):
            with mock.patch.object(policy_migration, "DIGEST_OVERRIDE", None):
                with self.assertRaises(SystemExit) as raised:
                    policy_migration.validate_inputs(create_state=False)

        self.assertEqual(raised.exception.code, 2)

    def test_migration_fails_closed_when_staged_binary_cannot_execute(self):
        executable = self.root / "verified binary"
        executable.write_text("#!/bin/sh\nexit 0\n")
        executable.chmod(0o700)
        digest = hashlib.sha256(executable.read_bytes()).hexdigest()

        real_mkdtemp = tempfile.mkdtemp
        preflight_calls = []

        def staging_mkdtemp(*args, **kwargs):
            # Keep every staging attempt inside the fixture scratch area.
            kwargs["dir"] = self.root
            return real_mkdtemp(*args, **kwargs)

        def failing_run(*args, **kwargs):
            preflight_calls.append(args)
            raise OSError(13, "Permission denied")

        with mock.patch.object(policy_migration, "BIN", executable):
            with mock.patch.object(policy_migration, "DIGEST_OVERRIDE", digest):
                with mock.patch.object(
                    policy_migration.tempfile,
                    "mkdtemp",
                    side_effect=staging_mkdtemp,
                ):
                    with mock.patch.object(
                        policy_migration.subprocess,
                        "run",
                        side_effect=failing_run,
                    ):
                        with self.assertRaises(SystemExit) as raised:
                            policy_migration.validate_inputs(create_state=False)

        self.assertEqual(raised.exception.code, 2)
        self.assertTrue(preflight_calls)


if __name__ == "__main__":
    unittest.main()
