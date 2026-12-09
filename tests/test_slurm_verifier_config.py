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


class SlurmVerifierCargoConfigTests(unittest.TestCase):
    def generate_config(self, registry_url):
        with tempfile.TemporaryDirectory(prefix="agyflow-cargo-config-") as root:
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
            environment = {
                **os.environ,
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
        output, config = self.generate_config(
            "https://github.com/rust-lang/crates.io-index"
        )
        self.assertEqual(output[0], "crates.io default")
        self.assertEqual(config["registries"]["crates-io"]["protocol"], "git")
        self.assertNotIn("source", config)


if __name__ == "__main__":
    unittest.main()
