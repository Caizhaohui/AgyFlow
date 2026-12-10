import os
import pathlib
import stat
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
    return any(
        os.path.lexists(directory / ".git")
        for directory in (path, *path.parents)
    )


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


def has_ancestor_cargo_config(parent):
    return any(
        os.path.lexists(directory / name)
        for directory in (parent, *parent.parents)
        for name in (".cargo/config", ".cargo/config.toml")
    )


def checked_scratch_root():
    """Return a trusted scratch root isolated from host projects and settings.

    The generator merges configuration from every ancestor of the fixture
    repository, so a host-level `.cargo/config` would change the expected
    output, and a fixture inside a checkout or project directory would violate
    the isolated-fixture rule. Apply the same canonical-path, ownership, Git,
    and Cargo-config checks the verifier requires before creating anything.
    """
    uid = os.geteuid()
    for candidate in ("/tmp/opencode", "/tmp", "/var/tmp"):
        requested = pathlib.Path(os.path.abspath(candidate))
        try:
            parent = requested.resolve(strict=True)
        except (OSError, RuntimeError):
            continue
        if parent != requested or not parent.is_dir():
            continue
        if not trusted_parent(parent, uid):
            continue
        if has_git_marker(parent) or inside_git_repository(parent):
            continue
        if has_ancestor_cargo_config(parent):
            continue
        return parent
    raise unittest.SkipTest(
        "no trusted scratch root without host Cargo configuration"
    )


class SlurmVerifierCargoConfigTests(unittest.TestCase):
    def generate_config(
        self,
        registry_url=None,
        snapshot_config=None,
        prepare=None,
        cargo_home_config=None,
        cargo_home_symlink=None,
        host_triple=None,
        build_target_env=None,
    ):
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
            if cargo_home_config is not None:
                (original_cargo_home / "config.toml").write_text(
                    cargo_home_config(original_cargo_home, repository)
                )
            if cargo_home_symlink is not None:
                cargo_home_symlink(original_cargo_home, repository)
            if snapshot_config is not None:
                (snapshot / ".cargo").mkdir()
                (snapshot / ".cargo/config.toml").write_text(snapshot_config)
            if prepare is not None:
                prepare(repository, snapshot)
            # Explicit child environment only: inherited host settings such as
            # CARGO_REGISTRIES_CRATES_IO_PROTOCOL must not reach the fixture.
            environment = {
                "PATH": "/usr/bin:/bin",
                "LC_ALL": "C",
                "AGYFLOW_ORIGINAL_CARGO_HOME": str(original_cargo_home),
                "PRIVATE_CARGO_HOME_TO_CLEAN": str(private_cargo_home),
                "AGYFLOW_REPO_ROOT": str(repository),
                "AGYFLOW_SOURCE_SNAPSHOT_DIR": str(snapshot),
            }
            if registry_url is not None:
                environment["AGYFLOW_CARGO_REGISTRY_URL"] = registry_url
            if host_triple is not None:
                environment["AGYFLOW_HOST_TRIPLE"] = host_triple
            if build_target_env is not None:
                environment["AGYFLOW_CARGO_BUILD_TARGET"] = build_target_env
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
            return result.stdout.splitlines(), config, snapshot

    def test_shared_cache_configuration_disables_automatic_gc(self):
        _, config, _ = self.generate_config("https://mirror.example.org/index")
        self.assertEqual(config["cache"]["auto-clean-frequency"], "never")

    def test_canonical_crates_io_override_uses_builtin_source(self):
        for registry_url, protocol in (
            ("https://index.crates.io/", "sparse"),
            ("https://github.com/rust-lang/crates.io-index", "git"),
        ):
            with self.subTest(registry_url=registry_url):
                output, config, _ = self.generate_config(registry_url)
                self.assertEqual(output[0], "crates.io default")
                self.assertEqual(
                    config["registries"]["crates-io"]["protocol"], protocol
                )
                self.assertNotIn("source", config)

    def test_snapshot_relative_local_source_maps_into_snapshot(self):
        def prepare(repository, snapshot):
            (repository / "vendor").mkdir()
            (repository / "vendor/marker").write_text("x")
            (snapshot / "vendor").mkdir()
            (snapshot / "vendor/marker").write_text("x")

        output, config, snapshot = self.generate_config(
            snapshot_config=(
                '[source.crates-io]\nreplace-with = "agyflow-local"\n\n'
                '[source.agyflow-local]\ndirectory = "vendor"\n'
            ),
            prepare=prepare,
        )
        self.assertEqual(output[0], "local directory")
        self.assertEqual(
            config["source"]["agyflow-configured-local-source"]["directory"],
            str(snapshot / "vendor"),
        )

    def test_untracked_snapshot_local_source_fails_closed(self):
        def prepare(repository, snapshot):
            (repository / "untracked").mkdir()
            (repository / "untracked/marker").write_text("x")

        with self.assertRaises(subprocess.CalledProcessError) as raised:
            self.generate_config(
                snapshot_config=(
                    '[source.crates-io]\nreplace-with = "agyflow-local"\n\n'
                    '[source.agyflow-local]\ndirectory = "untracked"\n'
                ),
                prepare=prepare,
            )
        self.assertIn(
            "unavailable in the pinned snapshot", raised.exception.stderr
        )

    def test_snapshot_local_source_escaping_snapshot_is_rejected(self):
        with self.assertRaises(subprocess.CalledProcessError) as raised:
            self.generate_config(
                snapshot_config=(
                    '[source.crates-io]\nreplace-with = "agyflow-local"\n\n'
                    '[source.agyflow-local]\ndirectory = ".."\n'
                ),
            )
        self.assertIn(
            "escapes the pinned snapshot", raised.exception.stderr
        )

    def test_checkout_local_source_from_cargo_home_maps_into_snapshot(self):
        def prepare(repository, snapshot):
            for base in (repository, snapshot):
                (base / "vendor").mkdir()
                (base / "vendor/marker").write_text("x")

        def cargo_home_config(original_cargo_home, repository):
            vendor = repository / "vendor"
            return (
                '[source.crates-io]\nreplace-with = "agyflow-home"\n\n'
                '[source.agyflow-home]\ndirectory = "' + str(vendor) + '"\n'
            )

        output, config, snapshot = self.generate_config(
            cargo_home_config=cargo_home_config,
            prepare=prepare,
        )
        self.assertEqual(output[0], "local directory")
        self.assertEqual(
            config["source"]["agyflow-configured-local-source"]["directory"],
            str(snapshot / "vendor"),
        )

    def test_untracked_checkout_source_from_cargo_home_fails_closed(self):
        def prepare(repository, snapshot):
            (repository / "vendor").mkdir()
            (repository / "vendor/marker").write_text("x")

        def cargo_home_config(original_cargo_home, repository):
            vendor = repository / "vendor"
            return (
                '[source.crates-io]\nreplace-with = "agyflow-home"\n\n'
                '[source.agyflow-home]\ndirectory = "' + str(vendor) + '"\n'
            )

        with self.assertRaises(subprocess.CalledProcessError) as raised:
            self.generate_config(
                cargo_home_config=cargo_home_config,
                prepare=prepare,
            )
        self.assertIn(
            "unavailable in the pinned snapshot", raised.exception.stderr
        )

    def test_untracked_checkout_symlink_redirect_fails_closed(self):
        def prepare(repository, snapshot):
            external = snapshot.parent / "external-vendor"
            (external / "crate").mkdir(parents=True)
            (repository / "vendor").symlink_to(
                external, target_is_directory=True
            )

        def cargo_home_config(original_cargo_home, repository):
            vendor = repository / "vendor"
            return (
                '[source.crates-io]\nreplace-with = "agyflow-home"\n\n'
                '[source.agyflow-home]\ndirectory = "' + str(vendor) + '"\n'
            )

        with self.assertRaises(subprocess.CalledProcessError) as raised:
            self.generate_config(
                cargo_home_config=cargo_home_config,
                prepare=prepare,
            )
        self.assertIn(
            "unavailable in the pinned snapshot", raised.exception.stderr
        )

    def test_cargo_home_config_symlink_into_checkout_is_rejected(self):
        def prepare(repository, snapshot):
            (repository / "leak.toml").write_text(
                '[source.crates-io]\nreplace-with = "x"\n\n'
                '[source.x]\ndirectory = "/tmp"\n'
            )

        def cargo_home_symlink(original_cargo_home, repository):
            (original_cargo_home / "config.toml").symlink_to(
                repository / "leak.toml"
            )

        with self.assertRaises(subprocess.CalledProcessError) as raised:
            self.generate_config(
                cargo_home_symlink=cargo_home_symlink,
                prepare=prepare,
            )
        self.assertIn(
            "resolves inside the live checkout", raised.exception.stderr
        )

    def test_non_host_build_target_is_rejected(self):
        with self.assertRaises(subprocess.CalledProcessError) as raised:
            self.generate_config(
                snapshot_config=(
                    '[build]\ntarget = "aarch64-unknown-linux-gnu"\n'
                ),
            )
        self.assertIn("non-host build target", raised.exception.stderr)

    def test_host_tuple_build_target_is_accepted(self):
        output, _, _ = self.generate_config(
            snapshot_config='[build]\ntarget = "host-tuple"\n'
        )
        self.assertEqual(output[0], "crates.io default")

    def test_matching_host_triple_build_target_is_accepted(self):
        output, _, _ = self.generate_config(
            snapshot_config='[build]\ntarget = "x86_64-unknown-linux-gnu"\n',
            host_triple="x86_64-unknown-linux-gnu",
        )
        self.assertEqual(output[0], "crates.io default")

    def test_host_env_override_shadows_cross_config_target(self):
        output, _, _ = self.generate_config(
            snapshot_config=(
                '[build]\ntarget = "aarch64-unknown-linux-gnu"\n'
            ),
            host_triple="x86_64-unknown-linux-gnu",
            build_target_env="x86_64-unknown-linux-gnu",
        )
        self.assertEqual(output[0], "crates.io default")

    def test_scalar_target_override_follows_cargo_precedence(self):
        def cargo_home_config(original_cargo_home, repository):
            return '[build]\ntarget = "aarch64-unknown-linux-gnu"\n'

        output, _, _ = self.generate_config(
            cargo_home_config=cargo_home_config,
            snapshot_config='[build]\ntarget = "x86_64-unknown-linux-gnu"\n',
            host_triple="x86_64-unknown-linux-gnu",
        )
        self.assertEqual(output[0], "crates.io default")

    def test_layered_target_arrays_are_all_evaluated(self):
        def cargo_home_config(original_cargo_home, repository):
            return '[build]\ntarget = ["aarch64-unknown-linux-gnu"]\n'

        with self.assertRaises(subprocess.CalledProcessError) as raised:
            self.generate_config(
                cargo_home_config=cargo_home_config,
                snapshot_config='[build]\ntarget = "host-tuple"\n',
            )
        self.assertIn("non-host build target", raised.exception.stderr)

    def test_environment_cross_target_is_rejected(self):
        with self.assertRaises(subprocess.CalledProcessError) as raised:
            self.generate_config(
                host_triple="x86_64-unknown-linux-gnu",
                build_target_env="aarch64-unknown-linux-gnu",
            )
        self.assertIn("CARGO_BUILD_TARGET", raised.exception.stderr)

    def test_external_vendor_directory_symlink_is_rejected(self):
        def cargo_home_config(original_cargo_home, repository):
            external = repository.parent / "external-vendor"
            (external / "crate").mkdir(parents=True, exist_ok=True)
            beyond = repository.parent / "beyond-vendor"
            (beyond / "crate").mkdir(parents=True, exist_ok=True)
            (external / "linkdir").symlink_to(
                beyond, target_is_directory=True
            )
            return (
                '[source.crates-io]\nreplace-with = "agyflow-home"\n\n'
                '[source.agyflow-home]\ndirectory = "' + str(external) + '"\n'
            )

        with self.assertRaises(subprocess.CalledProcessError) as raised:
            self.generate_config(cargo_home_config=cargo_home_config)
        self.assertIn("directory symlink", raised.exception.stderr)


if __name__ == "__main__":
    unittest.main()
