#!/bin/bash
#SBATCH --job-name=agyflow-verify
#SBATCH --partition=qfree
#SBATCH --cpus-per-task=4
#SBATCH --mem=8G
#SBATCH --time=00:30:00
#SBATCH --output=target/slurm-%j.log

set -euo pipefail
cd "${SLURM_SUBMIT_DIR:-$(dirname "$0")/..}"
export PATH="$HOME/.cargo/bin:$PATH"

hostname
git rev-parse HEAD
git status --porcelain
rustc --version
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
python3 - <<'PY'
import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

repo = pathlib.Path.cwd()
binary = (repo / "target/release/agyflow").resolve()
source_policy = repo / "policy/v4.2-candidate"
with tempfile.TemporaryDirectory(prefix="agyflow-slurm-verify-") as temporary:
    fixture = pathlib.Path(temporary).resolve(strict=True)
    project = fixture / "project"
    home = fixture / "home"
    xdg = fixture / "xdg"
    policy = fixture / "policy"
    runtime = fixture / "runtime"
    directories = (
        project,
        home,
        xdg,
        policy,
        runtime / "scripts",
        runtime / "src/oma",
    )
    for directory in directories:
        directory.mkdir(parents=True)

    for name in ("POLICY_V4.md", "ROUTING.yaml", "MODEL_REGISTRY.yaml", "RUNTIME_BINDING.yaml"):
        shutil.copyfile(source_policy / name, policy / name)
    binding_path = policy / "RUNTIME_BINDING.yaml"
    binding = binding_path.read_text()
    binding, count = re.subn(
        r"(?m)^deployed_runtime_path:.*$",
        f'deployed_runtime_path: "{runtime}"',
        binding,
    )
    assert count == 1, "candidate binding must contain one Runtime path"
    binding_path.write_text(binding)
    for name in ("scripts/oma_cli.py", "scripts/oma_runtime.py", "src/oma/lease.py"):
        (runtime / name).write_text("isolated fixture; never executed\n")

    environment = {
        "HOME": str(home),
        "XDG_CONFIG_HOME": str(xdg),
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
    }
    subprocess.run(
        ["git", "init", "--quiet"],
        cwd=project,
        env=environment,
        check=True,
    )

    def run(*arguments, expected=0):
        result = subprocess.run(
            [binary, "--policy-dir", policy, *arguments],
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
    assert "Project metadata created" in init.stdout
    metadata = (project / ".agyflow/project.toml").read_text()
    assert f'worktree = "{project}"' in metadata

    policy_result = run("policy", "--json")
    policy_json = json.loads(policy_result.stdout)
    assert policy_json["validation"] == "PASS"
    assert policy_json["runtime"]["binding"] == "PASS"

    status_result = run("status", "--json")
    status_json = json.loads(status_result.stdout)
    assert status_json["initialized"] is True
    assert status_json["policy"]["validation"] == "PASS"

    gate_result = run("gate", "--json", expected=2)
    assert json.loads(gate_result.stdout)["decision"] == "DENY"
    for command in ("start", "resume"):
        launch = run(command, "--dry-run", expected=2)
        assert "verified_launch_arguments = []" in launch.stdout

    run("--version")
PY
sha256sum target/release/agyflow
