# AgyFlow

Work within the authorized R0–R1 scope. Antigravity is the only intelligent Controller. The existing Runtime owns tasks, quotas, budgets, dispatch, evidence and leases. Read the audit before editing its integration points.

Use isolated fixtures. Keep production projects, sessions, Runtime data, global plugins, rules and credentials out of tests. Never use model inference from diagnostics. Keep the launcher blocked while the compatibility and ownership contracts are incomplete.

On the HPC host run builds, tests and Clippy under Slurm. Keep Cargo.lock in version control. Create local commits only.

## Windows portability (Batch W)

- One repository, one source: all platform-specific filesystem/process/discovery code lives behind `src/platform.rs` (`platform_unix.rs` reuses the rustix openat/O_NOFOLLOW semantics; `platform_windows.rs` uses std-only safe APIs with handle-level reparse-point rejection and `canonicalize` equality; `unsafe_code = forbid` and no new dependencies).
- Platform-independent logic (Profile/Effective/Registry/Authorization/M1–M10/fingerprints/golden vectors/CLI override/gate/Runtime contract) must stay shared and unchanged; do not fork or bypass security checks for Windows builds.
- HPC builds, tests, Clippy and cross-target checks stay on Slurm (`scripts/submit_slurm_verify.sh` for Linux; cross-target `cargo check/clippy --target x86_64-pc-windows-msvc|gnu` via Slurm). Windows native verification uses `scripts\verify.ps1` on the user's Windows machine.
- Cross-compilation does not equal native testing; Windows native/security/runtime acceptance stays pending until run on real Windows. Cross-building Windows EXE on HPC is optional/not required; the user performs native MSVC build and `scripts\verify.ps1` acceptance on Windows.
- W7.3 OMA work stays a local isolated read-only candidate (`08_oma-runtime-windows`, not published): do not activate production, change write runtime semantics (state machine/lease/dispatch/budget/quota), publish OMA source, or create a second Runtime/Controller without separate authorization. Keep policy files participating in fingerprints unchanged unless evidence is regenerated.
