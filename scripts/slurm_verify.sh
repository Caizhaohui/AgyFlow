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
target/release/agyflow init
grep -F "worktree = \"$(pwd)\"" .agyflow/project.toml
target/release/agyflow status --json
target/release/agyflow --version
sha256sum target/release/agyflow
