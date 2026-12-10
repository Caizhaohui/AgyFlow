import os
import pathlib
import subprocess
import sys
import tempfile
import tomllib
import unittest


REPOSITORY = pathlib.Path(__file__).resolve().parents[1]
VERIFIER = REPOSITORY / "scripts" / "slurm_verify.sh"


def registry_configuration_program():
    source = VERIFIER.read_text()
    config_assignment = source.index("CARGO_REGISTRY_SETTINGS=")
    heredoc_start = source.index(
        '"$PYTHON_BIN" -I - <<\'PY\'\n', config_assignment
    ) + len('"$PYTHON_BIN" -I - <<\'PY\'\n')
    heredoc_end = source.index("\nPY\n)", heredoc_start)
    return source[heredoc_start:heredoc_end]


def checked_scratch_root():
    """Return a trusted scratch root whose ancestors carry no Cargo config.

    The generator merges configuration from every ancestor of the fixture
    repository, so a host-level `.cargo/config` would change the expected
    output and violate the isolated-fixture rule.
    """
    current_uid = os.geteuid()
    for candidate in ("/tmp/opencode", "/tmp", "/var/tmp"):
        root = pathlib.Path(candidate)
        try:
            metadata = root.stat()
        except OSError:
            continue
        owned_private = (
            metadata.st_uid in (0, current_uid) and metadata.st_mode & 0o022 == 0
        )
        root_sticky = (
            metadata.st_uid == 0 and metadata.st_mode & 0o1002 == 0o1002
        )
        if not (owned_private or root_sticky):
            continue
        if any(
            os.path.lexists(ancestor / name)
            for ancestor in root.parents
            for name in (".cargo/config", ".cargo/config.toml")
        ):
            continue
        return root
    raise unittest.SkipTest(
        "no trusted scratch root without ancestor Cargo configuration"
    )


class SlurmVerifierCargoConfigTests(unittest.TestCase):
    def generate_config(self, registry_url):
        scratch = checked_scratch_root()
        with tempfile.TemporaryDirectory(
            prefix="agyflow-cargo-config-", dir=scratch
        ) as root:
            fixture = pathlib.Path(root)
            original_cargo_home = fixture / "original-cargo-home"
            private_cargo_home = fixture / "private-cargo-home"
            repository = fixture / "checkout"
            snapshot = fixture / "snapshot"
            for directory in (
                original_cargo_home,
                private_cargo_home,
                repository,
                snapshot,
            ):
                directory.mkdir()
            # Explicit child environment only: inherited host settings such as
            # CARGO_REGISTRIES_CRATES_IO_PROTOCOL must not reach the fixture.
            environment = {
                "PATH": "/usr/bin:/bin",
                "LC_ALL": "C",
                "AGYFLOW_ORIGINAL_CARGO_HOME": str(original_cargo_home),
                "PRIVATE_CARGO_HOME_TO_CLEAN": str(private_cargo_home),
                "AGYFLOW_REPO_ROOT": str(repository),
                "AGYFLOW_SOURCE_SNAPSHOT_DIR": str(snapshot),
                "AGYFLOW_CARGO_REGISTRY_URL": registry_url,
            }
            result = subprocess.run(
                [sys.executable, "-I", "-c", registry_configuration_program()],
                cwd=REPOSITORY,
                env=environment,
                capture_output=True,
                text=True,
                check=True,
            )
            config = tomllib.loads(
                (private_cargo_home / "config.toml").read_text()
            )
            return result.stdout.splitlines(), config

    def test_shared_cache_configuration_disables_automatic_gc(self):
        _, config = self.generate_config("https://mirror.example.org/index")
        self.assertEqual(config["cache"]["auto-clean-frequency"], "never")

    def test_canonical_crates_io_override_uses_builtin_source(self):
        for registry_url, protocol in (
            ("https://index.crates.io/", "sparse"),
            ("https://github.com/rust-lang/crates.io-index", "git"),
        ):
            with self.subTest(registry_url=registry_url):
                output, config = self.generate_config(registry_url)
                self.assertEqual(output[0], "crates.io default")
                self.assertEqual(
                    config["registries"]["crates-io"]["protocol"], protocol
                )
                self.assertNotIn("source", config)


if __name__ == "__main__":
    unittest.main()
