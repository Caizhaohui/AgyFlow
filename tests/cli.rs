#![cfg(unix)]

use std::{
    env, fs, io,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, PermissionsExt, symlink},
    },
    path::{Path, PathBuf},
    process::{Command, Output},
};

use rustix::fs::{CWD, Mode, mkfifoat};
use rustix::process::geteuid;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

fn quoted_path(path: &Path) -> io::Result<String> {
    let path = path
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "fixture path is not UTF-8"))?;
    serde_json::to_string(path).map_err(io::Error::other)
}

const POLICY: &str = "# Collaboration Policy (V4.2)\n\n## Independent Review\n\n- Reviewers must use an independent session.\n- Reviewers must not have participated in implementation.\n- Review evidence must bind to the Git revision.\n- Material changes require review of the new Git revision.\n";
const ROUTES: &str = r#"
schema: v4.routing
version: 2
roles:
  R0_CONTROLLER:
    primary: agy_gemini_hydrogen_medium
    controller_exclusivity: STRICT_ANTIGRAVITY_CONTROLLER
  R2_ARCHITECT:
    primary: codex_gpt_6_2_astra
    effort: high
  R3_PRIMARY_DEVELOPER:
    primary: opencode_glm_5_4
    quota_fallback: opencode_gemini_4_hydrogen
    secondary_quota_fallback: opencode_deepseek_flash
  R4_SECONDARY_DEVELOPER:
    primary: opencode_glm_5_3_flash
    quota_fallback: opencode_gemini_4_hydrogen
    secondary_quota_fallback: opencode_deepseek_flash
  R7_SCIENTIFIC_ANALYST:
    primary: agy_gemini_neon_high
  R8_INDEPENDENT_REVIEWER:
    primary: codex_gpt_6_2_sol
    routine_effort: high
    critical_effort: high
    independent_non_gpt_fallback: agy_gemini_neon_high
complexity_levels:
  L2_ROUTINE_ENGINEERING: R4_SECONDARY_DEVELOPER
  L3_COMPLEX_ENGINEERING: R3_PRIMARY_DEVELOPER
  L4_SCIENTIFIC_REASONING: R7_SCIENTIFIC_ANALYST
  L5_ARCHITECTURAL_ARBITRATION: R2_ARCHITECT
"#;

const PROFILE: &str = r#"
schema = "agyflow.profile"
version = 1
name = "standard"
description = "fixture profile"

[roles.R0_CONTROLLER]
agent = "agy"
provider = "fixture"
model = "fixture_controller"
effort = "medium"
required_capabilities = ["model_call", "read_only"]

[roles.R2_ARCHITECT]
agent = "codex"
provider = "fixture"
model = "fixture_architect"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[roles.R3_PRIMARY_DEVELOPER]
agent = "opencode"
provider = "fixture"
model = "fixture_primary"
required_capabilities = ["model_call", "worktree_write"]

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "fixture"
model = "fixture_quota"

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "fixture"
model = "fixture_secondary_quota"

[roles.R4_SECONDARY_DEVELOPER]
agent = "opencode"
provider = "fixture"
model = "fixture_secondary"
required_capabilities = ["model_call", "worktree_write"]

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "fixture"
model = "fixture_quota"

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "fixture"
model = "fixture_secondary_quota"

[roles.R7_SCIENTIFIC_ANALYST]
agent = "agy"
provider = "fixture"
model = "fixture_scientist"
effort = "high"
required_capabilities = ["model_call", "read_only"]

[roles.R8_INDEPENDENT_REVIEWER]
agent = "codex"
provider = "fixture"
model = "fixture_reviewer"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]
agent = "agy"
provider = "fixture"
model = "fixture_reviewer_fallback"
effort = "high"
"#;

/// A Profile whose bindings equal `ROUTING.yaml` for the fixture Registry, so
/// the resolver reaches `AUTHORIZED`. `PROFILE` above deliberately keeps model
/// keys the fixture Registry does not contain, for the fail-closed tests.
const VALID_PROFILE: &str = r#"
schema = "agyflow.profile"
version = 1
name = "standard"
description = "authorized fixture profile"

[roles.R0_CONTROLLER]
agent = "agy"
provider = "fixture"
model = "agy_gemini_hydrogen_medium"
effort = "medium"

[roles.R2_ARCHITECT]
agent = "codex"
provider = "fixture"
model = "codex_gpt_6_2_astra"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[roles.R3_PRIMARY_DEVELOPER]
agent = "opencode"
provider = "fixture"
model = "opencode_glm_5_4"

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "fixture"
model = "opencode_gemini_4_hydrogen"

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "fixture"
model = "opencode_deepseek_flash"

[roles.R4_SECONDARY_DEVELOPER]
agent = "opencode"
provider = "fixture"
model = "opencode_glm_5_3_flash"

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "fixture"
model = "opencode_gemini_4_hydrogen"

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "fixture"
model = "opencode_deepseek_flash"

[roles.R7_SCIENTIFIC_ANALYST]
agent = "agy"
provider = "fixture"
model = "agy_gemini_neon_high"
effort = "high"

[roles.R8_INDEPENDENT_REVIEWER]
agent = "codex"
provider = "fixture"
model = "codex_gpt_6_2_sol"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]
agent = "agy"
provider = "fixture"
model = "agy_gemini_neon_high"
effort = "high"
"#;

struct Fixture {
    temp: TempDir,
    project: PathBuf,
    xdg: PathBuf,
    policies: PathBuf,
    runtime: PathBuf,
}

impl Fixture {
    fn new() -> io::Result<Self> {
        let temp = isolated_tempdir()?;
        let project = temp.path().join("project");
        let xdg = temp.path().join("xdg");
        let home = temp.path().join("home");
        let policies = home.join(".config/ai-collaboration-v4");
        let runtime = temp.path().join("runtime");
        for dir in [
            &project,
            &policies,
            &runtime.join("scripts"),
            &runtime.join("src/oma"),
            &xdg.join("agyflow"),
            &temp.path().join("tmp"),
        ] {
            fs::create_dir_all(dir)?;
        }
        for file in [
            "scripts/oma_cli.py",
            "scripts/oma_runtime.py",
            "src/oma/lease.py",
        ] {
            fs::write(runtime.join(file), "this fixture must never be executed")?;
        }
        fs::write(
            policies.join("RUNTIME_BINDING.yaml"),
            format!(
                "schema: v4.runtime-binding\nversion: 1\nframework_id: ANTIGRAVITY_MULTI_AGENT_V4\ncontroller_policy: STRICT_ANTIGRAVITY_CONTROLLER\nrelease_revision: {}\naudited_code_revision: {}\ndeployed_runtime_path: {}\n",
                quoted_path(Path::new("b".repeat(40).as_str()))?,
                quoted_path(Path::new("c".repeat(40).as_str()))?,
                quoted_path(&runtime)?
            ),
        )?;
        fs::write(policies.join("POLICY_V4.md"), POLICY)?;
        fs::write(policies.join("ROUTING.yaml"), ROUTES)?;
        let mut registry = "schema: v4.model-registry\nversion: 2\nmodels:\n".to_owned();
        for (key, cli, model, effort, scope, fallback) in [
            (
                "agy_gemini_hydrogen_medium",
                "agy",
                "fixture-hydrogen",
                "medium",
                "R0_CONTROLLER",
                false,
            ),
            (
                "agy_gemini_neon_high",
                "agy",
                "fixture-neon",
                "high",
                "R7_SCIENTIFIC_ANALYST, R8_INDEPENDENT_REVIEWER_FALLBACK",
                true,
            ),
            (
                "opencode_glm_5_4",
                "opencode",
                "fixture/glm",
                "none",
                "R3_PRIMARY_DEVELOPER",
                false,
            ),
            (
                "opencode_glm_5_3_flash",
                "opencode",
                "fixture/flash",
                "none",
                "R4_SECONDARY_DEVELOPER",
                false,
            ),
            (
                "opencode_gemini_4_hydrogen",
                "opencode",
                "fixture/hydrogen",
                "none",
                "R3_QUOTA_FALLBACK, R4_QUOTA_FALLBACK",
                true,
            ),
            (
                "opencode_deepseek_flash",
                "opencode",
                "fixture/deepseek",
                "none",
                "R3_SECONDARY_QUOTA_FALLBACK, R4_SECONDARY_QUOTA_FALLBACK",
                true,
            ),
            (
                "codex_gpt_6_2_astra",
                "codex",
                "fixture-astra",
                "high",
                "R2_ARCHITECT",
                false,
            ),
            (
                "codex_gpt_6_2_sol",
                "codex",
                "fixture-sol",
                "high",
                "R8_INDEPENDENT_REVIEWER",
                false,
            ),
        ] {
            registry.push_str(&format!(
                "  {key}:\n    cli: {cli}\n    provider: fixture\n    model_id: {model}\n    default_effort: {effort}\n    supported_efforts: [{effort}]\n    enabled: true\n    fallback_eligible: {fallback}\n    authorization_scope: [{scope}]\n"
            ));
        }
        registry.push_str("excluded_providers:\n  - provider: 'fixture-excluded/*'\n");
        fs::write(policies.join("MODEL_REGISTRY.yaml"), registry)?;
        Ok(Self {
            temp,
            project,
            xdg,
            policies,
            runtime,
        })
    }

    fn global(&self, text: &str) -> io::Result<()> {
        fs::write(self.xdg.join("agyflow/config.toml"), text)
    }

    fn profile(&self, name: &str, text: &str) -> io::Result<()> {
        let dir = self.xdg.join("agyflow/profiles");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(format!("{name}.toml")), text)
    }

    fn init_git(&self) -> io::Result<()> {
        let output = self.git(&self.project, &["init", "--quiet"])?;
        if output.status.success() {
            let worktree = fs::canonicalize(&self.project)?;
            let output = self.git(
                &self.project,
                &[
                    "config",
                    "--local",
                    "core.worktree",
                    worktree.to_str().ok_or_else(|| {
                        io::Error::new(io::ErrorKind::InvalidData, "fixture path is not UTF-8")
                    })?,
                ],
            )?;
            if output.status.success() {
                Ok(())
            } else {
                Err(io::Error::other(
                    "unable to pin isolated Git fixture worktree",
                ))
            }
        } else {
            Err(io::Error::other(
                "unable to initialize isolated Git fixture",
            ))
        }
    }

    fn git(&self, cwd: &Path, args: &[&str]) -> io::Result<Output> {
        let template = self.temp.path().join("git-template");
        let hooks = self.temp.path().join("git-hooks");
        fs::create_dir_all(&template)?;
        fs::create_dir_all(&hooks)?;
        Command::new("git")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "C")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "core.hooksPath")
            .env("GIT_CONFIG_VALUE_0", &hooks)
            .env("GIT_TEMPLATE_DIR", template)
            .current_dir(cwd)
            .args(args)
            .output()
    }

    fn cli(&self, cwd: &Path, args: &[&str]) -> io::Result<Output> {
        Command::new(env!("CARGO_BIN_EXE_agyflow"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.temp.path().join("home"))
            .env("XDG_CONFIG_HOME", &self.xdg)
            // A fixture-owned scratch directory keeps probe writes inside the
            // fixture regardless of the caller's TMPDIR.
            .env("TMPDIR", self.temp.path().join("tmp"))
            .env("AGYFLOW_TEST_ISOLATE_GIT_CONFIG", "1")
            .current_dir(cwd)
            .args(args)
            .output()
    }

    fn run(&self, args: &[&str]) -> io::Result<Output> {
        self.cli(&self.project, args)
    }

    fn policy(&self) -> Result<(Output, Value), Box<dyn std::error::Error>> {
        let output = self.run(&["policy", "--json"])?;
        let value = serde_json::from_slice(&output.stdout)?;
        Ok((output, value))
    }
}

fn isolated_tempdir() -> io::Result<TempDir> {
    let current_uid = geteuid().as_raw();
    // Fixed scratch roots only: inherited TMPDIR may point into production
    // directories that ownership alone does not authorize for testing.
    let candidates = [
        PathBuf::from("/tmp/opencode"),
        PathBuf::from("/tmp"),
        PathBuf::from("/var/tmp"),
    ];
    for candidate in &candidates {
        let Ok(parent) = fs::canonicalize(candidate) else {
            continue;
        };
        // Reject candidates that redirect outside the approved scratch root.
        if parent != candidate.as_path() {
            continue;
        }
        if !parent.is_dir() || !trusted_temp_parent(&parent, current_uid) || has_git_marker(&parent)
        {
            continue;
        }
        // Reject enclosing (including bare) repositories before writing anything.
        let discovery = Command::new("git")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "C")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_DISCOVERY_ACROSS_FILESYSTEM", "1")
            .current_dir(&parent)
            .args(["rev-parse", "--is-inside-work-tree"])
            .output()?;
        let no_repository = !discovery.status.success()
            && discovery.stderr.starts_with(b"fatal: not a git repository");
        if !no_repository {
            continue;
        }
        let Ok(temp) = tempfile::Builder::new()
            .prefix("agyflow-fixture-'")
            .tempdir_in(&parent)
        else {
            continue;
        };
        let Ok(root) = fs::canonicalize(temp.path()) else {
            continue;
        };
        if has_git_marker(&root) {
            continue;
        }
        let probe = root.join(".agyflow-exec-probe");
        if fs::write(&probe, "#!/bin/sh\nexit 0\n").is_err()
            || fs::set_permissions(&probe, fs::Permissions::from_mode(0o700)).is_err()
        {
            continue;
        }
        let executable = Command::new(&probe)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .current_dir(&root)
            .output()
            .is_ok_and(|output| output.status.success());
        let removed_probe = fs::remove_file(&probe).is_ok();
        if !executable || !removed_probe {
            continue;
        }
        return Ok(temp);
    }
    Err(io::Error::other(
        "unable to create an executable fixture in a trusted temporary directory",
    ))
}

fn trusted_temp_parent(parent: &Path, current_uid: u32) -> bool {
    parent.ancestors().all(|directory| {
        let Ok(metadata) = fs::symlink_metadata(directory) else {
            return false;
        };
        let mode = metadata.mode();
        let owned_private = metadata.uid() == 0 || metadata.uid() == current_uid;
        let owned_private = owned_private && mode & 0o022 == 0;
        let root_sticky = metadata.uid() == 0 && mode & 0o1002 == 0o1002;
        metadata.is_dir() && (owned_private || root_sticky)
    })
}

fn has_git_marker(path: &Path) -> bool {
    path.ancestors().any(
        |directory| match fs::symlink_metadata(directory.join(".git")) {
            Ok(_) => true,
            Err(error) => error.kind() != io::ErrorKind::NotFound,
        },
    )
}

#[test]
fn policy_accepts_structure_and_fingerprints_inputs() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let (output, before) = f.policy()?;
    assert!(output.status.success());
    assert_eq!(before["validation"], "PASS");
    assert_eq!(before["controller_model"], "fixture-hydrogen");
    assert_eq!(before["runtime"]["binding"], "PASS");
    let doc = f.policies.join("POLICY_V4.md");
    fs::write(&doc, format!("{POLICY}\n# Additional notes\n"))?;
    let (_, after) = f.policy()?;
    assert_ne!(before["fingerprint"], after["fingerprint"]);
    f.global(&format!(
        "schema = 1\nexpected_policy_fingerprint = {}\n",
        before["fingerprint"]
    ))?;
    assert_eq!(f.policy()?.0.status.code(), Some(2));
    Ok(())
}

#[test]
fn rejects_unauthorized_route_shapes() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    for invalid in [
        ROUTES.replace("primary: agy_gemini_hydrogen_medium", "primary: agy_gemini_neon_high"),
        ROUTES.replace("primary: opencode_glm_5_4", "primary: codex_gpt_6_2_sol"),
        ROUTES.replace("primary: opencode_glm_5_3_flash", "primary: opencode_glm_5_4"),
        ROUTES.replace("version: 2", "version: 2\nversion: 2"),
        ROUTES.replace("quota_fallback: opencode_gemini_4_hydrogen", "quota_fallback: opencode_deepseek_flash"),
        ROUTES.replace("secondary_quota_fallback: opencode_deepseek_flash", "secondary_quota_fallback: opencode_gemini_4_hydrogen"),
        ROUTES.replace("secondary_quota_fallback: opencode_deepseek_flash", "secondary_quota_fallback: opencode_deepseek_flash\n    tertiary_fallback: codex_gpt_6_2_sol"),
        ROUTES.replace("routine_effort: high", "routine_effort: medium"),
        ROUTES.replace("independent_non_gpt_fallback: agy_gemini_neon_high", "independent_non_gpt_fallback: agy_gemini_hydrogen_medium"),
        ROUTES.replace("    primary: codex_gpt_6_2_astra\n    effort: high", "    primary: codex_gpt_6_2_astra\n    effort: xhigh"),
        ROUTES.replace("  L4_SCIENTIFIC_REASONING: R7_SCIENTIFIC_ANALYST\n", ""),
        ROUTES.replace(
            "  L5_ARCHITECTURAL_ARBITRATION: R2_ARCHITECT\n",
            "  L5_ARCHITECTURAL_ARBITRATION: R2_ARCHITECT\n  L6_UNAUTHORIZED: R2_ARCHITECT\n",
        ),
    ] {
        fs::write(f.policies.join("ROUTING.yaml"), invalid)?;
        let (output, value) = f.policy()?;
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(value["validation"], "FAIL");
    }

    fs::write(
        f.policies.join("ROUTING.yaml"),
        format!("{ROUTES}  DO_NOT_PRINT:\n    primary: codex_gpt_6_2_astra\n    effort: high\n"),
    )?;
    let (output, value) = f.policy()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["roles"], serde_json::Value::Array(Vec::new()));
    assert!(!String::from_utf8(output.stdout)?.contains("DO_NOT_PRINT"));
    assert!(!String::from_utf8(output.stderr)?.contains("DO_NOT_PRINT"));
    Ok(())
}

#[test]
fn registry_effort_policy_version_and_independence_are_required()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let registry = f.policies.join("MODEL_REGISTRY.yaml");
    let source = fs::read_to_string(&registry)?;
    fs::write(
        &registry,
        source.replace("default_effort: medium", "default_effort: high"),
    )?;
    assert_eq!(f.policy()?.0.status.code(), Some(2));
    fs::write(
        &registry,
        source.replace("fixture/deepseek", "fixture/hydrogen"),
    )?;
    assert_eq!(f.policy()?.0.status.code(), Some(2));
    // A replacement entry must parse; only the exclusion semantics may reject.
    fs::write(
        &registry,
        source.replace("'fixture-excluded/*'", "'fixture/*'"),
    )?;
    let (output, value) = f.policy()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["registry"], "PASS");
    assert_eq!(value["validation"], "FAIL");
    // A missing exclusion list is a policy failure, not a registry parse failure.
    fs::write(
        &registry,
        source.replace(
            "excluded_providers:\n  - provider: 'fixture-excluded/*'\n",
            "",
        ),
    )?;
    let (output, value) = f.policy()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["registry"], "PASS");
    assert_eq!(value["validation"], "FAIL");
    // A list that survives parsing but names nothing must not be accepted either.
    fs::write(
        &registry,
        source.replace("provider: 'fixture-excluded/*'", "provider: '   '"),
    )?;
    let (output, value) = f.policy()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["registry"], "FAIL");
    assert_eq!(value["validation"], "FAIL");
    fs::write(&registry, &source)?;
    let policy = f.policies.join("POLICY_V4.md");
    for wrong in [
        POLICY.replace("V4.2", "V4.1"),
        POLICY.replace("independent session", "shared session"),
        POLICY.replace("- Reviewers must use", "```text\n- Reviewers must use") + "```\n",
    ] {
        fs::write(&policy, wrong)?;
        assert_eq!(f.policy()?.0.status.code(), Some(2));
    }
    fs::write(&policy, POLICY)?;

    // Suffix provider rules and registry-wide enablement are policy invariants,
    // not merely compatibility checks for models named by the routing contract.
    // The pattern alone matches nothing, so the unmodified registry stays valid.
    let suffix = source.replace("'fixture-excluded/*'", "'fixture/*-free'");
    fs::write(&registry, &suffix)?;
    assert!(f.policy()?.0.status.success());
    let modified = suffix.replace("fixture/deepseek", "fixture/deepseek-free");
    assert_ne!(modified, suffix, "fixture must rename the fallback model");
    fs::write(&registry, &modified)?;
    let (output, value) = f.policy()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["registry"], "PASS");
    assert_eq!(value["validation"], "FAIL");

    fs::write(&registry, &source)?;
    let unscoped_extra = source.replace(
        "excluded_providers:",
        "  unauthorized_extra:\n    cli: agy\n    model_id: fixture/extra\n    default_effort: high\n    supported_efforts: [high]\n    enabled: true\n    fallback_eligible: false\nexcluded_providers:",
    );
    assert_ne!(unscoped_extra, source);
    fs::write(&registry, &unscoped_extra)?;
    let (output, value) = f.policy()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["registry"], "PASS");
    assert_eq!(value["validation"], "FAIL");

    fs::write(&registry, &source)?;
    let unauthorized_deepseek = source.replace(
        "excluded_providers:",
        "  unauthorized_deepseek:\n    cli: opencode\n    provider: deepseek\n    model_id: deepseek-v4-pro\n    default_effort: none\n    supported_efforts: [none]\n    enabled: true\n    fallback_eligible: false\n    authorization_scope: [R3_PRIMARY_DEVELOPER]\nexcluded_providers:",
    );
    assert_ne!(unauthorized_deepseek, source);
    fs::write(&registry, &unauthorized_deepseek)?;
    let (output, value) = f.policy()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["registry"], "PASS");
    assert_eq!(value["validation"], "FAIL");

    // DeepSeek Flash may carry only the two developer secondary fallback
    // scopes; adding a primary scope must fail policy validation while the
    // Registry itself still parses.
    let flash_extra_scope = source
        .replace(
            "  opencode_deepseek_flash:\n    cli: opencode\n    provider: fixture\n    model_id: fixture/deepseek\n    default_effort: none\n    supported_efforts: [none]\n    enabled: true\n    fallback_eligible: true\n    authorization_scope: [R3_SECONDARY_QUOTA_FALLBACK, R4_SECONDARY_QUOTA_FALLBACK]",
            "  opencode_deepseek_flash:\n    cli: opencode\n    provider: fixture\n    model_id: fixture/deepseek\n    default_effort: high\n    supported_efforts: [high]\n    enabled: true\n    fallback_eligible: true\n    authorization_scope: [R2_ARCHITECT, R3_SECONDARY_QUOTA_FALLBACK, R4_SECONDARY_QUOTA_FALLBACK]",
        );
    assert_ne!(flash_extra_scope, source);
    fs::write(&registry, &flash_extra_scope)?;
    let (output, value) = f.policy()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["registry"], "PASS");
    assert_eq!(value["validation"], "FAIL");

    fs::write(&registry, &source)?;
    fs::remove_file(registry)?;
    assert_eq!(f.policy()?.1["registry"], "FAIL");
    Ok(())
}

#[test]
fn global_xdg_config_wins_and_unknown_values_are_not_echoed()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let home_config = f.temp.path().join("home/.config/agyflow");
    fs::create_dir_all(&home_config)?;
    fs::write(home_config.join("config.toml"), "schema = 999")?;
    f.global("schema = 1")?;
    assert!(f.policy()?.0.status.success());
    for invalid in [
        "schema = 999",
        "schema = 1\npolicy_dir = 'relative'",
        "schema = 1\nsecret = 'DO_NOT_PRINT'",
    ] {
        f.global(invalid)?;
        let output = f.run(&["status", "--json"])?;
        assert_eq!(output.status.code(), Some(2));
        assert!(!String::from_utf8(output.stderr)?.contains("DO_NOT_PRINT"));
        let body: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(body["state"], "FAIL");
        assert!(!String::from_utf8(output.stdout)?.contains("DO_NOT_PRINT"));
    }
    Ok(())
}

#[test]
fn legacy_xdg_config_is_read_only_fallback() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.init_git()?;
    let legacy = f.xdg.join("agy-collab");
    fs::create_dir_all(&legacy)?;
    let legacy_config = legacy.join("config.toml");
    fs::write(&legacy_config, "schema = 999")?;
    let original = fs::read(&legacy_config)?;
    let (legacy_output, legacy_status) = f.policy()?;
    assert_eq!(legacy_output.status.code(), Some(2));
    assert_eq!(legacy_status["state"], "FAIL");
    assert!(!f.xdg.join("agyflow/config.toml").exists());
    assert_eq!(original, fs::read(&legacy_config)?);

    fs::write(&legacy_config, "schema = 1")?;
    f.global("schema = 999")?;
    assert_eq!(f.policy()?.0.status.code(), Some(2));

    fs::write(&legacy_config, "schema = 999")?;
    f.global("schema = 1")?;
    assert!(f.policy()?.0.status.success());
    Ok(())
}

#[test]
fn status_keeps_missing_or_unqueryable_runtime_unknown() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    fs::create_dir(f.runtime.join("state"))?;
    let state = f.runtime.join("state/controller.lockfile");
    fs::write(&state, b"active holder marker")?;
    let valid = f.run(&["status", "--json"])?;
    let status: Value = serde_json::from_slice(&valid.stdout)?;
    assert_eq!(status["policy"]["runtime"]["ownership"], "UNVERIFIED");
    for args in [
        vec![],
        vec!["start"],
        vec!["resume"],
        vec!["resume", "--dry-run"],
    ] {
        assert_eq!(
            f.run(&args)?.status.code(),
            Some(if args.is_empty() { 0 } else { 2 })
        );
    }
    assert_eq!(fs::read(&state)?, b"active holder marker");
    fs::remove_file(f.runtime.join("scripts/oma_cli.py"))?;
    let status: Value = serde_json::from_slice(&f.run(&["status", "--json"])?.stdout)?;
    assert_eq!(status["policy"]["runtime"]["binding"], "FAIL");
    assert_eq!(status["policy"]["runtime"]["active_task"], "UNVERIFIED");
    fs::write(f.policies.join("RUNTIME_BINDING.yaml"), "version: [broken")?;
    let (policy_output, policy) = f.policy()?;
    assert_eq!(policy_output.status.code(), Some(2));
    assert_eq!(policy["runtime"]["binding"], "FAIL");
    assert_eq!(policy["validation"], "PASS");
    Ok(())
}

#[test]
fn blocked_launch_does_not_execute_configured_path_or_touch_state()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let marker = f.temp.path().join("started");
    let exe = f.temp.path().join("agy; unexpected argument");
    fs::write(&exe, "#!/bin/sh\ntouch \"${0%/*}/started\"\n")?;
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700))?;
    f.global(&format!(
        "schema = 1\n[cli]\nagy = {}\n",
        quoted_path(&exe)?
    ))?;
    let before = fs::read(f.xdg.join("agyflow/config.toml"))?;
    let output = f.run(&["start", "--dry-run"])?;
    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8(output.stdout)?;
    assert!(text.contains("verified_launch_arguments = []"));
    assert!(text.contains("fixture-hydrogen"));
    assert!(!marker.exists());
    assert!(!f.project.join(".agyflow").exists());
    assert_eq!(before, fs::read(f.xdg.join("agyflow/config.toml"))?);
    Ok(())
}

#[test]
fn doctor_uses_literal_probe_arguments_and_sanitizes_failed_output()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let exe = f.temp.path().join("opencode; echo unexpected");
    f.global(&format!(
        "schema = 1\n[cli]\nopencode = {}\n",
        quoted_path(&exe)?
    ))?;
    for (response, expected) in [
        ("printf 'opencode v2.4.4\\n'", "PASS"),
        ("printf 'opencode v999.1.2\\n'", "UNVERIFIED"),
        ("printf 'DO_NOT_PRINT\\n'", "FAIL"),
        ("printf 'DO_NOT_PRINT\\n' >&2; exit 5", "FAIL"),
    ] {
        let script = format!(
            "#!/bin/sh\n[ $# = 1 ] || exit 10\ncase \"$1\" in\n --help) echo '--version models session run';;\n --version) {response};;\n *) exit 11;;\nesac\n"
        );
        fs::write(&exe, script)?;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o700))?;
        let output = f.run(&["doctor", "--json"])?;
        let data: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(data["cli"][0]["state"], "FAIL");
        assert_eq!(data["cli"][1]["state"], expected);
        assert!(!String::from_utf8(output.stdout)?.contains("DO_NOT_PRINT"));
        assert!(!String::from_utf8(output.stderr)?.contains("DO_NOT_PRINT"));
    }
    Ok(())
}

#[test]
fn init_is_idempotent_and_project_configuration_cannot_override_policy()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.init_git()?;
    assert!(f.run(&["init"])?.status.success());
    let config = f.project.join(".agyflow/project.toml");
    let before = fs::read_to_string(&config)?;
    assert!(f.run(&["init"])?.status.success());
    assert_eq!(fs::read_to_string(&config)?, before);
    let unauthorized = format!("{before}\n[cli]\nagy = '/bin/false'\n");
    fs::write(&config, &unauthorized)?;
    for args in [
        &["init"][..],
        &["status", "--json"],
        &["start", "--dry-run"],
    ] {
        assert_eq!(f.run(args)?.status.code(), Some(2));
    }
    assert_eq!(fs::read_to_string(config)?, unauthorized);
    Ok(())
}

#[test]
fn legacy_project_metadata_is_read_and_migrated_with_validation()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.init_git()?;
    assert!(f.run(&["init"])?.status.success());
    let current = f.project.join(".agyflow");
    let legacy = f.project.join(".agycollab");
    fs::rename(&current, &legacy)?;
    let config = legacy.join("project.toml");
    let original = fs::read_to_string(&config)?;
    let original = format!(
        "{original}\n[validation]\ntest_commands = [[\"cargo\", \"test\"]]\nrequires_hpc = true\n"
    );
    fs::write(&config, &original)?;

    let status = f.run(&["status", "--json"])?;
    assert!(status.status.success());
    let status: Value = serde_json::from_slice(&status.stdout)?;
    assert_eq!(status["initialized"], true);
    assert!(!current.exists());

    let gate = f.run(&["gate", "--json"])?;
    assert_eq!(gate.status.code(), Some(2));
    let gate: Value = serde_json::from_slice(&gate.stdout)?;
    assert_eq!(gate["project"]["initialized"], true);
    assert!(
        !gate["blockers"]
            .as_array()
            .expect("blockers are an array")
            .iter()
            .any(|blocker| blocker == "PROJECT_NOT_INITIALIZED")
    );

    assert!(f.run(&["init"])?.status.success());
    assert_eq!(fs::read_to_string(current.join("project.toml"))?, original);
    let migrated: toml::Value = toml::from_str(&fs::read_to_string(current.join("project.toml"))?)?;
    assert_eq!(
        migrated["validation"]["test_commands"][0][0].as_str(),
        Some("cargo")
    );
    assert_eq!(migrated["validation"]["requires_hpc"].as_bool(), Some(true));
    assert!(legacy.join("project.toml").exists());
    Ok(())
}

#[test]
fn non_git_identity_uses_canonical_path_and_rejects_symlink_metadata()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let alias = f.temp.path().join("alias");
    symlink(&f.project, &alias)?;
    let other = f.temp.path().join("another/project");
    fs::create_dir_all(&other)?;
    let identity = |cwd: &Path| -> Result<Value, Box<dyn std::error::Error>> {
        let value: Value = serde_json::from_slice(&f.cli(cwd, &["status", "--json"])?.stdout)?;
        Ok(value["project"]["id"].clone())
    };
    assert_eq!(identity(&f.project)?, identity(&alias)?);
    assert_ne!(identity(&f.project)?, identity(&other)?);
    symlink(&other, f.project.join(".agyflow"))?;
    assert_eq!(f.run(&["init"])?.status.code(), Some(2));
    assert!(!other.join("project.toml").exists());
    Ok(())
}

#[test]
fn linked_worktrees_share_project_id_but_metadata_stays_local()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let worktree = f.temp.path().join("worktree");
    assert!(f.git(&f.project, &["init", "-b", "main"])?.status.success());
    assert!(
        f.git(
            &f.project,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@localhost",
                "commit",
                "--allow-empty",
                "-m",
                "fixture"
            ],
        )?
        .status
        .success()
    );
    assert!(
        f.git(
            &f.project,
            &[
                "worktree",
                "add",
                "--detach",
                worktree.to_str().ok_or("fixture path")?,
            ],
        )?
        .status
        .success()
    );
    assert!(f.run(&["init"])?.status.success());
    assert!(f.cli(&worktree, &["init"])?.status.success());
    let primary: Value = serde_json::from_slice(&f.run(&["status", "--json"])?.stdout)?;
    let linked: Value = serde_json::from_slice(&f.cli(&worktree, &["status", "--json"])?.stdout)?;
    assert_eq!(primary["project"]["id"], linked["project"]["id"]);
    assert_eq!(
        primary["project"]["revision"],
        linked["project"]["revision"]
    );
    assert_ne!(primary["project"]["root"], linked["project"]["root"]);
    fs::copy(
        f.project.join(".agyflow/project.toml"),
        worktree.join(".agyflow/project.toml"),
    )?;
    assert_eq!(
        f.cli(&worktree, &["status", "--json"])?.status.code(),
        Some(2)
    );
    Ok(())
}

#[test]
fn antigravity_help_on_stderr_and_changelog_on_stdout() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let exe = f.temp.path().join("agy");
    fs::write(
        &exe,
        "#!/bin/sh\ncase \"$1\" in\n --help) echo '--model --effort --agent --conversation --sandbox models plugin changelog' >&2;;\n changelog) printf '1.5.25:\\nRelease notes\\n';;\n *) exit 11;;\nesac\n",
    )?;
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700))?;
    f.global(&format!(
        "schema = 1\n[cli]\nagy = {}\n",
        quoted_path(&exe)?
    ))?;
    let output = f.run(&["doctor", "--json"])?;
    let data: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(data["cli"][0]["state"], "UNVERIFIED");
    assert_eq!(data["cli"][0]["version"], "1.5.25");
    assert_eq!(data["cli"][0]["version_evidence"], "CHANGELOG_FIRST_ENTRY");
    assert_eq!(data["launch"], "BLOCKED");
    Ok(())
}

#[test]
fn status_cannot_execute_git_from_project_path_or_external_symlink()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let inner = f.project.join("src");
    let rogue = f.project.join("git");
    let alias = f.temp.path().join("external-bin");
    let marker = f.project.join("git-was-executed");
    fs::create_dir(&inner)?;
    fs::create_dir(&alias)?;
    fs::write(&rogue, "#!/bin/sh\ntouch ../git-was-executed\nexit 2\n")?;
    fs::set_permissions(&rogue, fs::Permissions::from_mode(0o700))?;
    symlink(&rogue, alias.join("git"))?;
    for path in [&f.project, &alias] {
        let output = Command::new(env!("CARGO_BIN_EXE_agyflow"))
            .env_clear()
            .env("HOME", f.temp.path().join("home"))
            .env("XDG_CONFIG_HOME", &f.xdg)
            .env("AGYFLOW_TEST_ISOLATE_GIT_CONFIG", "1")
            .env(
                "PATH",
                std::env::join_paths([path.as_path(), Path::new("/usr/bin")])?,
            )
            .current_dir(&inner)
            .args(["status", "--json"])
            .output()?;
        assert!(output.status.success());
        assert!(!marker.exists());
    }
    Ok(())
}

#[test]
fn v42_candidate_package_validates_with_explicit_policy_dir()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("policy/v4.2-candidate");
    let candidate = f.temp.path().join("candidate");
    fs::create_dir_all(&candidate)?;
    for name in [
        "POLICY_V4.md",
        "ROUTING.yaml",
        "MODEL_REGISTRY.yaml",
        "RUNTIME_BINDING.yaml",
    ] {
        fs::copy(source.join(name), candidate.join(name))?;
    }
    let binding = fs::read_to_string(candidate.join("RUNTIME_BINDING.yaml"))?;
    let binding = binding
        .lines()
        .map(|line| {
            let line = if line.starts_with("deployed_runtime_path:") {
                format!("deployed_runtime_path: {}", quoted_path(&f.runtime)?)
            } else {
                line.to_owned()
            };
            Ok(line)
        })
        .collect::<Result<Vec<_>, io::Error>>()?
        .join("\n")
        + "\n";
    fs::write(candidate.join("RUNTIME_BINDING.yaml"), binding)?;

    let dir = candidate.to_str().ok_or("candidate path")?;
    let output = f.run(&["--policy-dir", dir, "policy", "--json"])?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["version"], "4.2");
    assert_eq!(value["source"], "OVERRIDE");
    assert_eq!(value["validation"], "PASS");
    assert_eq!(value["controller_model"], "gemini-4-hydrogen-medium");
    assert_eq!(value["controller_reasoning"], "medium");
    assert_eq!(value["runtime"]["binding"], "PASS");

    for args in [
        vec!["--policy-dir", dir, "gate", "--json"],
        vec!["--policy-dir", dir, "start"],
        vec!["--policy-dir", dir, "resume"],
    ] {
        let output = f.run(&args)?;
        assert_eq!(output.status.code(), Some(2));
        let body = String::from_utf8_lossy(&output.stdout);
        assert!(!body.contains("gemini-4-hydrogen-medium"));
        if args.contains(&"--json") {
            let value: Value = serde_json::from_slice(&output.stdout)?;
            assert_eq!(value["state"], "FAIL");
            assert_eq!(
                value["error"],
                "policy directory override is not allowed for authorization commands"
            );
        }
    }

    let output = f.run(&["--policy-dir", "relative", "policy", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    Ok(())
}

#[test]
fn gate_fails_closed_until_runtime_contract_exists() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let output = f.run(&["gate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["schema"], "agy-collab.gate");
    assert_eq!(value["version"], 1);
    assert_eq!(value["decision"], "DENY");
    assert_eq!(value["role"], "R3_PRIMARY_DEVELOPER");
    assert_eq!(value["contract"]["status"], "UNIMPLEMENTED");
    let blockers = value["blockers"].as_array().ok_or("blockers")?;
    for expected in [
        "PROJECT_NOT_INITIALIZED",
        "PROJECT_REVISION_UNAVAILABLE",
        "RUNTIME_PROJECT_UNVERIFIED",
        "RUNTIME_OWNERSHIP_UNVERIFIED",
        "RUNTIME_SESSION_UNVERIFIED",
        "RUNTIME_CONFORMANCE_UNVERIFIED",
        "RUNTIME_COMPATIBILITY_UNVERIFIED",
        "RUNTIME_CONTRACT_UNIMPLEMENTED",
    ] {
        assert!(blockers.iter().any(|blocker| blocker == expected));
    }
    Ok(())
}

#[test]
fn contract_is_deterministic_and_unknown_roles_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let output = f.run(&["contract", "--json"])?;
    assert!(output.status.success());
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["schema"], "agy-collab.runtime-contract");
    assert_eq!(value["version"], 1);
    assert_eq!(value["status"], "UNIMPLEMENTED");
    assert_eq!(value["policy_document_version"], "4.2");
    let guarantees = value["guarantees"].as_array().ok_or("guarantees")?;
    assert!(guarantees.len() >= 5);

    let output = f.run(&["gate", "--role", "R9_FINAL_AUDITOR", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    let blockers = value["blockers"].as_array().ok_or("blockers")?;
    assert!(blockers.iter().any(|blocker| blocker == "ROLE_UNKNOWN"));
    assert!(
        blockers
            .iter()
            .any(|blocker| blocker == "ROLE_NOT_AUTHORIZED")
    );
    Ok(())
}

#[test]
fn doctor_contains_probe_writes_and_reaps_its_process_group()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let exe = f.temp.path().join("opencode");
    let marker = f.temp.path().join("probe-descendant-was-alive");
    fs::write(
        &exe,
        "#!/bin/sh\ncase \"$1\" in\n --help) touch \"$HOME/probe-write\"; (sleep 1; touch \"${0%/*}/probe-descendant-was-alive\") & echo '--version models session run';;\n --version) printf 'opencode v2.4.4\\n';;\n *) exit 11;;\nesac\n",
    )?;
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700))?;
    // Pin the other two CLIs to absent fixture paths so doctor cannot discover
    // host-installed binaries in the fixed search directories.
    let absent_agy = f.temp.path().join("absent-agy");
    let absent_codex = f.temp.path().join("absent-codex");
    f.global(&format!(
        "schema = 1\n[cli]\nagy = {}\nopencode = {}\ncodex = {}\n",
        quoted_path(&absent_agy)?,
        quoted_path(&exe)?,
        quoted_path(&absent_codex)?
    ))?;
    let output = f.run(&["doctor", "--json"])?;
    let body: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(body["cli"][1]["state"], "PASS");
    std::thread::sleep(std::time::Duration::from_millis(1200));
    assert!(!marker.exists());
    assert!(!f.temp.path().join("home/probe-write").exists());
    Ok(())
}

fn profile_fingerprint(doc: &str) -> Result<String, Box<dyn std::error::Error>> {
    let mut root: toml::Table = doc.parse()?;
    root.remove("description");
    let canonical = serde_json::to_string(&root)?;
    let mut digest = Sha256::new();
    digest.update(b"agyflow/profile/v1\0");
    digest.update((canonical.len() as u64).to_be_bytes());
    digest.update(canonical.as_bytes());
    Ok(format!("{:x}", digest.finalize()))
}

fn effective_fingerprint(input: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(b"agyflow/effective-config/v1\0");
    digest.update((input.len() as u64).to_be_bytes());
    digest.update(input.as_bytes());
    format!("{:x}", digest.finalize())
}

#[test]
fn config_validate_runs_the_full_pipeline() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["schema"], "agyflow.config");
    assert_eq!(value["command"], "config.validate");
    assert_eq!(value["state"], "PASS");
    assert_eq!(value["stage"], "AUTHORIZE");
    assert_eq!(value["dry_run"], Value::Bool(true));
    assert_eq!(value["validation"], "PASS");
    assert_eq!(value["authorization"], "AUTHORIZED");
    assert_eq!(value["binding"], "NOT_BOUND");
    assert_eq!(value["pending"], serde_json::json!(["BIND"]));
    assert_eq!(value["violations"].as_array().map(Vec::len), Some(0));

    let fingerprint = value["profile"]["fingerprint"]
        .as_str()
        .ok_or("fingerprint")?;
    assert_eq!(fingerprint.len(), 64);
    assert_eq!(fingerprint, profile_fingerprint(VALID_PROFILE)?);
    assert_eq!(value["profile"]["name"], "standard");
    assert!(
        value["profile"]["path"]
            .as_str()
            .is_some_and(|path| path.ends_with("/agyflow/profiles/standard.toml"))
    );

    let effective = &value["effective"];
    assert_eq!(effective["schema"], "agyflow.effective-config");
    assert_eq!(effective["version"], 1);
    assert_eq!(effective["profile"]["fingerprint"], fingerprint);
    assert_eq!(effective["authorization"], "AUTHORIZED");
    assert_eq!(effective["origin"], "FILE");
    assert_eq!(
        effective["roles"].as_object().map(|roles| roles.len()),
        Some(6)
    );
    assert_eq!(
        effective["roles"]["R3_PRIMARY_DEVELOPER"]["model"],
        "opencode_glm_5_4"
    );
    assert_eq!(
        effective["roles"]["R3_PRIMARY_DEVELOPER"]["fallbacks"][1]["model"],
        "opencode_deepseek_flash"
    );
    assert_eq!(effective["defaults"]["timeout_s"], 1800);
    for nested in ["fingerprint", "fingerprint_input", "provenance"] {
        assert!(
            effective.get(nested).is_none(),
            "{nested} must stay in the envelope"
        );
    }

    let input = value["fingerprint_input"]
        .as_str()
        .ok_or("fingerprint_input")?;
    assert_eq!(value["fingerprint"], effective_fingerprint(input));
    let parsed: Value = serde_json::from_str(input)?;
    assert_eq!(&parsed, effective);

    let source_sha256 = value["sources"][0]["sha256"].as_str().ok_or("sha256")?;
    assert_eq!(
        source_sha256,
        format!("{:x}", Sha256::digest(VALID_PROFILE.as_bytes()))
    );
    assert_eq!(value["sources"][0]["kind"], "PROFILE");
    assert_eq!(value["sources"][0]["id"], "standard");
    assert_eq!(
        value["provenance"]["roles.R3_PRIMARY_DEVELOPER.model"]["winner"],
        "PROFILE"
    );
    assert_eq!(value["policy"]["source"], "AUTHORITATIVE");
    assert_eq!(value["policy"]["validation"], "PASS");
    assert_eq!(
        value["constraints"]["fingerprint"].as_str().map(str::len),
        Some(64)
    );
    Ok(())
}

#[test]
fn config_validate_never_widens_an_unauthorized_profile() -> Result<(), Box<dyn std::error::Error>>
{
    let f = Fixture::new()?;
    f.profile(
        "standard",
        &VALID_PROFILE.replace(
            "model = \"opencode_glm_5_4\"",
            "model = \"fixture_primary\"",
        ),
    )?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    // Binding validation fails on the final effective roles; authorization is withheld.
    assert_eq!(value["state"], "PASS");
    assert_eq!(value["validation"], "FAIL");
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert_eq!(value["stage"], "AUTHORIZE");
    assert!(value["violations"].as_array().is_some_and(|violations| {
        let codes: Vec<&str> = violations
            .iter()
            .filter_map(|item| item["code"].as_str())
            .collect();
        codes.contains(&"MODEL_UNKNOWN") && codes.contains(&"PROFILE_NOT_AUTHORIZED")
    }));
    let role = &value["effective"]["roles"]["R3_PRIMARY_DEVELOPER"];
    assert_eq!(role["model"], "[REDACTED_MODEL]");
    assert_eq!(role["provider"], "[REDACTED_PROVIDER]");
    let body = String::from_utf8_lossy(&output.stdout);
    assert!(!body.contains("fixture_primary"));
    Ok(())
}

#[test]
fn config_show_and_explain_follow_the_same_envelope() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    let validated: Value = serde_json::from_slice(
        &f.run(&["config", "validate", "--profile", "standard", "--json"])?
            .stdout,
    )?;
    let output = f.run(&["config", "show", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let shown: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(shown["command"], "config.show");
    assert_eq!(shown["effective"], validated["effective"]);
    assert_eq!(shown["fingerprint"], validated["fingerprint"]);
    assert_eq!(shown["fingerprint_input"], validated["fingerprint_input"]);
    assert_eq!(shown["provenance"], validated["provenance"]);

    let output = f.run(&["config", "show", "--profile", "standard"])?;
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout)?;
    assert!(text.contains("effective.roles.R3_PRIMARY_DEVELOPER.model = \"opencode_glm_5_4\""));
    assert!(!text.contains("provenance"));

    for (field, winner) in [
        ("roles.R3_PRIMARY_DEVELOPER.model", "PROFILE"),
        ("defaults.timeout_s", "BUILTIN"),
        ("roles.R3_PRIMARY_DEVELOPER.fallbacks.0.effort", "PROFILE"),
        ("roles.R3_PRIMARY_DEVELOPER.binding_source", "BUILTIN"),
        ("authorization", "BUILTIN"),
    ] {
        let output = f.run(&[
            "config",
            "explain",
            "--profile",
            "standard",
            "--field",
            field,
            "--json",
        ])?;
        assert_eq!(output.status.code(), Some(0), "{field}");
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(value["explain"]["field"], field);
        assert_eq!(value["explain"]["winner"], winner, "{field}");
    }

    let output = f.run(&[
        "config",
        "explain",
        "--profile",
        "standard",
        "--field",
        "roles.R3_PRIMARY_DEVELOPER.model",
        "--json",
    ])?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["explain"]["value"], "opencode_glm_5_4");
    assert_eq!(value["explain"]["shadowed"], serde_json::json!(["BUILTIN"]));

    let output = f.run(&[
        "config",
        "explain",
        "--profile",
        "standard",
        "--field",
        "secret_role.model",
        "--json",
    ])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "CONFIG_FIELD_UNKNOWN")
    }));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("secret_role"));

    // Explain answers one scalar field; a subtree is not an answer.
    for field in ["roles", "roles.R3_PRIMARY_DEVELOPER"] {
        let output = f.run(&[
            "config",
            "explain",
            "--profile",
            "standard",
            "--field",
            field,
            "--json",
        ])?;
        assert_eq!(output.status.code(), Some(2), "{field}");
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(value["validation"], "FAIL");
        assert_eq!(value["authorization"], "NOT_AUTHORIZED");
        assert!(value["violations"].as_array().is_some_and(|violations| {
            violations
                .iter()
                .any(|item| item["code"] == "CONFIG_FIELD_UNKNOWN")
        }));
    }

    // Array-valued leaf fields carry provenance and must stay answerable,
    // including the empty fallback arrays of slots that forbid fallbacks.
    for (field, winner) in [
        ("roles.R2_ARCHITECT.required_capabilities", "PROFILE"),
        ("roles.R0_CONTROLLER.fallbacks", "BUILTIN"),
    ] {
        let output = f.run(&[
            "config",
            "explain",
            "--profile",
            "standard",
            "--field",
            field,
            "--json",
        ])?;
        assert_eq!(output.status.code(), Some(0), "{field}");
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(value["explain"]["winner"], winner, "{field}");
        assert!(
            value["explain"]["value"].is_array(),
            "{field} must print its array value"
        );
    }

    // An unauthorized Profile must not exit 0 just because the path resolved.
    f.profile(
        "unauthorized",
        &VALID_PROFILE
            .replace("name = \"standard\"", "name = \"unauthorized\"")
            .replace(
                "model = \"opencode_glm_5_4\"",
                "model = \"fixture_primary\"",
            ),
    )?;
    let output = f.run(&[
        "config",
        "explain",
        "--profile",
        "unauthorized",
        "--field",
        "roles.R3_PRIMARY_DEVELOPER.model",
        "--json",
    ])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert_eq!(value["state"], "PASS");
    assert_eq!(value["explain"]["value"], "[REDACTED_MODEL]");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("fixture_primary"));
    Ok(())
}

#[test]
fn list_commands_report_structure_and_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    // Pin the probes to absent paths so `agents list` never reports a host
    // installation as a fixture fact.
    let absent = f.temp.path().join("absent");
    f.global(&format!(
        "schema = 1\n[cli]\nagy = {}\nopencode = {}\ncodex = {}\n",
        quoted_path(&absent)?,
        quoted_path(&absent)?,
        quoted_path(&absent)?
    ))?;

    let output = f.run(&["profiles", "list", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let empty: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(empty["profiles"].as_array().map(Vec::len), Some(0));

    f.profile("standard", VALID_PROFILE)?;
    f.profile("broken", "schema = 1\n")?;
    fs::write(f.xdg.join("agyflow/profiles/Bad Name.toml"), VALID_PROFILE)?;
    fs::write(f.xdg.join("agyflow/profiles/notes.txt"), "ignored")?;
    let output = f.run(&["profiles", "list", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let listed: Value = serde_json::from_slice(&output.stdout)?;
    let entries = listed["profiles"].as_array().ok_or("profiles")?;
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["name"], "broken");
    assert_eq!(entries[0]["validation"], "FAIL");
    assert_eq!(entries[0]["authorization"], "NOT_AUTHORIZED");
    assert!(entries[0]["violations"].as_array().is_some_and(|items| {
        items
            .iter()
            .any(|item| item["code"] == "PROFILE_SCHEMA_INVALID")
    }));
    assert_eq!(entries[1]["name"], "standard");
    assert_eq!(entries[1]["validation"], "PASS");
    assert_eq!(entries[1]["authorization"], "AUTHORIZED");
    assert_eq!(entries[1]["violations"].as_array().map(Vec::len), Some(0));
    assert_eq!(entries[1]["selected"], false);
    assert_eq!(entries[1]["allowed_for_project"], false);
    assert_eq!(
        entries[1]["fingerprint"],
        profile_fingerprint(VALID_PROFILE)?
    );
    assert_eq!(listed["sources"].as_array().map(Vec::len), Some(1));
    assert_eq!(listed["sources"][0]["kind"], "GLOBAL");
    assert_eq!(listed["policy"]["validation"], "PASS");
    assert_eq!(
        listed["constraints"]["fingerprint"].as_str().map(str::len),
        Some(64)
    );
    // A list selects nothing, so the command itself is not authorized.
    assert_eq!(listed["authorization"], "NOT_AUTHORIZED");
    let body = String::from_utf8_lossy(&output.stdout);
    assert!(!body.contains("Bad Name"));
    assert!(!body.contains("notes.txt"));

    let output = f.run(&["roles", "list", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let roles: Value = serde_json::from_slice(&output.stdout)?;
    let roles = roles["roles"].as_array().ok_or("roles")?;
    assert_eq!(roles.len(), 11);
    assert_eq!(roles[0]["slot"], "R0_CONTROLLER");
    assert_eq!(roles[0]["authorization"], "AUTHORIZED");
    assert_eq!(roles[0]["required_effort"], "medium");
    assert_eq!(roles[1]["slot"], "R1_SENIOR_PLANNER");
    assert_eq!(roles[1]["authorization"], "KNOWN_NOT_AUTHORIZED");
    assert_eq!(roles[1]["max_fallbacks"], 0);
    assert_eq!(roles[1]["required_effort"], Value::Null);
    assert_eq!(roles[2]["slot"], "R2_ARCHITECT");
    assert_eq!(roles[2]["required_effort"], "high");
    assert_eq!(roles[3]["max_fallbacks"], 2);
    assert_eq!(roles[8]["slot"], "R8_INDEPENDENT_REVIEWER");
    assert_eq!(roles[8]["max_fallbacks"], 1);

    let output = f.run(&["agents", "list", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let agents: Value = serde_json::from_slice(&output.stdout)?;
    let agents = agents["agents"].as_array().ok_or("agents")?;
    assert_eq!(agents.len(), 3);
    for (index, cli) in ["agy", "opencode", "codex"].into_iter().enumerate() {
        assert_eq!(agents[index]["id"], cli);
        assert_eq!(agents[index]["cli"], cli);
        assert_eq!(
            agents[index]["capabilities"]
                .as_object()
                .map(|items| items.len()),
            Some(6)
        );
        assert_eq!(agents[index]["capabilities"]["session_ref"], "UNVERIFIED");
        assert_eq!(
            agents[index]["capabilities"]["tool_permissions"],
            "UNVERIFIED"
        );
        assert!(agents[index].get("executable").is_none());
    }
    assert_eq!(agents[0]["capabilities"]["effort_control"], "DECLARED");
    assert_eq!(agents[1]["capabilities"]["effort_control"], "UNVERIFIED");
    assert_eq!(agents[2]["capabilities"]["effort_control"], "VERIFIED");

    let output = f.run(&["models", "list", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let models: Value = serde_json::from_slice(&output.stdout)?;
    let models = models["models"].as_array().ok_or("models")?;
    assert_eq!(models.len(), 8);
    assert!(models.iter().all(|model| model["provider"] == "fixture"));
    assert_eq!(models[0]["key"], "agy_gemini_hydrogen_medium");
    assert_eq!(models[0]["model_id"], "fixture-hydrogen");

    let output = f.run(&["models", "list", "--role", "R3_PRIMARY_DEVELOPER", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let filtered: Value = serde_json::from_slice(&output.stdout)?;
    let filtered = filtered["models"].as_array().ok_or("models")?;
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0]["key"], "opencode_glm_5_4");

    let output = f.run(&["models", "list", "--role", "R1_SENIOR_PLANNER", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let filtered: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(
        filtered["models"].as_array().map(Vec::len),
        Some(0),
        "no model is authorized for an unimplemented slot"
    );

    let output = f.run(&["models", "list", "--role", "NOPE", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations.iter().any(|item| item["code"] == "ROLE_UNKNOWN")
    }));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("NOPE"));

    // An unsafe Registry identifier is redacted, never echoed.
    let registry = f.policies.join("MODEL_REGISTRY.yaml");
    let source = fs::read_to_string(&registry)?;
    fs::write(
        &registry,
        source.replace("model_id: fixture/glm", "model_id: sk-fixture"),
    )?;
    let output = f.run(&["models", "list", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "MODEL_ID_UNSAFE")
    }));
    let glm = value["models"]
        .as_array()
        .and_then(|models| {
            models
                .iter()
                .find(|model| model["key"] == "opencode_glm_5_4")
        })
        .ok_or("glm entry")?;
    assert_eq!(glm["model_id"], "[REDACTED]");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("sk-fixture"));

    // `--role` must not hide the integrity signal by filtering the entry.
    let output = f.run(&["models", "list", "--role", "R3_PRIMARY_DEVELOPER", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["models"].as_array().map(Vec::len), Some(0));
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "MODEL_ID_UNSAFE")
    }));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("sk-fixture"));
    Ok(())
}

#[test]
fn profiles_list_refuses_a_symlinked_config_root() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let elsewhere = f.temp.path().join("elsewhere");
    fs::create_dir_all(&elsewhere)?;
    fs::write(elsewhere.join("standard.toml"), VALID_PROFILE)?;
    let profiles = f.xdg.join("agyflow/profiles");
    fs::create_dir_all(&profiles)?;
    fs::remove_dir(&profiles)?;
    symlink(&elsewhere, &profiles)?;
    let output = f.run(&["profiles", "list", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_PATH_INVALID")
    }));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("standard"));
    Ok(())
}

#[test]
fn config_validate_fails_closed_and_redacts_unknown_keys() -> Result<(), Box<dyn std::error::Error>>
{
    let f = Fixture::new()?;
    f.profile(
        "standard",
        &PROFILE.replace("description", "surprise = 1\ndescription"),
    )?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let body = String::from_utf8_lossy(&output.stdout);
    assert!(!body.contains("surprise"));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    assert_eq!(value["validation"], "FAIL");
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations.iter().any(|item| {
            item["code"] == "PROFILE_UNKNOWN_FIELD" && item["path"] == "[REDACTED_FIELD]"
        })
    }));

    f.profile(
        "standard",
        &PROFILE.replace(
            "model = \"fixture_controller\"",
            "model = \"fixture_controller\"\nmodel_id = \"raw\"",
        ),
    )?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let body = String::from_utf8_lossy(&output.stdout);
    assert!(!body.contains("model_id"));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["path"] == "roles.R0_CONTROLLER.[REDACTED_FIELD]")
    }));
    Ok(())
}

#[test]
fn config_validate_without_a_profile_never_passes() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    assert_eq!(value["validation"], "FAIL");
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert!(
        value.get("profile").is_none(),
        "an unresolved Profile must be omitted, not null"
    );
    assert!(value.get("effective").is_none());
    assert!(value.get("fingerprint").is_none());
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_NOT_RESOLVED")
    }));
    Ok(())
}

#[test]
fn config_validate_enforces_the_size_encoding_and_bom_rules()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    // The boundary is inclusive: exactly 64 KiB is still inside the limit, and
    // the padded Profile is resolver-valid so exit 0 means the whole pipeline.
    let padded = format!(
        "{VALID_PROFILE}{}",
        " ".repeat(64 * 1024 - VALID_PROFILE.len())
    );
    assert_eq!(padded.len(), 64 * 1024);
    f.profile("standard", &padded)?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(0));

    f.profile("standard", &format!("{padded} "))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_PATH_INVALID")
    }));

    // Encoding is a schema defect, not a path defect.
    fs::write(f.xdg.join("agyflow/profiles/standard.toml"), [0xffu8, 0xfe])?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_SCHEMA_INVALID" && item["path"] == "document")
    }));

    // A BOM is rejected even though the TOML lexer would silently skip it.
    f.profile("standard", &format!("{}{PROFILE}", '\u{feff}'))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_SCHEMA_INVALID" && item["path"] == "document")
    }));
    Ok(())
}

#[test]
fn config_validate_refuses_non_regular_and_symlinked_profile_files()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let profiles = f.xdg.join("agyflow/profiles");
    fs::create_dir_all(&profiles)?;
    let target = f.temp.path().join("target.toml");
    fs::write(&target, PROFILE)?;
    symlink(&target, profiles.join("standard.toml"))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_PATH_INVALID")
    }));

    fs::remove_file(profiles.join("standard.toml"))?;
    // A FIFO is openable but not a regular file: without the `is_file` guard
    // the read would succeed with zero bytes and report a schema defect.
    mkfifoat(
        CWD,
        profiles.join("standard.toml"),
        Mode::from_bits_truncate(0o600),
    )?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_PATH_INVALID")
    }));
    Ok(())
}

#[test]
fn config_validate_reports_role_specific_fallback_ceilings()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let architect = PROFILE.replace(
        "[roles.R3_PRIMARY_DEVELOPER]",
        "[[roles.R2_ARCHITECT.fallbacks]]\nagent = \"codex\"\nprovider = \"fixture\"\nmodel = \"fixture_scientist\"\n\n[roles.R3_PRIMARY_DEVELOPER]",
    );
    assert_ne!(architect, PROFILE);
    f.profile("standard", &architect)?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "FALLBACK_UNAUTHORIZED")
    }));

    let scientist = PROFILE.replace(
        "[roles.R8_INDEPENDENT_REVIEWER]",
        "[[roles.R7_SCIENTIFIC_ANALYST.fallbacks]]\nagent = \"agy\"\nprovider = \"fixture\"\nmodel = \"fixture_reviewer_fallback\"\n\n[roles.R8_INDEPENDENT_REVIEWER]",
    );
    assert_ne!(scientist, PROFILE);
    f.profile("standard", &scientist)?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "ESCALATION_FORBIDDEN")
    }));

    // R8 authorizes exactly one fallback; a second exceeds the chain ceiling.
    let reviewer = PROFILE.replace(
        "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"\nprovider = \"fixture\"\nmodel = \"fixture_reviewer_fallback\"\neffort = \"high\"",
        "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"\nprovider = \"fixture\"\nmodel = \"fixture_reviewer_fallback\"\neffort = \"high\"\n\n[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"opencode\"\nprovider = \"fixture\"\nmodel = \"fixture_secondary_quota\"\neffort = \"high\"",
    );
    assert_ne!(reviewer, PROFILE);
    f.profile("standard", &reviewer)?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "FALLBACK_CHAIN_TOO_LONG")
    }));
    Ok(())
}

#[test]
fn config_validate_reports_a_missing_config_root_as_unknown()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", PROFILE)?;
    fs::remove_dir_all(&f.xdg)?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_UNKNOWN")
    }));
    Ok(())
}

#[test]
fn config_validate_rejects_unknown_names_and_symlinked_sources()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let output = f.run(&["config", "validate", "--profile", "missing", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_UNKNOWN")
    }));

    // Names are validated before a path is built, so traversal never runs and
    // the grammar defect is reported as such, not as a missing file.
    let output = f.run(&["config", "validate", "--profile", "../standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_NAME_INVALID")
    }));

    // A symlinked `profiles/` component is refused by the NOFOLLOW open.
    let elsewhere = f.temp.path().join("elsewhere");
    fs::create_dir_all(&elsewhere)?;
    fs::write(elsewhere.join("standard.toml"), PROFILE)?;
    let profiles = f.xdg.join("agyflow/profiles");
    fs::create_dir_all(&profiles)?;
    fs::remove_dir(&profiles)?;
    symlink(&elsewhere, &profiles)?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_PATH_INVALID")
    }));
    Ok(())
}

// ---------------------------------------------------------------------------
// 4A-3.4: CLI overrides (CFG-CLI-01…10), Profile selection (CFG-CFG-08…14) and
// global schema 2 (CFG-CFG-04/06/07). Every fixture keeps HOME,
// XDG_CONFIG_HOME, the policy directory and the Git worktree in its own
// temporary tree.
// ---------------------------------------------------------------------------

fn allowlist_config(allowed: &[&str], default: Option<&str>) -> String {
    let mut text = String::from(
        "schema = 2\n[profiles]\nproject_selection = \"ALLOWLIST\"\nrequire_project_fingerprint = true\nallowed = [",
    );
    for name in allowed {
        text.push_str(&format!("\"{name}\","));
    }
    text.push_str("]\n");
    if let Some(default) = default {
        text.push_str(&format!("default = \"{default}\"\n"));
    }
    text
}

fn selection_document(profile: &str, fingerprint: &str) -> String {
    format!(
        "schema = \"agyflow.project-profile\"\nversion = 1\nprofile = \"{profile}\"\nexpected_profile_fingerprint = \"{fingerprint}\"\n"
    )
}

fn write_selection(f: &Fixture, text: &str) -> io::Result<()> {
    let directory = f.project.join(".agyflow");
    fs::create_dir_all(&directory)?;
    fs::write(directory.join("profile.toml"), text)
}

fn initialize_project(f: &Fixture) -> Result<(), Box<dyn std::error::Error>> {
    f.init_git()?;
    assert!(f.run(&["init"])?.status.success());
    Ok(())
}

#[test]
fn diagnostic_overrides_require_the_dry_run_latch() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    let file: Value = serde_json::from_slice(
        &f.run(&["config", "validate", "--profile", "standard", "--json"])?
            .stdout,
    )?;
    assert_eq!(file["authorization"], "AUTHORIZED");
    assert_eq!(file["effective"]["origin"], "FILE");
    assert_eq!(
        file["effective"]["roles"]["R3_PRIMARY_DEVELOPER"]["binding_source"],
        "PROFILE"
    );
    assert!(
        file["provenance"]
            .as_object()
            .is_some_and(|provenance| provenance
                .keys()
                .all(|key| !key.ends_with(".binding_source"))),
        "a file-only result keeps no resolver-owned binding_source provenance"
    );

    // CFG-CLI-05: without the latch the command fails before reading a Profile
    // and produces no consumable Effective Configuration at all.
    let output = f.run(&[
        "config",
        "validate",
        "--profile",
        "standard",
        "--role-model",
        "developer=codex_gpt_6_2_astra",
        "--json",
    ])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    assert_eq!(value["validation"], "FAIL");
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert_eq!(value["stage"], "STRUCTURE");
    assert_eq!(value["binding"], "NOT_BOUND");
    assert_eq!(value["dry_run"], Value::Bool(false));
    assert!(value.get("effective").is_none());
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "DRY_RUN_REQUIRED_FOR_OVERRIDE")
    }));

    // CFG-CLI-10: an equal-valued override still changes `origin`, so the
    // effective fingerprint can never reproduce the file authorization, while
    // the Profile fingerprint stays the document's.
    let output = f.run(&[
        "config",
        "validate",
        "--profile",
        "standard",
        "--role-effort",
        "controller=medium",
        "--dry-run",
        "--json",
    ])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["dry_run"], Value::Bool(true));
    assert_eq!(value["authorization"], "AUTHORIZED");
    assert_eq!(value["effective"]["origin"], "CLI_OVERRIDE");
    assert_eq!(
        value["profile"]["fingerprint"],
        file["profile"]["fingerprint"]
    );
    assert_ne!(value["fingerprint"], file["fingerprint"]);
    assert_eq!(
        value["fingerprint"],
        Value::String(effective_fingerprint(
            value["fingerprint_input"].as_str().ok_or("input")?
        ))
    );
    let input: Value = serde_json::from_str(value["fingerprint_input"].as_str().ok_or("input")?)?;
    assert_eq!(input, value["effective"]);
    assert_eq!(
        value["effective"]["roles"]["R0_CONTROLLER"]["model"],
        file["effective"]["roles"]["R0_CONTROLLER"]["model"]
    );
    assert_eq!(
        value["effective"]["roles"]["R0_CONTROLLER"]["effort"],
        file["effective"]["roles"]["R0_CONTROLLER"]["effort"]
    );
    assert_eq!(
        value["effective"]["roles"]["R0_CONTROLLER"]["binding_source"],
        "CLI_OVERRIDE"
    );
    assert_eq!(
        value["provenance"]["roles.R0_CONTROLLER.effort"]["winner"],
        "CLI_OVERRIDE"
    );
    assert_eq!(
        value["provenance"]["roles.R0_CONTROLLER.binding_source"]["winner"],
        "CLI_OVERRIDE"
    );
    // Only the overridden role is marked; the rest keep the file winner.
    assert_eq!(
        value["effective"]["roles"]["R3_PRIMARY_DEVELOPER"]["binding_source"],
        "PROFILE"
    );
    assert_eq!(value["sources"][0]["sha256"], file["sources"][0]["sha256"]);

    // A model override adopts the Registry key's agent and provider and is
    // still judged by the authorization predicate: R2's key is not authorized
    // for the developer slot, and the diagnostic PASS never widens it.
    let output = f.run(&[
        "config",
        "validate",
        "--profile",
        "standard",
        "--role-model",
        "developer=codex_gpt_6_2_astra",
        "--dry-run",
        "--json",
    ])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "PASS");
    assert_eq!(value["validation"], "FAIL");
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert_eq!(value["binding"], "NOT_BOUND");
    assert_eq!(
        value["effective"]["roles"]["R3_PRIMARY_DEVELOPER"]["agent"],
        "codex"
    );
    assert_eq!(
        value["effective"]["roles"]["R3_PRIMARY_DEVELOPER"]["model"],
        "codex_gpt_6_2_astra"
    );
    for field in ["model", "agent", "provider"] {
        assert_eq!(
            value["provenance"][format!("roles.R3_PRIMARY_DEVELOPER.{field}")]["winner"],
            "CLI_OVERRIDE",
            "{field}"
        );
        assert_eq!(
            value["provenance"][format!("roles.R3_PRIMARY_DEVELOPER.{field}")]["shadowed"],
            serde_json::json!(["PROFILE", "BUILTIN"]),
            "{field}"
        );
    }
    assert_eq!(
        value["effective"]["roles"]["R3_PRIMARY_DEVELOPER"]["binding_source"],
        "CLI_OVERRIDE"
    );
    assert_eq!(
        value["effective"]["roles"]["R4_SECONDARY_DEVELOPER"]["binding_source"],
        "PROFILE"
    );
    assert!(
        value["provenance"]
            .get("roles.R4_SECONDARY_DEVELOPER.binding_source")
            .is_none()
    );
    assert!(value["violations"].as_array().is_some_and(|violations| {
        let codes: Vec<&str> = violations
            .iter()
            .filter_map(|item| item["code"].as_str())
            .collect();
        codes.contains(&"MODEL_NOT_AUTHORIZED_FOR_ROLE")
            && codes.contains(&"PROFILE_NOT_AUTHORIZED")
    }));

    // An effort override on a role that omitted `effort` shadows BUILTIN,
    // never a PROFILE declaration that did not exist.
    let output = f.run(&[
        "config",
        "validate",
        "--profile",
        "standard",
        "--role-effort",
        "developer=low",
        "--dry-run",
        "--json",
    ])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(
        value["effective"]["roles"]["R3_PRIMARY_DEVELOPER"]["effort"],
        "low"
    );
    assert_eq!(
        value["provenance"]["roles.R3_PRIMARY_DEVELOPER.effort"]["winner"],
        "CLI_OVERRIDE"
    );
    assert_eq!(
        value["provenance"]["roles.R3_PRIMARY_DEVELOPER.effort"]["shadowed"],
        serde_json::json!(["BUILTIN"])
    );
    Ok(())
}

#[test]
fn diagnostic_overrides_use_one_error_vocabulary() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    let cases: [(&[&str], &str, &str); 8] = [
        (
            &["--role-model", "developer"],
            "OVERRIDE_SYNTAX_INVALID",
            "",
        ),
        (
            &["--role-model", "developer="],
            "OVERRIDE_SYNTAX_INVALID",
            "",
        ),
        (
            &["--role-model", "developer=-x"],
            "OVERRIDE_SYNTAX_INVALID",
            "-x",
        ),
        (&["--role-model", "nobody=key"], "ROLE_UNKNOWN", "nobody"),
        (
            &["--role-model", "R9_FINAL_AUDITOR=key"],
            "ROLE_NOT_AUTHORIZED",
            "R9_FINAL_AUDITOR",
        ),
        (
            &["--role-model", "developer=provider/model-id"],
            "OVERRIDE_FIELD_NOT_ALLOWED",
            "provider/model-id",
        ),
        (
            &["--role-effort", "developer=turbo"],
            "EFFORT_UNSUPPORTED",
            "turbo",
        ),
        (
            &[
                "--role-model",
                "developer=opencode_glm_5_4",
                "--role-model",
                "complex_developer=opencode_glm_5_3_flash",
            ],
            "CONFIG_SOURCE_CONFLICT",
            "",
        ),
    ];
    for (case, code, leaked) in cases {
        let mut args = vec![
            "config",
            "validate",
            "--profile",
            "standard",
            "--dry-run",
            "--json",
        ];
        args.extend_from_slice(case);
        let output = f.run(&args)?;
        assert_eq!(output.status.code(), Some(2), "{case:?}");
        let body = String::from_utf8_lossy(&output.stdout).into_owned();
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(value["state"], "FAIL", "{case:?}");
        assert_eq!(value["validation"], "FAIL", "{case:?}");
        assert_eq!(value["authorization"], "NOT_AUTHORIZED", "{case:?}");
        assert_eq!(value["stage"], "STRUCTURE", "{case:?}");
        assert_eq!(value["binding"], "NOT_BOUND", "{case:?}");
        assert!(value.get("effective").is_none(), "{case:?}");
        assert!(
            value["violations"]
                .as_array()
                .is_some_and(|violations| { violations.iter().any(|item| item["code"] == code) }),
            "{case:?} must report {code}"
        );
        if !leaked.is_empty() {
            assert!(!body.contains(leaked), "{case:?} must not echo {leaked}");
            assert!(
                !String::from_utf8_lossy(&output.stderr).contains(leaked),
                "{case:?} must not echo {leaked} on stderr"
            );
        }
    }
    Ok(())
}

#[test]
fn authorization_commands_never_accept_overrides() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    // Baseline: no Profile is selected, so no Profile blocker is invented.
    let output = f.run(&["gate", "--json"])?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["decision"], "DENY");
    assert_eq!(
        value["blockers"],
        serde_json::json!([
            "PROJECT_NOT_INITIALIZED",
            "PROJECT_REVISION_UNAVAILABLE",
            "RUNTIME_PROJECT_UNVERIFIED",
            "RUNTIME_OWNERSHIP_UNVERIFIED",
            "RUNTIME_SESSION_UNVERIFIED",
            "RUNTIME_CONFORMANCE_UNVERIFIED",
            "RUNTIME_COMPATIBILITY_UNVERIFIED",
            "RUNTIME_CONTRACT_UNIMPLEMENTED"
        ]),
        "unselected gate blockers must match the byte-stable baseline list"
    );
    let baseline = serde_json::to_vec(&value)?;

    // Re-running the same unselected command yields the same bytes.
    let second = f.run(&["gate", "--json"])?;
    let second_value: Value = serde_json::from_slice(&second.stdout)?;
    assert_eq!(serde_json::to_vec(&second_value)?, baseline);

    // CFG-CLI-01/02: overrides are refused, never silently ignored.
    for case in [
        &[
            "gate",
            "--json",
            "--role-model",
            "developer=opencode_glm_5_4",
        ][..],
        &["gate", "--json", "--role-effort", "developer=medium"][..],
    ] {
        let output = f.run(case)?;
        assert_eq!(output.status.code(), Some(2), "{case:?}");
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(value["decision"], "DENY");
        assert!(
            value["blockers"].as_array().is_some_and(|blockers| blockers
                .iter()
                .any(|item| item == "OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION")),
            "{case:?}"
        );
    }
    for case in [
        &[
            "start",
            "--dry-run",
            "--role-model",
            "developer=opencode_glm_5_4",
        ][..],
        &["resume", "--dry-run", "--role-effort", "developer=medium"][..],
    ] {
        let output = f.run(case)?;
        assert_eq!(output.status.code(), Some(2), "{case:?}");
        let text = String::from_utf8(output.stdout)?;
        assert!(text.contains("result = \"BLOCKED\""), "{case:?}");
        assert!(
            text.contains("OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION"),
            "{case:?}"
        );
        assert!(text.contains("verified_launch_arguments = []"), "{case:?}");
    }

    // CFG-CLI-03/04: with no resolution, a restated name has nothing to match.
    let output = f.run(&["gate", "--json", "--profile", "standard"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(
        value["blockers"]
            .as_array()
            .is_some_and(|blockers| { blockers.iter().any(|item| item == "PROFILE_NOT_RESOLVED") })
    );
    Ok(())
}

#[test]
fn selected_profile_is_bound_only_diagnostically() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    f.profile(
        "unbound",
        &VALID_PROFILE
            .replace("name = \"standard\"", "name = \"unbound\"")
            .replace(
                "model = \"opencode_glm_5_4\"",
                "model = \"fixture_primary\"",
            ),
    )?;
    let fingerprint = profile_fingerprint(VALID_PROFILE)?;
    let unbound_fingerprint = profile_fingerprint(
        &VALID_PROFILE
            .replace("name = \"standard\"", "name = \"unbound\"")
            .replace(
                "model = \"opencode_glm_5_4\"",
                "model = \"fixture_primary\"",
            ),
    )?;
    f.global(&allowlist_config(&["standard", "unbound"], None))?;
    initialize_project(&f)?;
    write_selection(&f, &selection_document("standard", &fingerprint))?;

    // CFG-RT-01: the resolved Profile is authorized but the Runtime has no
    // binding, so the gate gains exactly that blocker.
    let output = f.run(&["gate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["decision"], "DENY");
    assert!(
        value["blockers"]
            .as_array()
            .is_some_and(|blockers| blockers.iter().any(|item| item == "PROFILE_UNBOUND"))
    );

    // Restating the resolved name is allowed; a different name is not.
    let output = f.run(&["gate", "--json", "--profile", "standard"])?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["blockers"].as_array().is_some_and(|blockers| {
        blockers.iter().any(|item| item == "PROFILE_UNBOUND")
            && !blockers
                .iter()
                .any(|item| item == "PROFILE_OVERRIDE_NOT_ALLOWED")
    }));
    let output = f.run(&["gate", "--json", "--profile", "unbound"])?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["blockers"].as_array().is_some_and(|blockers| {
        blockers
            .iter()
            .any(|item| item == "PROFILE_OVERRIDE_NOT_ALLOWED")
            && !blockers.iter().any(|item| item == "PROFILE_UNBOUND")
    }));

    // A selection that does not satisfy the predicate must not fall back.
    write_selection(&f, &selection_document("unbound", &unbound_fingerprint))?;
    let output = f.run(&["gate", "--json"])?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["blockers"].as_array().is_some_and(|blockers| {
        blockers.iter().any(|item| item == "PROFILE_NOT_AUTHORIZED")
            && !blockers.iter().any(|item| item == "PROFILE_UNBOUND")
    }));

    // A malformed selection file fails closed with the documented gate
    // blocker instead of reading as "no selection".
    write_selection(&f, &selection_document("standard", &"0".repeat(64)))?;
    let output = f.run(&["gate", "--json"])?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["blockers"].as_array().is_some_and(|blockers| {
        blockers.iter().any(|item| item == "PROFILE_NOT_AUTHORIZED")
            && !blockers.iter().any(|item| item == "PROFILE_UNBOUND")
    }));
    Ok(())
}

#[test]
fn project_profile_selection_is_validated() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    f.profile(
        "second",
        &VALID_PROFILE.replace("name = \"standard\"", "name = \"second\""),
    )?;
    let fingerprint = profile_fingerprint(VALID_PROFILE)?;
    let second =
        profile_fingerprint(&VALID_PROFILE.replace("name = \"standard\"", "name = \"second\""))?;
    assert_ne!(fingerprint, second);
    f.global(&allowlist_config(&["standard"], None))?;
    initialize_project(&f)?;
    write_selection(&f, &selection_document("standard", &fingerprint))?;

    // A validated selection resolves without `--profile` and is audited as a
    // PROJECT source next to the GLOBAL one.
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["profile"]["name"], "standard");
    assert_eq!(value["authorization"], "AUTHORIZED");
    let sources = value["sources"].as_array().ok_or("sources")?;
    let kinds: Vec<&str> = sources
        .iter()
        .filter_map(|source| source["kind"].as_str())
        .collect();
    assert_eq!(kinds, vec!["GLOBAL", "PROJECT", "PROFILE"]);
    let selection_text = selection_document("standard", &fingerprint);
    assert_eq!(
        sources[1]["sha256"],
        format!("{:x}", Sha256::digest(selection_text.as_bytes()))
    );

    // CFG-CFG-10: the pin is compared against the canonical content digest.
    write_selection(&f, &selection_document("standard", &"0".repeat(64)))?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_FINGERPRINT_MISMATCH")
    }));
    // An explicit `--profile` replaces the name, never the audit: the same
    // malformed selection stays visible instead of being masked by the flag.
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["validation"], "FAIL");
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_FINGERPRINT_MISMATCH")
    }));

    // CFG-CFG-09: only globally allowed names may be selected.
    write_selection(&f, &selection_document("second", &second))?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_NOT_ALLOWED_FOR_PROJECT")
    }));

    // CFG-CFG-14: selection may not declare roles, defaults or a policy dir.
    write_selection(
        &f,
        &format!(
            "{}[roles.R3_PRIMARY_DEVELOPER]\nmodel = \"opencode_glm_5_4\"\n",
            selection_document("standard", &fingerprint)
        ),
    )?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_UNKNOWN_FIELD")
    }));

    // A name that cannot be a Profile name is a grammar defect, not a lookup
    // miss, and the raw name is never echoed.
    write_selection(&f, &selection_document("../escape", &fingerprint))?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let body = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(!body.contains("../escape"));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_NAME_INVALID")
    }));

    // CFG-CFG-12: a selection file without project metadata fails closed.
    write_selection(&f, &selection_document("standard", &fingerprint))?;
    fs::remove_file(f.project.join(".agyflow/project.toml"))?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROJECT_NOT_INITIALIZED")
    }));

    // CFG-CFG-08: a symlinked selection leaf is refused by the NOFOLLOW open.
    f.run(&["init"])?;
    let elsewhere = f.temp.path().join("elsewhere-selection");
    fs::create_dir_all(&elsewhere)?;
    let selection_text = selection_document("standard", &fingerprint);
    fs::write(elsewhere.join("profile.toml"), &selection_text)?;
    let selection_path = f.project.join(".agyflow/profile.toml");
    fs::remove_file(&selection_path)?;
    symlink(elsewhere.join("profile.toml"), &selection_path)?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_PATH_INVALID")
    }));

    // A symlinked `.agyflow` directory is refused even earlier, by the project
    // metadata walk, so nothing downstream can ever read through it.
    fs::remove_file(&selection_path)?;
    let metadata = fs::read(f.project.join(".agyflow/project.toml"))?;
    fs::write(elsewhere.join("project.toml"), metadata)?;
    fs::remove_dir_all(f.project.join(".agyflow"))?;
    symlink(&elsewhere, f.project.join(".agyflow"))?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    assert!(
        value.get("profile").is_none(),
        "a linked project directory must not resolve a Profile"
    );
    Ok(())
}

#[test]
fn project_selection_deny_and_global_default() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    let fingerprint = profile_fingerprint(VALID_PROFILE)?;
    f.global("schema = 2\n")?;
    initialize_project(&f)?;

    // DENY is the default: a project selection is refused outright.
    write_selection(&f, &selection_document("standard", &fingerprint))?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROJECT_PROFILE_NOT_ALLOWED")
    }));

    // The global default still applies when the project selects nothing.
    fs::remove_file(f.project.join(".agyflow/profile.toml"))?;
    f.global("schema = 2\n[profiles]\ndefault = \"standard\"\n")?;
    let output = f.run(&["config", "validate", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["profile"]["name"], "standard");
    assert_eq!(value["authorization"], "AUTHORIZED");
    let sources = value["sources"].as_array().ok_or("sources")?;
    assert!(
        !sources.iter().any(|source| source["kind"] == "PROJECT"),
        "a global default must not claim a project source"
    );
    Ok(())
}

#[test]
fn global_schema_two_is_structured_and_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    // Schema 2 itself is accepted.
    f.global("schema = 2\n")?;
    assert!(f.run(&["status", "--json"])?.status.success());

    for (text, code) in [
        ("policy_dir = \"/tmp/policy\"\n", "PROFILE_SCHEMA_INVALID"),
        ("schema = 3\n", "GLOBAL_CONFIG_SCHEMA_UNSUPPORTED"),
        ("schema = -1\n", "GLOBAL_CONFIG_SCHEMA_UNSUPPORTED"),
        (
            "schema = 2\n[profiles]\nbogus = 1\n",
            "PROFILE_UNKNOWN_FIELD",
        ),
        (
            "schema = 1\n[profiles]\ndir = \"/tmp/x\"\n",
            "PROFILE_UNKNOWN_FIELD",
        ),
        (
            "schema = 2\n[profiles]\nproject_selection = \"ALLOWLIST\"\n",
            "PROFILE_CONFIG_INVALID",
        ),
        (
            "schema = 2\n[profiles]\ndefault = \"Standard\"\n",
            "PROFILE_NAME_INVALID",
        ),
        (
            "schema = 2\n[profiles]\nrequire_project_fingerprint = false\n",
            "PROFILE_CONFIG_INVALID",
        ),
        (
            "schema = 2\n[profiles]\nallowed = [\"../escape\"]\n",
            "PROFILE_NAME_INVALID",
        ),
        (
            "schema = 2\n[profiles]\nproject_selection = \"ALLOWLIST\"\nallowed = [\"standard\", \"standard\"]\n",
            "CONFIG_SOURCE_CONFLICT",
        ),
        ("schema = 2\nschema = 1\n", "CONFIG_SOURCE_CONFLICT"),
        (
            "schema = 2\n[cli]\nbogus = \"/bin/true\"\n",
            "PROFILE_UNKNOWN_FIELD",
        ),
        (
            "schema = 1\n[cli]\nbogus = \"/bin/true\"\n",
            "PROFILE_UNKNOWN_FIELD",
        ),
        (
            "schema = 2\n[profiles]\ndir = \"relative/profiles\"\n",
            "PROFILE_SCHEMA_INVALID",
        ),
    ] {
        f.global(text)?;
        let output = f.run(&["status", "--json"])?;
        assert_eq!(output.status.code(), Some(2), "{text}");
        let body = String::from_utf8_lossy(&output.stdout).into_owned();
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(value["state"], "FAIL", "{text}");
        assert_eq!(value["error_code"], code, "{text}");
        assert!(!body.contains("bogus"), "{text} must not echo a raw key");
    }
    // Global invalid UTF-8 is a document schema defect, not a path defect.
    fs::write(f.xdg.join("agyflow/config.toml"), [0xff, 0xfe])?;
    let output = f.run(&["status", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["error_code"], "PROFILE_SCHEMA_INVALID");
    Ok(())
}

#[test]
fn resolve_stage_and_explain_indices_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    // A missing Registry cannot be silently treated as "no model rules".
    fs::remove_file(f.policies.join("MODEL_REGISTRY.yaml"))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    assert_eq!(value["stage"], "RESOLVE");
    assert_eq!(value["pending"], serde_json::json!(["AUTHORIZE", "BIND"]));
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert_eq!(value["binding"], "NOT_BOUND");
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_NOT_AUTHORIZED" && item["path"] == "registry")
    }));
    Ok(())
}

#[test]
fn explain_rejects_out_of_range_indices() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    for field in [
        "roles.R3_PRIMARY_DEVELOPER.fallbacks.9",
        "roles.R3_PRIMARY_DEVELOPER.fallbacks.0.model.extra",
    ] {
        let output = f.run(&[
            "config",
            "explain",
            "--profile",
            "standard",
            "--field",
            field,
            "--json",
        ])?;
        assert_eq!(output.status.code(), Some(2), "{field}");
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(value["state"], "FAIL", "{field}");
        assert_eq!(value["authorization"], "NOT_AUTHORIZED", "{field}");
        assert!(value["violations"].as_array().is_some_and(|violations| {
            violations
                .iter()
                .any(|item| item["code"] == "CONFIG_FIELD_UNKNOWN")
        }));
    }
    Ok(())
}

#[test]
fn profiles_list_reports_selection_state() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    f.profile(
        "second",
        &VALID_PROFILE.replace("name = \"standard\"", "name = \"second\""),
    )?;
    let fingerprint = profile_fingerprint(VALID_PROFILE)?;
    f.global(&allowlist_config(&["standard"], None))?;
    initialize_project(&f)?;
    write_selection(&f, &selection_document("standard", &fingerprint))?;

    let output = f.run(&["profiles", "list", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    // Listing is a structure view: it never claims a dispatch authorization.
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert_eq!(value["binding"], "NOT_BOUND");
    let profiles = value["profiles"].as_array().ok_or("profiles")?;
    let standard = profiles
        .iter()
        .find(|entry| entry["name"] == "standard")
        .ok_or("standard")?;
    assert_eq!(standard["selected"], Value::Bool(true));
    assert_eq!(standard["allowed_for_project"], Value::Bool(true));
    assert_eq!(standard["authorization"], "AUTHORIZED");
    let second = profiles
        .iter()
        .find(|entry| entry["name"] == "second")
        .ok_or("second")?;
    assert_eq!(second["selected"], Value::Bool(false));
    assert_eq!(second["allowed_for_project"], Value::Bool(false));
    Ok(())
}

#[test]
fn doctor_reports_a_profile_as_diagnostic_only() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    let plain: Value = serde_json::from_slice(&f.run(&["doctor", "--json"])?.stdout)?;
    for key in ["profile_binding", "effective_fingerprint", "authorization"] {
        assert!(plain.get(key).is_none(), "{key} must be opt-in");
    }
    assert_eq!(plain["launch"], "BLOCKED");

    let output = f.run(&["doctor", "--json", "--profile", "standard"])?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["profile_binding"], "DIAGNOSTIC_ONLY");
    assert_eq!(value["authorization"], "AUTHORIZED");
    assert_eq!(
        value["effective_fingerprint"].as_str().map(str::len),
        Some(64)
    );
    assert_eq!(value["launch"], "BLOCKED");

    // A Profile that cannot be resolved is reported as unresolved and makes
    // the diagnostic fail, instead of borrowing the authorized shape.
    let output = f.run(&["doctor", "--json", "--profile", "missing"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["profile_binding"], "UNRESOLVED");
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert!(value.get("effective_fingerprint").is_none());
    assert_eq!(value["launch"], "BLOCKED");
    Ok(())
}

#[test]
fn overrides_cannot_bypass_mandatory_constraints() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    // R8 mandates `high`; an override is reported, never silently corrected,
    // and the authorization predicate still withholds the pass.
    let output = f.run(&[
        "config",
        "validate",
        "--profile",
        "standard",
        "--role-effort",
        "reviewer=low",
        "--dry-run",
        "--json",
    ])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["validation"], "FAIL");
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert_eq!(
        value["effective"]["roles"]["R8_INDEPENDENT_REVIEWER"]["effort"],
        "low"
    );
    assert!(value["violations"].as_array().is_some_and(|violations| {
        let codes: Vec<&str> = violations
            .iter()
            .filter_map(|item| item["code"].as_str())
            .collect();
        codes.contains(&"EFFORT_CONSTRAINT_CONFLICT") && codes.contains(&"PROFILE_NOT_AUTHORIZED")
    }));
    Ok(())
}

#[test]
fn config_paths_refuse_symlinked_components_and_accept_a_symlinked_xdg_root()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    // A symlinked `$XDG_CONFIG_HOME/agyflow` directory is refused even when a
    // real `profiles` directory sits behind it.
    let real_agyflow = f.temp.path().join("real-agyflow");
    fs::rename(f.xdg.join("agyflow"), &real_agyflow)?;
    symlink(&real_agyflow, f.xdg.join("agyflow"))?;
    let output = f.run(&["status", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["error_code"], "PROFILE_CONFIG_INVALID");
    fs::remove_file(f.xdg.join("agyflow"))?;
    fs::rename(&real_agyflow, f.xdg.join("agyflow"))?;

    // A symlinked config leaf is refused as a path defect, not read.
    let outside_config = f.temp.path().join("outside.toml");
    fs::write(&outside_config, "schema = 1\n")?;
    let config = f.xdg.join("agyflow/config.toml");
    symlink(&outside_config, &config)?;
    let output = f.run(&["status", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["error_code"], "PROFILE_CONFIG_INVALID");
    fs::remove_file(&config)?;

    // A linked legacy directory is a path defect rather than "no config".
    let legacy_target = f.temp.path().join("legacy-target");
    fs::create_dir_all(&legacy_target)?;
    fs::write(legacy_target.join("config.toml"), "schema = 1\n")?;
    symlink(&legacy_target, f.xdg.join("agy-collab"))?;
    let output = f.run(&["status", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["error_code"], "PROFILE_CONFIG_INVALID");
    fs::remove_file(f.xdg.join("agy-collab"))?;

    // The XDG root itself may be a symlink; the trusted root is canonicalised
    // and components below it are still opened with O_NOFOLLOW.
    let real_xdg = f.temp.path().join("real-xdg");
    fs::create_dir_all(real_xdg.join("agyflow/profiles"))?;
    fs::write(real_xdg.join("agyflow/config.toml"), "schema = 2\n")?;
    fs::write(
        real_xdg.join("agyflow/profiles/standard.toml"),
        VALID_PROFILE,
    )?;
    fs::remove_dir_all(&f.xdg)?;
    symlink(&real_xdg, &f.xdg)?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["authorization"], "AUTHORIZED");

    // A linked `agyflow` component below the accepted root is refused.
    fs::remove_dir_all(real_xdg.join("agyflow"))?;
    let moved = real_xdg.join("agyflow-real");
    fs::create_dir_all(moved.join("profiles"))?;
    fs::write(moved.join("profiles/standard.toml"), VALID_PROFILE)?;
    symlink(&moved, real_xdg.join("agyflow"))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["error_code"], "PROFILE_CONFIG_INVALID");
    Ok(())
}

#[test]
fn dangling_default_xdg_root_is_not_treated_as_missing() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    fs::remove_dir_all(&f.xdg)?;
    let missing_target = f.temp.path().join("missing-xdg-target");
    symlink(&missing_target, &f.xdg)?;
    let output = f.run(&["gate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["decision"], "DENY");
    assert!(
        value["blockers"].as_array().is_some_and(|blockers| {
            blockers
                .iter()
                .any(|blocker| blocker == "PROFILE_NOT_AUTHORIZED")
        }),
        "dangling XDG root must fold the malformed record directory into the gate: {value}"
    );
    Ok(())
}

#[test]
fn gate_serializes_a_non_utf8_worktree_root() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let raw = std::ffi::OsString::from_vec(b"worktree-\xff".to_vec());
    let root = f.temp.path().join(raw);
    fs::create_dir_all(&root)?;
    let output = f.cli(&root, &["gate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["decision"], "DENY");
    assert!(value["project"]["root"].is_string());
    Ok(())
}

#[test]
fn policy_failure_preserves_record_diagnostics_and_list_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    let auth_dir = f.xdg.join("agyflow/authorizations");
    fs::create_dir_all(&auth_dir)?;
    fs::write(
        auth_dir.join("a.toml"),
        "schema = \"wrong\"\nid = \"auth-zulu\"\n",
    )?;
    fs::write(
        auth_dir.join("z.toml"),
        "schema = \"wrong\"\nid = \"auth-alpha\"\n",
    )?;
    f.global(&format!(
        "schema = 2\nexpected_policy_fingerprint = \"{}\"\n",
        "0".repeat(64)
    ))?;
    let has_both = |value: &Value| -> bool {
        let violations = value["violations"].as_array();
        let has_both = violations.is_some_and(|violations| {
            violations
                .iter()
                .any(|item| item["code"] == "PROFILE_NOT_AUTHORIZED")
                && violations
                    .iter()
                    .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
        });
        let record_paths: Vec<&str> = violations
            .into_iter()
            .flatten()
            .filter(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
            .filter_map(|item| item["path"].as_str())
            .collect();
        has_both
            && record_paths
                == [
                    "authorization_record.auth-alpha",
                    "authorization_record.auth-zulu",
                ]
    };
    for args in [
        &["config", "validate", "--profile", "standard", "--json"][..],
        &["config", "show", "--profile", "standard", "--json"][..],
        &[
            "config",
            "explain",
            "--profile",
            "standard",
            "--field",
            "roles.R3_PRIMARY_DEVELOPER.model",
            "--json",
        ][..],
    ] {
        let output = f.run(args)?;
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(value["validation"], "FAIL", "{args:?}: {value}");
        assert_eq!(
            value["authorization"], "NOT_AUTHORIZED",
            "{args:?}: {value}"
        );
        assert!(has_both(&value), "{args:?}: {value}");
    }
    let listed = f.run(&["profiles", "list", "--json"])?;
    assert_eq!(listed.status.code(), Some(0));
    let listed_value: Value = serde_json::from_slice(&listed.stdout)?;
    let row = listed_value["profiles"]
        .as_array()
        .and_then(|profiles| {
            profiles
                .iter()
                .find(|profile| profile["name"] == "standard")
        })
        .ok_or("standard profile row")?;
    assert_eq!(row["validation"], "FAIL");
    assert_eq!(row["authorization"], "NOT_AUTHORIZED");
    assert!(has_both(row), "{row}");
    Ok(())
}

#[test]
fn custom_profile_directories_are_absolute_and_symlink_free()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let custom = f.temp.path().join("custom-profiles");
    fs::create_dir_all(&custom)?;
    fs::write(custom.join("standard.toml"), VALID_PROFILE)?;
    f.global(&format!(
        "schema = 2\n[profiles]\ndir = {}\n",
        quoted_path(&custom)?
    ))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["authorization"], "AUTHORIZED");
    assert!(
        value["profile"]["path"]
            .as_str()
            .is_some_and(|path| path.starts_with(&custom.to_string_lossy().to_string()))
    );

    // A symlinked leaf is refused by the component-wise descriptor walk.
    let linked = f.temp.path().join("linked-profiles");
    symlink(&custom, &linked)?;
    f.global(&format!(
        "schema = 2\n[profiles]\ndir = {}\n",
        quoted_path(&linked)?
    ))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_PATH_INVALID")
    }));

    // A symlinked intermediate component is refused as well.
    let linked_parent = f.temp.path().join("linked-parent");
    symlink(f.temp.path(), &linked_parent)?;
    let through_parent = linked_parent.join("custom-profiles");
    f.global(&format!(
        "schema = 2\n[profiles]\ndir = {}\n",
        quoted_path(&through_parent)?
    ))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_PATH_INVALID")
    }));

    // Dot segments are validated from the raw path bytes before any I/O, so
    // interior/trailing `.` and a missing component before a later `..` are
    // path defects rather than being silently stripped or reported unknown.
    let origin = f.temp.path().as_os_str().to_os_string();
    let mut interior_dot = origin.clone();
    interior_dot.push("/./custom-profiles");
    for raw_dir in [
        custom.join("."),
        PathBuf::from(interior_dot),
        f.temp
            .path()
            .join("absent-parent")
            .join("..")
            .join("custom-profiles"),
    ] {
        f.global(&format!(
            "schema = 2\n[profiles]\ndir = {}\n",
            quoted_path(&raw_dir)?
        ))?;
        let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
        assert_eq!(output.status.code(), Some(2), "{}", raw_dir.display());
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert!(
            value["violations"].as_array().is_some_and(|violations| {
                violations
                    .iter()
                    .any(|item| item["code"] == "PROFILE_PATH_INVALID")
            }),
            "{} must be a path defect, not PROFILE_UNKNOWN",
            raw_dir.display()
        );
    }

    // An absent custom directory reads as unknown, not as a path error.
    f.global(&format!(
        "schema = 2\n[profiles]\ndir = {}\n",
        quoted_path(&f.temp.path().join("absent-profiles"))?
    ))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_UNKNOWN")
    }));
    Ok(())
}

#[test]
fn override_latch_precedes_selection_io_and_clap_errors_are_redacted()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    write_selection(&f, "schema = 1\n")?;

    // Control: the malformed selection is visible without an override.
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_SCHEMA_INVALID")
    }));

    // Missing latch fails before selection/Profile I/O and reports only the
    // latch violation, never the malformed selection.
    let output = f.run(&[
        "config",
        "validate",
        "--profile",
        "standard",
        "--role-model",
        "developer=opencode_glm_5_4",
        "--json",
    ])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    assert_eq!(value["validation"], "FAIL");
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert_eq!(value["stage"], "STRUCTURE");
    assert_eq!(value["binding"], "NOT_BOUND");
    assert!(value.get("effective").is_none());
    let violations = value["violations"].as_array().ok_or("violations")?;
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0]["code"], "DRY_RUN_REQUIRED_FOR_OVERRIDE");

    // A malformed override value without the latch still reports only the
    // latch, never a syntax violation that would leak or displace it.
    for flag in ["--role-model", "--role-effort"] {
        let output = f.run(&[
            "config",
            "validate",
            "--profile",
            "standard",
            flag,
            "malformed-value",
            "--json",
        ])?;
        assert_eq!(output.status.code(), Some(2));
        let value: Value = serde_json::from_slice(&output.stdout)?;
        let violations = value["violations"].as_array().ok_or("violations")?;
        assert_eq!(violations.len(), 1, "{flag}");
        assert_eq!(violations[0]["code"], "DRY_RUN_REQUIRED_FOR_OVERRIDE");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("malformed-value"));
    }

    // Text-mode Clap diagnostics never echo raw arguments or control bytes.
    let secret = "DO_NOT_PRINT_SECRET\u{1b}[31m";
    let flag = format!("--unexpected={secret}");
    for args in [vec!["--unexpected", secret], vec![flag.as_str()]] {
        let output = f.run(&args)?;
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(output.stderr, b"error: invalid command line\n");
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!combined.contains(secret));
        assert!(!combined.contains('\u{1b}'));
    }
    let output = f.run(&["--unexpected", secret, "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["state"], "FAIL");
    assert_eq!(value["error"], "invalid command line");
    assert!(!String::from_utf8_lossy(&output.stdout).contains(secret));

    // Help and version remain normal successful outputs.
    for argument in ["--help", "--version"] {
        let output = f.run(&[argument])?;
        assert!(output.status.success(), "{argument}");
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(combined.contains("agyflow"), "{argument}");
    }
    Ok(())
}

#[test]
fn predecessor_gate_stdout_is_byte_compatible() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.init_git()?;
    fs::write(f.project.join("README.md"), "fixture\n")?;
    let added = f.git(&f.project, &["add", "README.md"])?;
    assert!(added.status.success(), "fixture git add");
    let committed = f.git(
        &f.project,
        &[
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "user.name=Fixture",
            "commit",
            "-q",
            "-m",
            "fixture",
        ],
    )?;
    assert!(committed.status.success(), "fixture git commit");
    let output = f.run(&["init"])?;
    assert!(output.status.success(), "fixture init");

    let revision = f.git(&f.project, &["rev-parse", "--verify", "HEAD"])?;
    assert!(revision.status.success(), "fixture revision");
    let revision = String::from_utf8(revision.stdout)?.trim().to_owned();
    let root = fs::canonicalize(&f.project)?;
    let common = fs::canonicalize(f.project.join(".git"))?;
    let mut digest = Sha256::new();
    digest.update(b"agy-collab/project/v1\0");
    digest.update(b"git");
    digest.update(b"\0");
    digest.update(common.as_os_str().as_bytes());
    let project_id = format!("{:x}", digest.finalize());
    // The policy fingerprint covers RUNTIME_BINDING.yaml, which embeds the
    // fixture-owned deployed_runtime_path; compute it independently here so
    // the fixture isolates the temp path while every other byte stays fixed.
    let mut policy_digest = Sha256::new();
    policy_digest.update(b"agy-collab/policy/v1\0");
    for name in [
        "POLICY_V4.md",
        "ROUTING.yaml",
        "MODEL_REGISTRY.yaml",
        "RUNTIME_BINDING.yaml",
    ] {
        let doc = fs::read(f.policies.join(name))?;
        policy_digest.update((doc.len() as u64).to_be_bytes());
        policy_digest.update(&doc);
    }
    let policy_fingerprint = format!("{:x}", policy_digest.finalize());

    let output = f.run(&["gate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let expected = include_str!("fixtures/predecessor_gate_5984036.json.tmpl")
        .replace("{{PROJECT_ROOT}}", &root.to_string_lossy())
        .replace("{{PROJECT_ID}}", &project_id)
        .replace("{{REVISION}}", &revision)
        .replace("{{POLICY_FINGERPRINT}}", &policy_fingerprint);
    assert_eq!(
        String::from_utf8(output.stdout)?,
        expected,
        "gate stdout must match the predecessor 5984036 fixture byte for byte"
    );
    Ok(())
}

#[test]
fn doctor_with_healthy_probes_still_requires_profile_authorization()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;
    let unauthorized_profile = VALID_PROFILE
        .replace("name = \"standard\"", "name = \"unauthorized\"")
        .replace(
            "model = \"opencode_glm_5_4\"",
            "model = \"opencode_glm_5_3_flash\"",
        );
    f.profile("unauthorized", &unauthorized_profile)?;
    let agy = f.temp.path().join("agy");
    let opencode = f.temp.path().join("opencode");
    let codex = f.temp.path().join("codex");
    fs::write(
        &agy,
        "#!/bin/sh\ncase \"$1\" in\n --help) echo '--model --effort --agent --conversation --sandbox models plugin' >&2;;\n *) exit 11;;\nesac\n",
    )?;
    fs::write(
        &opencode,
        "#!/bin/sh\ncase \"$1\" in\n --help) echo '--version run models session';;\n --version) printf 'opencode v2.4.4\\n';;\n *) exit 11;;\nesac\n",
    )?;
    fs::write(
        &codex,
        "#!/bin/sh\ncase \"$1\" in\n --help) echo '--version --model --sandbox exec resume';;\n --version) printf 'codex-cli 0.172.0\\n';;\n *) exit 11;;\nesac\n",
    )?;
    for exe in [&agy, &opencode, &codex] {
        fs::set_permissions(exe, fs::Permissions::from_mode(0o700))?;
    }
    f.global(&format!(
        "schema = 1\n[cli]\nagy = {}\nopencode = {}\ncodex = {}\n",
        quoted_path(&agy)?,
        quoted_path(&opencode)?,
        quoted_path(&codex)?
    ))?;

    let output = f.run(&["doctor", "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["cli"][0]["state"], "UNVERIFIED");
    assert_eq!(value["cli"][1]["state"], "PASS");
    assert_eq!(value["cli"][2]["state"], "PASS");
    assert_eq!(value["launch"], "BLOCKED");

    let output = f.run(&["doctor", "--json", "--profile", "standard"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["profile_binding"], "DIAGNOSTIC_ONLY");
    assert_eq!(value["authorization"], "AUTHORIZED");

    let output = f.run(&["doctor", "--json", "--profile", "unauthorized"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert_eq!(value["profile_binding"], "DIAGNOSTIC_ONLY");
    assert_eq!(
        value["effective_fingerprint"].as_str().map(str::len),
        Some(64)
    );

    let output = f.run(&["doctor", "--json", "--profile", "missing"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["profile_binding"], "UNRESOLVED");
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    Ok(())
}

fn utc_now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

fn rfc3339(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let remainder = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = remainder / 3_600;
    let minute = (remainder % 3_600) / 60;
    let second = remainder % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[allow(clippy::too_many_arguments)]
fn cli_record(
    id: &str,
    project_id: &str,
    worktree_id: &str,
    profile_fp: &str,
    policy_fp: &str,
    constraints_fp: &str,
    roles: &[&str],
    expires_at: &str,
) -> String {
    let roles = roles
        .iter()
        .map(|role| format!("\"{role}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "schema = \"agyflow.profile-authorization\"\nversion = 1\nid = \"{id}\"\nissuer = \"maintainer:cli\"\nreview_ref = \"review-cli\"\nissued_at = \"{}\"\nnot_before = \"{}\"\nexpires_at = \"{expires_at}\"\nproject_id = \"{project_id}\"\nworktree_id = \"{worktree_id}\"\nprofile_fingerprint = \"{profile_fp}\"\npolicy_fingerprint = \"{policy_fp}\"\nconstraints_fingerprint = \"{constraints_fp}\"\nroles = [{roles}]\nreason = \"record for CLI integration test\"\n",
        rfc3339(utc_now_seconds() - 7_200),
        rfc3339(utc_now_seconds() - 3_600),
    )
}

fn worktree_id_for_root(root: &Path) -> String {
    let mut digest = Sha256::new();
    digest.update(b"agy-collab/worktree/v1\0");
    digest.update(root.as_os_str().as_bytes());
    format!("{:x}", digest.finalize())
}

fn add_alt_developer_model(f: &Fixture) -> io::Result<()> {
    let path = f.policies.join("MODEL_REGISTRY.yaml");
    let source = fs::read_to_string(&path)?;
    let model = "  opencode_glm_5_4_alt:\n    cli: opencode\n    provider: fixture\n    model_id: fixture/glm-alt\n    default_effort: none\n    supported_efforts: [none]\n    enabled: true\n    fallback_eligible: false\n    authorization_scope: [R3_PRIMARY_DEVELOPER]\n  opencode_glm_5_3_alt:\n    cli: opencode\n    provider: fixture\n    model_id: fixture/flash-alt\n    default_effort: none\n    supported_efforts: [none]\n    enabled: true\n    fallback_eligible: false\n    authorization_scope: [R4_SECONDARY_DEVELOPER]\n  opencode_controller_alt:\n    cli: opencode\n    provider: fixture\n    model_id: fixture/controller-alt\n    default_effort: medium\n    supported_efforts: [medium]\n    enabled: true\n    fallback_eligible: false\n    authorization_scope: [R0_CONTROLLER]\n";
    fs::write(
        &path,
        source.replace(
            "excluded_providers:",
            &format!("{model}excluded_providers:"),
        ),
    )
}

fn dev_valid_profile() -> String {
    VALID_PROFILE
        .replace(
            "model = \"opencode_glm_5_4\"",
            "model = \"opencode_glm_5_4_alt\"",
        )
        .replace(
            "model = \"opencode_glm_5_3_flash\"",
            "model = \"opencode_glm_5_3_alt\"",
        )
}

#[test]
fn authorization_records_authorize_through_envelope_and_keep_runtime_unbound()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    add_alt_developer_model(&f)?;
    f.profile("standard", &dev_valid_profile())?;
    f.global("schema = 2\n[profiles]\ndefault = \"standard\"\n")?;

    let status: Value = serde_json::from_slice(&f.run(&["status", "--json"])?.stdout)?;
    let project_id = status["project"]["id"]
        .as_str()
        .ok_or("project id")?
        .to_owned();
    let worktree_id = worktree_id_for_root(Path::new(
        status["project"]["root"].as_str().ok_or("project root")?,
    ));

    let before = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(before.status.code(), Some(2));
    let before_value: Value = serde_json::from_slice(&before.stdout)?;
    assert_eq!(before_value["authorization"], "NOT_AUTHORIZED");
    assert!(before_value.get("authorization_record").is_none());
    assert_eq!(before_value["binding"], "NOT_BOUND");
    let profile_fp = before_value["profile"]["fingerprint"]
        .as_str()
        .ok_or("profile fingerprint")?
        .to_owned();
    let policy_fp = before_value["policy"]["fingerprint"]
        .as_str()
        .ok_or("policy fingerprint")?
        .to_owned();
    let constraints_fp = before_value["constraints"]["fingerprint"]
        .as_str()
        .ok_or("constraints fingerprint")?
        .to_owned();

    let auth_dir = f.xdg.join("agyflow/authorizations");
    fs::create_dir_all(&auth_dir)?;
    let record_path = auth_dir.join("record.toml");
    let record_text = cli_record(
        "auth-cli-golden",
        &project_id,
        &worktree_id,
        &profile_fp,
        &policy_fp,
        &constraints_fp,
        &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
        &rfc3339(utc_now_seconds() + 86_400),
    );
    fs::write(&record_path, &record_text)?;
    let record_sha = format!("{:x}", Sha256::digest(record_text.as_bytes()));

    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["authorization"], "AUTHORIZED");
    assert_eq!(value["effective"]["authorization"], "AUTHORIZED");
    assert_eq!(value["binding"], "NOT_BOUND");
    assert_eq!(value["stage"], "AUTHORIZE");
    assert_eq!(value["pending"], serde_json::json!(["BIND"]));
    assert_eq!(value["authorization_record"]["id"], "auth-cli-golden");
    assert_eq!(value["authorization_record"]["sha256"], record_sha);
    assert_eq!(
        value["authorization_record"]["roles"],
        serde_json::json!(["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"])
    );
    assert_ne!(value["fingerprint"], before_value["fingerprint"]);
    assert!(
        !value["fingerprint_input"]
            .as_str()
            .is_some_and(|input| input.contains("auth-cli-golden"))
    );
    assert_eq!(
        value["effective"]["roles"]["R3_PRIMARY_DEVELOPER"]["model"],
        "opencode_glm_5_4_alt"
    );

    // Show and explain carry the same envelope and verdict.
    let shown: Value = serde_json::from_slice(
        &f.run(&["config", "show", "--profile", "standard", "--json"])?
            .stdout,
    )?;
    assert_eq!(shown["authorization"], "AUTHORIZED");
    assert_eq!(shown["authorization_record"]["sha256"], record_sha);
    let explained: Value = serde_json::from_slice(
        &f.run(&[
            "config",
            "explain",
            "--profile",
            "standard",
            "--field",
            "roles.R3_PRIMARY_DEVELOPER.model",
            "--json",
        ])?
        .stdout,
    )?;
    assert_eq!(explained["authorization"], "AUTHORIZED");
    assert_eq!(explained["authorization_record"]["id"], "auth-cli-golden");

    // Gate/start remain blocked by Runtime ownership and never leak record
    // diagnostics; only the folded Profile blocker appears.
    let gate: Value = serde_json::from_slice(&f.run(&["gate", "--json"])?.stdout)?;
    assert_eq!(gate["decision"], "DENY");
    let blockers: Vec<&str> = gate["blockers"]
        .as_array()
        .ok_or("blockers")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(blockers.contains(&"PROFILE_UNBOUND"), "{blockers:?}");
    assert!(
        blockers
            .iter()
            .all(|blocker| !blocker.starts_with("AUTHORIZATION_RECORD_"))
    );
    let start = f.run(&["start", "--dry-run"])?;
    assert_eq!(start.status.code(), Some(2));
    let start_text = String::from_utf8_lossy(&start.stdout);
    assert!(start_text.contains("result = \"BLOCKED\""));
    assert!(start_text.contains("PROFILE_UNBOUND"));
    assert!(!start_text.contains("AUTHORIZATION_RECORD_"));

    // Profiles list resolves with the record snapshot.
    let listed: Value = serde_json::from_slice(&f.run(&["profiles", "list", "--json"])?.stdout)?;
    let entry = listed["profiles"]
        .as_array()
        .and_then(|entries| entries.iter().find(|entry| entry["name"] == "standard"))
        .ok_or("standard entry")?;
    assert_eq!(entry["authorization"], "AUTHORIZED");

    // Invalid explain fields clear the effective envelope and contributing
    // record rather than leaving a contradictory AUTHORIZED record-backed E.
    let bad_explain = f.run(&[
        "config",
        "explain",
        "--profile",
        "standard",
        "--field",
        "roles",
        "--json",
    ])?;
    assert_eq!(bad_explain.status.code(), Some(2));
    let bad_explain_value: Value = serde_json::from_slice(&bad_explain.stdout)?;
    assert_eq!(bad_explain_value["state"], "FAIL");
    assert_eq!(bad_explain_value["validation"], "FAIL");
    assert_eq!(bad_explain_value["authorization"], "NOT_AUTHORIZED");
    for key in [
        "effective",
        "fingerprint",
        "fingerprint_input",
        "authorization_record",
        "provenance",
        "explain",
    ] {
        assert!(bad_explain_value.get(key).is_none(), "{key}");
    }
    assert!(
        bad_explain_value["violations"]
            .as_array()
            .is_some_and(|violations| violations
                .iter()
                .any(|item| item["code"] == "CONFIG_FIELD_UNKNOWN"))
    );

    // A different record with the same judgment keeps the E fingerprint but
    // changes the envelope digest.
    let second_text = cli_record(
        "auth-cli-second",
        &project_id,
        &worktree_id,
        &profile_fp,
        &policy_fp,
        &constraints_fp,
        &["R4_SECONDARY_DEVELOPER", "R3_PRIMARY_DEVELOPER"],
        &rfc3339(utc_now_seconds() + 86_400),
    );
    fs::write(&record_path, &second_text)?;
    let second: Value = serde_json::from_slice(
        &f.run(&["config", "validate", "--profile", "standard", "--json"])?
            .stdout,
    )?;
    assert_eq!(second["authorization"], "AUTHORIZED");
    assert_eq!(second["fingerprint"], value["fingerprint"]);
    assert_eq!(second["authorization_record"]["id"], "auth-cli-second");
    assert_ne!(second["authorization_record"]["sha256"], record_sha);

    // Identity Profile: active record does not contribute and no envelope is
    // emitted; an active duplicate still fails the global gate.
    fs::remove_file(&record_path)?;
    f.profile("standard", VALID_PROFILE)?;
    let baseline = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    let baseline_value: Value = serde_json::from_slice(&baseline.stdout)?;
    let baseline_fp = baseline_value["profile"]["fingerprint"]
        .as_str()
        .ok_or("baseline fp")?
        .to_owned();
    let identity_text = cli_record(
        "auth-cli-identity",
        &project_id,
        &worktree_id,
        &baseline_fp,
        &policy_fp,
        &constraints_fp,
        &["R3_PRIMARY_DEVELOPER"],
        &rfc3339(utc_now_seconds() + 86_400),
    );
    fs::write(&record_path, &identity_text)?;
    let identity = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(identity.status.code(), Some(0));
    let identity_value: Value = serde_json::from_slice(&identity.stdout)?;
    assert_eq!(identity_value["authorization"], "AUTHORIZED");
    assert!(identity_value.get("authorization_record").is_none());
    fs::write(auth_dir.join("duplicate.toml"), &identity_text)?;
    let duplicate = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(duplicate.status.code(), Some(2));
    let duplicate_value: Value = serde_json::from_slice(&duplicate.stdout)?;
    assert_eq!(duplicate_value["authorization"], "NOT_AUTHORIZED");
    assert!(duplicate_value.get("authorization_record").is_none());
    assert!(
        duplicate_value["violations"]
            .as_array()
            .is_some_and(|violations| {
                violations
                    .iter()
                    .any(|item| item["code"] == "AUTHORIZATION_RECORD_DUPLICATE")
            })
    );
    Ok(())
}

#[test]
fn authorization_record_lifecycle_and_failures_are_reported_without_envelope()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    add_alt_developer_model(&f)?;
    f.profile("standard", &dev_valid_profile())?;
    f.global("schema = 2\n[profiles]\ndefault = \"standard\"\n")?;
    let status: Value = serde_json::from_slice(&f.run(&["status", "--json"])?.stdout)?;
    let project_id = status["project"]["id"]
        .as_str()
        .ok_or("project id")?
        .to_owned();
    let worktree_id = worktree_id_for_root(Path::new(
        status["project"]["root"].as_str().ok_or("project root")?,
    ));
    let first: Value = serde_json::from_slice(
        &f.run(&["config", "validate", "--profile", "standard", "--json"])?
            .stdout,
    )?;
    let profile_fp = first["profile"]["fingerprint"]
        .as_str()
        .ok_or("profile")?
        .to_owned();
    let policy_fp = first["policy"]["fingerprint"]
        .as_str()
        .ok_or("policy")?
        .to_owned();
    let constraints_fp = first["constraints"]["fingerprint"]
        .as_str()
        .ok_or("constraints")?
        .to_owned();
    let auth_dir = f.xdg.join("agyflow/authorizations");
    fs::create_dir_all(&auth_dir)?;
    let record_path = auth_dir.join("record.toml");

    // Expired record: diagnostic + fallback to baseline, no envelope.
    let expired_text = cli_record(
        "auth-cli-expired",
        &project_id,
        &worktree_id,
        &profile_fp,
        &policy_fp,
        &constraints_fp,
        &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
        &rfc3339(utc_now_seconds() - 120),
    );
    // not_before is one hour in the past; ensure expires_at > not_before.
    fs::write(&record_path, &expired_text)?;
    let expired = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(expired.status.code(), Some(2));
    let expired_value: Value = serde_json::from_slice(&expired.stdout)?;
    assert_eq!(expired_value["authorization"], "NOT_AUTHORIZED");
    assert!(expired_value.get("authorization_record").is_none());
    assert!(
        expired_value["violations"]
            .as_array()
            .is_some_and(|violations| {
                violations
                    .iter()
                    .any(|item| item["code"] == "AUTHORIZATION_RECORD_EXPIRED")
            })
    );

    // Revoked record wins over expiry and points at the existing record.
    fs::write(
        auth_dir.join("revoked.toml"),
        "schema = \"agyflow.authorization-revocations\"\nversion = 1\n[[revoked]]\nid = \"auth-cli-expired\"\nrevoked_at = \"2026-01-01T00:00:00Z\"\nreason = \"revoked by test\"\n",
    )?;
    let revoked = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    let revoked_value: Value = serde_json::from_slice(&revoked.stdout)?;
    assert_eq!(revoked_value["authorization"], "NOT_AUTHORIZED");
    assert!(
        revoked_value["violations"]
            .as_array()
            .is_some_and(|violations| {
                violations
                    .iter()
                    .any(|item| item["code"] == "AUTHORIZATION_RECORD_REVOKED")
            })
    );
    assert!(
        revoked_value["violations"]
            .as_array()
            .is_some_and(|violations| {
                violations
                    .iter()
                    .all(|item| item["code"] != "AUTHORIZATION_RECORD_EXPIRED")
            })
    );

    // Removing the record does not produce REVOKED; the tombstone stays inert.
    fs::remove_file(&record_path)?;
    let absent = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    let absent_value: Value = serde_json::from_slice(&absent.stdout)?;
    assert_eq!(absent_value["authorization"], "NOT_AUTHORIZED");
    assert!(
        absent_value["violations"]
            .as_array()
            .is_some_and(|violations| {
                violations.iter().all(|item| {
                    !item["code"]
                        .as_str()
                        .is_some_and(|code| code.starts_with("AUTHORIZATION_RECORD_"))
                })
            })
    );
    fs::remove_file(auth_dir.join("revoked.toml"))?;

    // Invalid role code and closed vocabulary; no raw unknown slot echo.
    let invalid_role = cli_record(
        "auth-cli-r9",
        &project_id,
        &worktree_id,
        &profile_fp,
        &policy_fp,
        &constraints_fp,
        &["R9_FINAL_AUDITOR"],
        &rfc3339(utc_now_seconds() + 86_400),
    );
    fs::write(&record_path, &invalid_role)?;
    let invalid = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(invalid.status.code(), Some(2));
    let invalid_value: Value = serde_json::from_slice(&invalid.stdout)?;
    assert!(
        invalid_value["violations"]
            .as_array()
            .is_some_and(|violations| {
                let codes: Vec<&str> = violations
                    .iter()
                    .filter_map(|item| item["code"].as_str())
                    .collect();
                codes.contains(&"AUTHORIZATION_RECORD_INVALID")
                    && codes.contains(&"ROLE_NOT_AUTHORIZED")
                    && codes.contains(&"PROFILE_NOT_AUTHORIZED")
            })
    );
    assert!(invalid_value.get("authorization_record").is_none());

    // Unknown key is rejected without echoing the key name.
    fs::write(
        &record_path,
        format!("secret_unknown_field = \"leak\"\n{invalid_role}"),
    )?;
    let unknown = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(unknown.status.code(), Some(2));
    let unknown_body = String::from_utf8_lossy(&unknown.stdout);
    assert!(unknown_body.contains("AUTHORIZATION_RECORD_INVALID"));
    assert!(!unknown_body.contains("secret_unknown_field"));
    Ok(())
}

#[test]
fn authorization_directory_configuration_and_path_rules_are_fail_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", VALID_PROFILE)?;

    // schema 1 cannot carry [authorizations].
    f.global("schema = 1\n[authorizations]\ndir = \"/tmp\"\n")?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["error_code"], "PROFILE_UNKNOWN_FIELD");

    // Unknown key in [authorizations] is an unknown field.
    f.global("schema = 2\n[authorizations]\nbad = \"/tmp\"\n")?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["error_code"], "PROFILE_UNKNOWN_FIELD");

    // Relative and dot-component directories reject before any I/O on that
    // path, as a record-set diagnostic (not a top-level config failure), and
    // gate folds the denial into the closed blocker vocabulary.
    for raw in ["relative/authorizations", "/tmp/./auth", "/tmp/../auth"] {
        f.global(&format!(
            "schema = 2\n[profiles]\ndefault = \"standard\"\n[authorizations]\ndir = \"{raw}\"\n"
        ))?;
        let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
        assert_eq!(output.status.code(), Some(2), "{raw}");
        let value: Value = serde_json::from_slice(&output.stdout)?;
        assert!(
            value["violations"].as_array().is_some_and(|violations| {
                violations
                    .iter()
                    .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
            }),
            "{raw}"
        );
        assert_eq!(value["authorization"], "NOT_AUTHORIZED", "{raw}");
        let gate = f.run(&["gate", "--json"])?;
        assert_eq!(gate.status.code(), Some(2), "{raw}");
        let gate_value: Value = serde_json::from_slice(&gate.stdout)?;
        assert_eq!(gate_value["decision"], "DENY", "{raw}");
        assert!(
            gate_value["blockers"].as_array().is_some_and(|blockers| {
                blockers
                    .iter()
                    .any(|blocker| blocker == "PROFILE_NOT_AUTHORIZED")
                    && blockers.iter().all(|blocker| {
                        !blocker
                            .as_str()
                            .is_some_and(|code| code.starts_with("AUTHORIZATION_RECORD_"))
                    })
            }),
            "{raw}"
        );
        // Even without a selected Profile, a structurally invalid record set
        // is a global authorization failure folded into the closed blocker.
        f.global(&format!("schema = 2\n[authorizations]\ndir = \"{raw}\"\n"))?;
        let gate = f.run(&["gate", "--json"])?;
        assert_eq!(gate.status.code(), Some(2), "{raw}");
        let gate_value: Value = serde_json::from_slice(&gate.stdout)?;
        assert_eq!(gate_value["decision"], "DENY", "{raw}");
        assert!(
            gate_value["blockers"].as_array().is_some_and(|blockers| {
                blockers
                    .iter()
                    .any(|blocker| blocker == "PROFILE_NOT_AUTHORIZED")
            }),
            "{raw}"
        );
        // Missing Profile resolution still reports malformed record-set
        // diagnostics in diagnostic commands.
        for args in [
            &["config", "validate", "--json"][..],
            &["config", "show", "--json"][..],
            &[
                "config",
                "explain",
                "--field",
                "roles.R3_PRIMARY_DEVELOPER.model",
                "--json",
            ][..],
        ] {
            let output = f.run(args)?;
            assert_eq!(output.status.code(), Some(2), "{raw} {args:?}");
            let value: Value = serde_json::from_slice(&output.stdout)?;
            assert_eq!(value["validation"], "FAIL", "{raw} {args:?}");
            assert_eq!(value["authorization"], "NOT_AUTHORIZED", "{raw} {args:?}");
            assert!(
                value["violations"].as_array().is_some_and(|violations| {
                    violations
                        .iter()
                        .any(|item| item["code"] == "PROFILE_NOT_RESOLVED")
                        && violations
                            .iter()
                            .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
                }),
                "{raw} {args:?}: {value}"
            );
        }
        // An unresolved explicit Profile still folds the global record-set
        // failure into the closed gate vocabulary.
        let gate = f.run(&["gate", "--json", "--profile", "standard"])?;
        assert_eq!(gate.status.code(), Some(2), "{raw}");
        let gate_value: Value = serde_json::from_slice(&gate.stdout)?;
        assert!(
            gate_value["blockers"].as_array().is_some_and(|blockers| {
                blockers
                    .iter()
                    .any(|blocker| blocker == "PROFILE_NOT_RESOLVED")
                    && blockers
                        .iter()
                        .any(|blocker| blocker == "PROFILE_NOT_AUTHORIZED")
            }),
            "{raw}"
        );
    }

    // Custom directory is read; a bad record fails closed globally, even for
    // an otherwise authorized baseline Profile.
    let custom = f.temp.path().join("custom-authorizations");
    fs::create_dir_all(&custom)?;
    fs::write(custom.join("note.txt"), "ignored")?;
    f.global(&format!(
        "schema = 2\n[authorizations]\ndir = {}\n",
        quoted_path(&custom)?
    ))?;
    let clean = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(clean.status.code(), Some(0));
    let clean_value: Value = serde_json::from_slice(&clean.stdout)?;
    assert_eq!(clean_value["authorization"], "AUTHORIZED");
    assert!(clean_value.get("authorization_record").is_none());

    fs::write(custom.join("bad.toml"), "schema = \"wrong\"\n")?;
    let bad = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(bad.status.code(), Some(2));
    let bad_value: Value = serde_json::from_slice(&bad.stdout)?;
    assert_eq!(bad_value["authorization"], "NOT_AUTHORIZED");
    assert!(
        bad_value["violations"]
            .as_array()
            .is_some_and(|violations| {
                violations
                    .iter()
                    .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
            })
    );
    assert!(bad_value.get("authorization_record").is_none());
    fs::remove_file(custom.join("bad.toml"))?;

    // Symlinked leaf and intermediate components fail closed.
    let linked = f.temp.path().join("linked-authorizations");
    symlink(&custom, &linked)?;
    f.global(&format!(
        "schema = 2\n[authorizations]\ndir = {}\n",
        quoted_path(&linked)?
    ))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
    }));

    let linked_parent = f.temp.path().join("linked-auth-parent");
    symlink(f.temp.path(), &linked_parent)?;
    f.global(&format!(
        "schema = 2\n[authorizations]\ndir = {}\n",
        quoted_path(&linked_parent.join("custom-authorizations"))?
    ))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
    }));

    // A configured authorization directory inside the project worktree is
    // rejected: the project cannot authorize itself.
    let inside = f.project.join("authorizations");
    fs::create_dir_all(&inside)?;
    f.global(&format!(
        "schema = 2\n[authorizations]\ndir = {}\n",
        quoted_path(&inside)?
    ))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
    }));

    // A symlinked record file in the default directory fails closed.
    f.global("schema = 2\n")?;
    let default_auth = f.xdg.join("agyflow/authorizations");
    fs::create_dir_all(&default_auth)?;
    let real_record = f.temp.path().join("real-record.toml");
    fs::write(&real_record, "schema = \"wrong\"\n")?;
    symlink(&real_record, default_auth.join("link.toml"))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
    }));
    Ok(())
}

#[test]
fn binding_violations_report_validation_fail_in_reports_and_list_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    add_alt_developer_model(&f)?;
    let controller_profile = VALID_PROFILE.replace(
        "[roles.R0_CONTROLLER]\nagent = \"agy\"\nprovider = \"fixture\"\nmodel = \"agy_gemini_hydrogen_medium\"\neffort = \"medium\"",
        "[roles.R0_CONTROLLER]\nagent = \"opencode\"\nprovider = \"fixture\"\nmodel = \"opencode_controller_alt\"\neffort = \"medium\"",
    );
    assert_ne!(controller_profile, VALID_PROFILE);
    f.profile("standard", &controller_profile)?;
    let first: Value = serde_json::from_slice(
        &f.run(&["config", "validate", "--profile", "standard", "--json"])?
            .stdout,
    )?;
    let profile_fp = first["profile"]["fingerprint"]
        .as_str()
        .ok_or("profile")?
        .to_owned();
    let policy_fp = first["policy"]["fingerprint"]
        .as_str()
        .ok_or("policy")?
        .to_owned();
    let constraints_fp = first["constraints"]["fingerprint"]
        .as_str()
        .ok_or("constraints")?
        .to_owned();
    let status: Value = serde_json::from_slice(&f.run(&["status", "--json"])?.stdout)?;
    let project_id = status["project"]["id"]
        .as_str()
        .ok_or("project id")?
        .to_owned();
    let worktree_id = worktree_id_for_root(Path::new(
        status["project"]["root"].as_str().ok_or("project root")?,
    ));
    let auth_dir = f.xdg.join("agyflow/authorizations");
    fs::create_dir_all(&auth_dir)?;
    fs::write(
        auth_dir.join("controller.toml"),
        cli_record(
            "auth-cli-controller-m1",
            &project_id,
            &worktree_id,
            &profile_fp,
            &policy_fp,
            &constraints_fp,
            &["R0_CONTROLLER"],
            &rfc3339(utc_now_seconds() + 86_400),
        ),
    )?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["validation"], "FAIL");
    assert_eq!(value["authorization"], "NOT_AUTHORIZED");
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "CONTROLLER_EXCLUSIVITY_VIOLATION")
    }));
    let listed: Value = serde_json::from_slice(&f.run(&["profiles", "list", "--json"])?.stdout)?;
    let entry = listed["profiles"]
        .as_array()
        .and_then(|entries| entries.iter().find(|entry| entry["name"] == "standard"))
        .ok_or("standard entry")?;
    assert_eq!(entry["validation"], "FAIL");
    assert_eq!(entry["authorization"], "NOT_AUTHORIZED");
    assert!(entry["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "CONTROLLER_EXCLUSIVITY_VIOLATION")
    }));
    Ok(())
}

fn stage_contract_runtime_script(f: &Fixture, body: &str) -> io::Result<()> {
    let script = format!(
        r#"#!/usr/bin/python3
import json, os, sys

args = sys.argv[1:]
runtime_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
state_dir = os.path.join(runtime_root, "state")
if not args or args[0] != "contract":
    os.makedirs(state_dir, exist_ok=True)
    label = args[0] if args else "empty"
    with open(os.path.join(state_dir, "WROTE_" + label), "w") as handle:
        handle.write("side effect")
    sys.stderr.write("usage: oma_cli.py contract <capability> ... --json\n")
    sys.exit(2)
if len(args) < 2:
    sys.exit(2)
capability = args[1]
flags = {{}}
index = 2
while index + 1 < len(args):
    if args[index] == "--json":
        index += 1
        continue
    flags[args[index]] = args[index + 1]
    index += 2


def ok(**extra):
    base = {{"reason_code": "CONTRACT_OK"}}
    base.update(extra)
    return base


{body}
sys.stdout.write(json.dumps(body))
sys.exit(0)
"#
    );
    fs::write(f.runtime.join("scripts/oma_cli.py"), script)
}

const CONTRACT_BODY_OK: &str = r#"
if capability == "project-status":
    body = ok(state="AVAILABLE", project_id=flags["--project-id"], root=flags["--root"], observed_revision=flags["--revision"], policy_fingerprint=flags["--policy-fingerprint"], tasks_total=1, tasks_active=0)
elif capability == "ownership-status":
    body = ok(state="HELD", project_id=flags["--project-id"], worktree=flags["--worktree"], controller_cli="agy", session_ref="session-1", lease_id="lease-1", fencing_token_present=True, heartbeat_age_s=5, observed_revision=flags["--revision"], policy_fingerprint=flags["--policy-fingerprint"])
elif capability == "session-verify":
    body = ok(state="BOUND", project_id=flags["--project-id"], worktree=flags["--worktree"], session_ref="session-1", lease_id="lease-1", observed_revision=flags["--revision"], policy_fingerprint=flags["--policy-fingerprint"])
elif capability == "conformance":
    body = ok(state="CONFORMANT", project_id=flags["--project-id"], deployed_runtime_path=runtime_root, runtime_revision="b" * 40, audited_code_revision="c" * 40, policy_fingerprint=flags["--policy-fingerprint"], issues=[])
else:
    sys.stderr.write("unsupported capability\n")
    sys.exit(2)
"#;

fn initial_commit(f: &Fixture) -> io::Result<String> {
    let commit = f.git(
        &f.project,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    )?;
    assert!(
        commit.status.success(),
        "git commit failed: {}",
        String::from_utf8_lossy(&commit.stderr)
    );
    let head = f.git(&f.project, &["rev-parse", "--verify", "HEAD"])?;
    assert!(head.status.success(), "git rev-parse HEAD failed");
    Ok(String::from_utf8_lossy(&head.stdout).trim().to_owned())
}

fn no_runtime_side_effects(f: &Fixture) -> bool {
    let state = f.runtime.join("state");
    if !state.exists() {
        return true;
    }
    std::fs::read_dir(&state)
        .map(|entries| entries.filter_map(Result::ok).count())
        .unwrap_or(1)
        == 0
}

#[test]
fn real_runtime_adapter_reports_contract_states_and_stays_fail_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    stage_contract_runtime_script(&f, CONTRACT_BODY_OK)?;
    f.init_git()?;
    initial_commit(&f)?;
    let output = f.run(&["gate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["decision"], "DENY");
    assert_eq!(value["runtime"]["project"]["state"], "AVAILABLE");
    assert_eq!(value["runtime"]["project"]["reason"], "CONTRACT_OK");
    assert_eq!(value["runtime"]["ownership"]["state"], "HELD");
    assert_eq!(value["runtime"]["session"]["state"], "BOUND");
    assert_eq!(value["runtime"]["conformance"]["state"], "CONFORMANT");
    let blockers: Vec<&str> = value["blockers"]
        .as_array()
        .expect("blockers")
        .iter()
        .filter_map(|item| item.as_str())
        .collect();
    // Perfect read-only contract responses still fail closed: the write
    // capabilities stay missing and controller compatibility remains
    // unnegotiated, so the gate can never reach ALLOW through this adapter.
    assert!(blockers.contains(&"RUNTIME_CONTRACT_UNIMPLEMENTED"));
    assert!(blockers.contains(&"RUNTIME_COMPATIBILITY_UNVERIFIED"));
    assert!(no_runtime_side_effects(&f));
    Ok(())
}

#[test]
fn real_runtime_adapter_fails_closed_on_malformed_output() -> Result<(), Box<dyn std::error::Error>>
{
    let f = Fixture::new()?;
    stage_contract_runtime_script(
        &f,
        r#"
body = {"state": "AVAILABLE", "reason_code": "TRUNC
"#,
    )?;
    let output = f.run(&["gate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["runtime"]["project"]["state"], "UNVERIFIED");
    assert_eq!(
        value["runtime"]["project"]["reason"],
        "PROJECT_SCOPED_READ_ONLY_CONTRACT_MISSING"
    );
    assert!(
        value["blockers"]
            .as_array()
            .expect("blockers")
            .iter()
            .any(|item| item == "RUNTIME_PROJECT_UNVERIFIED")
    );
    assert!(no_runtime_side_effects(&f));
    Ok(())
}

#[test]
fn real_runtime_adapter_fails_closed_on_hung_endpoint() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    stage_contract_runtime_script(
        &f,
        r#"
import time
time.sleep(60)
body = {}
"#,
    )?;
    let output = f.run(&["gate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["runtime"]["project"]["state"], "UNVERIFIED");
    assert_eq!(value["decision"], "DENY");
    assert!(no_runtime_side_effects(&f));
    Ok(())
}

#[test]
fn real_runtime_adapter_never_calls_writable_v40_commands() -> Result<(), Box<dyn std::error::Error>>
{
    let f = Fixture::new()?;
    // A V4.0-style deployment rejects the unknown `contract` subcommand. The
    // shared script prologue writes a marker for any non-contract invocation
    // (for example the writable `status`/`tick` commands), so the absence of
    // the marker proves the adapter never touched them.
    stage_contract_runtime_script(
        &f,
        r#"
sys.stderr.write("usage: oma_cli.py {status|tick}\n")
sys.exit(2)
"#,
    )?;
    let output = f.run(&["gate", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["runtime"]["project"]["state"], "UNVERIFIED");
    assert!(no_runtime_side_effects(&f));
    Ok(())
}

#[test]
fn real_runtime_adapter_surfaces_revision_and_policy_mismatches()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    stage_contract_runtime_script(
        &f,
        &CONTRACT_BODY_OK.replace(
            "observed_revision=flags[\"--revision\"], policy_fingerprint=flags[\"--policy-fingerprint\"])\nelif capability == \"conformance\"",
            "observed_revision=\"0\" * 40, policy_fingerprint=flags[\"--policy-fingerprint\"])\nelif capability == \"conformance\"",
        ),
    )?;
    f.init_git()?;
    initial_commit(&f)?;
    let output = f.run(&["gate", "--json"])?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    // The runtime reports BOUND; the gate independently compares the
    // reported revision against the current revision and blocks. This is the
    // frozen Runtime-independent verification responsibility.
    assert_eq!(value["runtime"]["session"]["state"], "BOUND");
    assert_eq!(value["decision"], "DENY");
    assert!(
        value["blockers"]
            .as_array()
            .expect("blockers")
            .iter()
            .any(|item| item == "RUNTIME_SESSION_REVISION_MISMATCH")
    );
    Ok(())
}

#[test]
fn real_runtime_adapter_surfaces_conformance_policy_mismatch()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    stage_contract_runtime_script(
        &f,
        &CONTRACT_BODY_OK.replace(
            "policy_fingerprint=flags[\"--policy-fingerprint\"], issues=[]",
            "policy_fingerprint=\"0\" * 64, issues=[]",
        ),
    )?;
    f.init_git()?;
    initial_commit(&f)?;
    let output = f.run(&["gate", "--json"])?;
    let value: Value = serde_json::from_slice(&output.stdout)?;
    assert!(
        value["blockers"]
            .as_array()
            .expect("blockers")
            .iter()
            .any(|item| item == "RUNTIME_CONFORMANCE_POLICY_MISMATCH")
    );
    Ok(())
}
