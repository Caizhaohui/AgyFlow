import hashlib
import json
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


class MigrationProcessBoundaryTests(unittest.TestCase):
    def trusted_scratch(self):
        uid = os.geteuid()
        for candidate in ("/tmp/opencode", "/tmp", "/var/tmp"):
            requested = pathlib.Path(os.path.abspath(candidate))
            try:
                parent = requested.resolve(strict=True)
            except (OSError, RuntimeError):
                continue
            if (
                parent == requested
                and parent.is_dir()
                and trusted_parent(parent, uid)
                and not has_git_marker(parent)
                and not inside_git_repository(parent)
            ):
                temporary = tempfile.TemporaryDirectory(
                    prefix="agyflow-migration-boundary-'", dir=parent
                )
                root = pathlib.Path(temporary.name).resolve()
                if not has_git_marker(root):
                    return temporary, root
                temporary.cleanup()
        self.skipTest("no trusted scratch root without host Git configuration")

    def test_recovery_markers_fail_closed_until_completed(self):
        temporary, root = self.trusted_scratch()
        with temporary:
            state_dir = root / "state"
            state_dir.mkdir()
            recovery = state_dir / "recovery.json"
            original_state = policy_migration.STATE_DIR
            original_recovery = policy_migration.RECOVERY
            policy_migration.STATE_DIR = state_dir
            policy_migration.RECOVERY = recovery
            try:
                for state in ("IN_PROGRESS", "ROLLBACK_IN_PROGRESS"):
                    recovery.write_text(
                        json.dumps({"state": state, "backup_dir": "/safe/backup"}),
                        encoding="utf-8",
                    )
                    with self.assertRaises(SystemExit) as blocked:
                        policy_migration.check_recovery()
                    self.assertEqual(blocked.exception.code, 2)
                    self.assertTrue(recovery.exists())

                recovery.write_text(
                    json.dumps({"state": "COMPLETE"}), encoding="utf-8"
                )
                policy_migration.check_recovery()
                self.assertFalse(recovery.exists())

                recovery.write_text("{broken", encoding="utf-8")
                with self.assertRaises(SystemExit):
                    policy_migration.check_recovery()
            finally:
                policy_migration.STATE_DIR = original_state
                policy_migration.RECOVERY = original_recovery

    def test_runtime_process_reads_proc_without_path_tools(self):
        temporary, root = self.trusted_scratch()
        with temporary:
            proc = root / "proc"
            (proc / "1").mkdir(parents=True)
            (proc / "2").mkdir(parents=True)
            (proc / "1/cmdline").write_bytes(
                b"/usr/bin/python3\x00/authority/oma_runtime.py\x00"
            )
            (proc / "2/cmdline").write_bytes(b"/usr/bin/sleep\x001\x00")
            self.assertEqual(
                policy_migration.runtime_process(proc),
                "RUNNING",
            )
            (proc / "1/cmdline").unlink()
            self.assertEqual(
                policy_migration.runtime_process(proc),
                "NOT_RUNNING",
            )
            self.assertEqual(
                policy_migration.runtime_process(root / "missing"),
                "UNKNOWN",
            )

    def test_wrapper_selects_absolute_interpreter_without_path_lookup(self):
        temporary, root = self.trusted_scratch()
        with temporary:
            marker = root / "interpreter-invocation"
            interpreter = root / "stub-python"
            interpreter.write_text(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$AGYFLOW_STUB_MARKER\"\nexit 42\n"
            )
            interpreter.chmod(0o700)
            wrapper = (
                pathlib.Path(__file__).resolve().parents[1]
                / "scripts/migrate_policy_v42.sh"
            )
            environment = {
                "PATH": "/usr/bin:/bin",
                "LC_ALL": "C",
                "AGYFLOW_PYTHON": str(interpreter),
                "AGYFLOW_STUB_MARKER": str(marker),
            }
            result = subprocess.run(
                [str(wrapper), "--probe"],
                env=environment,
                cwd=root,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
            self.assertEqual(result.returncode, 42)
            self.assertIn("policy_migration.py", marker.read_text())
            self.assertIn("--probe", marker.read_text())

    def test_wrapper_rejects_relative_and_checkout_interpreters(self):
        wrapper = (
            pathlib.Path(__file__).resolve().parents[1]
            / "scripts/migrate_policy_v42.sh"
        )
        environment = {
            "PATH": "/usr/bin:/bin",
            "LC_ALL": "C",
            "AGYFLOW_PYTHON": "relative-python",
        }
        result = subprocess.run(
            [str(wrapper), "plan"],
            env=environment,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )
        self.assertEqual(result.returncode, 2)
        self.assertIn(b"absolute Python interpreter", result.stderr)

        environment["AGYFLOW_PYTHON"] = str(wrapper)
        result = subprocess.run(
            [str(wrapper), "plan"],
            env=environment,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )
        self.assertEqual(result.returncode, 2)
        self.assertIn(b"must not live in the checkout", result.stderr)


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

    def test_rollback_command_records_a_custom_staging_root(self):
        binary = self.root / "verified binary"
        digest = "a" * 64
        backup = self.root / "policy backup"
        staging = self.root / "exec staging"

        command = policy_migration.rollback_command(
            binary, digest, backup, staging
        )
        words = shlex.split(command)

        self.assertEqual(words[0], f"AGYFLOW_BIN={binary}")
        self.assertEqual(words[1], f"AGYFLOW_BIN_SHA256={digest}")
        self.assertEqual(words[2], f"AGYFLOW_STAGING_DIR={staging}")
        self.assertEqual(words[-2:], ["--backup", str(backup)])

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
            preflight_calls.append(args[0])
            raise OSError(13, "Permission denied")

        with mock.patch.object(policy_migration, "BIN", executable):
            with mock.patch.object(policy_migration, "DIGEST_OVERRIDE", digest):
                with mock.patch.object(
                    policy_migration.tempfile,
                    "mkdtemp",
                    side_effect=staging_mkdtemp,
                ):
                    with mock.patch.object(
                        policy_migration, "trusted_staging_root", return_value=True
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
        self.assertTrue(
            all(command[-1] == "--version" for command in preflight_calls)
        )

    def test_apply_reuses_verified_binary_for_planning(self):
        verified = policy_migration.VerifiedBinary(
            original=self.root / "published",
            executable=self.root / "staged",
            digest="a" * 64,
        )
        plan_inputs = []
        fixture_lock = self.root / "policy-migration.lock.d"

        with mock.patch.object(
            policy_migration, "validate_inputs", return_value=verified
        ) as validate:
            with mock.patch.object(policy_migration, "LOCK_DIR", fixture_lock):
                with mock.patch.object(policy_migration, "acquire_lock"):
                    with mock.patch.object(policy_migration, "release_lock"):
                        with mock.patch.object(policy_migration, "check_recovery"):
                            with mock.patch.object(
                                policy_migration,
                                "_plan_verified",
                                side_effect=(
                                    lambda item: plan_inputs.append(item) or False
                                ),
                            ):
                                with self.assertRaises(SystemExit) as raised:
                                    policy_migration.apply(confirm=True)

        self.assertEqual(raised.exception.code, 2)
        validate.assert_called_once_with()
        self.assertEqual(plan_inputs, [verified])

    def test_trusted_staging_root_rejects_alias_and_unsafe_permissions(self):
        target = self.root / "target"
        target.mkdir()
        alias = self.root / "alias"
        alias.symlink_to(target, target_is_directory=True)
        unsafe = self.root / "unsafe"
        unsafe.mkdir()
        unsafe.chmod(0o777)

        self.assertFalse(policy_migration.trusted_staging_root(alias))
        self.assertFalse(policy_migration.trusted_staging_root(unsafe))
        self.assertTrue(policy_migration.trusted_staging_root(target))

    def test_trusted_staging_root_rejects_git_worktree(self):
        repository = self.root / "unrelated-worktree"
        staging = repository / "scratch"
        staging.mkdir(parents=True)
        (repository / ".git").mkdir()

        self.assertFalse(policy_migration.trusted_staging_root(staging))

    def test_readable_nonexecutable_artifact_stages_in_first_trusted_root(self):
        executable = self.root / "verified binary"
        executable.write_text("#!/bin/sh\nexit 0\n")
        executable.chmod(0o600)
        digest = hashlib.sha256(executable.read_bytes()).hexdigest()
        config_dir = self.root / "config"
        candidate_dir = self.root / "candidate"
        config_dir.mkdir()
        candidate_dir.mkdir()
        for directory in (config_dir, candidate_dir):
            for name in policy_migration.FILES:
                (directory / name).write_text("fixture\n")

        trusted_roots = []
        staging_roots = []
        real_mkdtemp = tempfile.mkdtemp

        def trusted_root(path):
            trusted_roots.append(str(path))
            return str(path) == "/tmp"

        def staging_mkdtemp(*args, **kwargs):
            staging_roots.append(kwargs["dir"])
            kwargs["dir"] = self.root
            return real_mkdtemp(*args, **kwargs)

        with mock.patch.object(policy_migration, "BIN", executable):
            with mock.patch.object(policy_migration, "DIGEST_OVERRIDE", digest):
                with mock.patch.object(policy_migration, "CONFIG_DIR", config_dir):
                    with mock.patch.object(policy_migration, "CANDIDATE", candidate_dir):
                        with mock.patch.dict(os.environ):
                            # Exercise the default search order regardless of a
                            # developer's host-level staging override.
                            os.environ.pop("AGYFLOW_STAGING_DIR", None)
                            with mock.patch.object(
                                policy_migration,
                                "trusted_staging_root",
                                trusted_root,
                            ):
                                with mock.patch.object(
                                    policy_migration.tempfile,
                                    "mkdtemp",
                                    side_effect=staging_mkdtemp,
                                ):
                                    verified = policy_migration.validate_inputs(
                                        create_state=False
                                    )

        self.addCleanup(policy_migration._cleanup_verified_bin_dirs)
        self.assertEqual(trusted_roots, ["/tmp/opencode", "/tmp"])
        self.assertEqual(staging_roots, ["/tmp"])
        self.assertEqual(verified.original, executable.resolve())
        self.assertEqual(verified.executable.read_bytes(), executable.read_bytes())
        self.assertEqual(stat.S_IMODE(executable.stat().st_mode), 0o600)

    def test_explicit_staging_dir_is_tried_first(self):
        executable = self.root / "verified binary"
        executable.write_text("#!/bin/sh\nexit 0\n")
        executable.chmod(0o700)
        digest = hashlib.sha256(executable.read_bytes()).hexdigest()
        config_dir = self.root / "config"
        candidate_dir = self.root / "candidate"
        config_dir.mkdir()
        candidate_dir.mkdir()
        for directory in (config_dir, candidate_dir):
            for name in policy_migration.FILES:
                (directory / name).write_text("fixture\n")

        explicit = self.root / "explicit-staging"
        explicit.mkdir()
        trusted_roots = []
        real_mkdtemp = tempfile.mkdtemp

        def trusted_root(path):
            trusted_roots.append(str(path))
            return True

        def staging_mkdtemp(*args, **kwargs):
            kwargs["dir"] = self.root
            return real_mkdtemp(*args, **kwargs)

        with mock.patch.dict(
            os.environ, {"AGYFLOW_STAGING_DIR": str(explicit)}
        ):
            with mock.patch.object(policy_migration, "BIN", executable):
                with mock.patch.object(policy_migration, "DIGEST_OVERRIDE", digest):
                    with mock.patch.object(policy_migration, "CONFIG_DIR", config_dir):
                        with mock.patch.object(
                            policy_migration, "CANDIDATE", candidate_dir
                        ):
                            with mock.patch.object(
                                policy_migration,
                                "trusted_staging_root",
                                trusted_root,
                            ):
                                with mock.patch.object(
                                    policy_migration.tempfile,
                                    "mkdtemp",
                                    side_effect=staging_mkdtemp,
                                ):
                                    policy_migration.validate_inputs(
                                        create_state=False
                                    )

        self.addCleanup(policy_migration._cleanup_verified_bin_dirs)
        self.assertEqual(trusted_roots[0], str(explicit))

    def test_relative_staging_dir_is_saved_as_an_absolute_path(self):
        executable = self.root / "verified binary"
        executable.write_text("#!/bin/sh\nexit 0\n")
        executable.chmod(0o700)
        digest = hashlib.sha256(executable.read_bytes()).hexdigest()
        config_dir = self.root / "config"
        candidate_dir = self.root / "candidate"
        config_dir.mkdir()
        candidate_dir.mkdir()
        for directory in (config_dir, candidate_dir):
            for name in policy_migration.FILES:
                (directory / name).write_text("fixture\n")

        relative_staging = self.root / "relative-staging"
        relative_staging.mkdir()
        real_mkdtemp = tempfile.mkdtemp
        previous_cwd = os.getcwd()

        def staging_mkdtemp(*args, **kwargs):
            kwargs["dir"] = self.root
            return real_mkdtemp(*args, **kwargs)

        os.chdir(self.root)
        try:
            with mock.patch.dict(
                os.environ, {"AGYFLOW_STAGING_DIR": "relative-staging"}
            ):
                with mock.patch.object(policy_migration, "BIN", executable):
                    with mock.patch.object(
                        policy_migration, "DIGEST_OVERRIDE", digest
                    ):
                        with mock.patch.object(
                            policy_migration, "CONFIG_DIR", config_dir
                        ):
                            with mock.patch.object(
                                policy_migration, "CANDIDATE", candidate_dir
                            ):
                                with mock.patch.object(
                                    policy_migration,
                                    "trusted_staging_root",
                                    return_value=True,
                                ):
                                    with mock.patch.object(
                                        policy_migration.tempfile,
                                        "mkdtemp",
                                        side_effect=staging_mkdtemp,
                                    ):
                                        verified = policy_migration.validate_inputs(
                                            create_state=False
                                        )
        finally:
            os.chdir(previous_cwd)

        self.addCleanup(policy_migration._cleanup_verified_bin_dirs)
        self.assertEqual(verified.staging_root, relative_staging.resolve())

    def test_staging_symlink_dotdot_uses_the_validated_absolute_path(self):
        executable = self.root / "verified binary"
        executable.write_text("#!/bin/sh\nexit 0\n")
        executable.chmod(0o700)
        digest = hashlib.sha256(executable.read_bytes()).hexdigest()
        config_dir = self.root / "config"
        candidate_dir = self.root / "candidate"
        config_dir.mkdir()
        candidate_dir.mkdir()
        for directory in (config_dir, candidate_dir):
            for name in policy_migration.FILES:
                (directory / name).write_text("fixture\n")

        link = self.root / "link"
        link.symlink_to(self.root, target_is_directory=True)
        spelling = f"{link}/.."

        trusted_roots = []
        staging_dirs = []
        real_mkdtemp = tempfile.mkdtemp

        def trusted_root(path):
            trusted_roots.append(str(path))
            return True

        def staging_mkdtemp(*args, **kwargs):
            staging_dirs.append(kwargs["dir"])
            kwargs["dir"] = self.root
            return real_mkdtemp(*args, **kwargs)

        with mock.patch.dict(
            os.environ, {"AGYFLOW_STAGING_DIR": spelling}
        ):
            with mock.patch.object(policy_migration, "BIN", executable):
                with mock.patch.object(policy_migration, "DIGEST_OVERRIDE", digest):
                    with mock.patch.object(policy_migration, "CONFIG_DIR", config_dir):
                        with mock.patch.object(
                            policy_migration, "CANDIDATE", candidate_dir
                        ):
                            with mock.patch.object(
                                policy_migration,
                                "trusted_staging_root",
                                trusted_root,
                            ):
                                with mock.patch.object(
                                    policy_migration.tempfile,
                                    "mkdtemp",
                                    side_effect=staging_mkdtemp,
                                ):
                                    verified = policy_migration.validate_inputs(
                                        create_state=False
                                    )

        self.addCleanup(policy_migration._cleanup_verified_bin_dirs)
        expected = str(self.root)
        self.assertEqual(trusted_roots[0], expected)
        self.assertEqual(staging_dirs[0], expected)
        self.assertEqual(str(verified.staging_root), expected)


if __name__ == "__main__":
    unittest.main()
