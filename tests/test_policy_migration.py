import os
import pathlib
import shlex
import stat
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "scripts"))
import policy_migration


class PolicyBinaryBindingTests(unittest.TestCase):
    def setUp(self):
        temporary_root = pathlib.Path("/tmp")
        metadata = temporary_root.lstat()
        if (
            not stat.S_ISDIR(metadata.st_mode)
            or metadata.st_uid != 0
            or metadata.st_mode & 0o7002 != 0o1002
            or temporary_root.resolve(strict=True) != temporary_root
        ):
            self.fail("/tmp is not a trusted root-owned sticky temporary directory")
        self.temporary = tempfile.TemporaryDirectory(
            prefix="agyflow-policy-test-", dir=temporary_root
        )
        self.addCleanup(self.temporary.cleanup)
        self.root = pathlib.Path(self.temporary.name)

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
        backup = self.root / "policy backup"

        command = policy_migration.rollback_command(binary, backup)
        words = shlex.split(command)

        self.assertEqual(words[0], f"AGYFLOW_BIN={binary}")
        self.assertEqual(words[-2:], ["--backup", str(backup)])
        self.assertEqual(words[1], str(policy_migration.REPO / "scripts/migrate_policy_v42.sh"))


if __name__ == "__main__":
    unittest.main()
