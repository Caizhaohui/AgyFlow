#![cfg(windows)]
//! Native Windows smoke tests (Batch W / W6).
//!
//! Cross-compilation only proves these compile; runtime acceptance requires
//! running `scripts/verify.ps1` on a real Windows host
//! (`WINDOWS_NATIVE_ACCEPTANCE_PENDING` until then).

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{Arc, Barrier},
    thread,
};

const PROFILE: &str = r#"
schema = "agyflow.profile"
version = 1
name = "standard"
description = "windows smoke fixture"

[defaults]
timeout_s = 1800
max_attempts = 4
max_repair_rounds = 3
concurrency = 1

[roles.R0_CONTROLLER]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_hydrogen_medium"
effort = "medium"
required_capabilities = ["model_call", "read_only"]

[roles.R2_ARCHITECT]
agent = "codex"
provider = "chatgpt-plus"
model = "codex_gpt_6_2_astra"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[roles.R3_PRIMARY_DEVELOPER]
agent = "opencode"
provider = "zhipuai-coding-plan"
model = "opencode_glm_5_4"
required_capabilities = ["model_call", "worktree_write"]

[roles.R4_SECONDARY_DEVELOPER]
agent = "opencode"
provider = "zhipuai-coding-plan"
model = "opencode_glm_5_3_flash"
required_capabilities = ["model_call", "worktree_write"]

[roles.R7_SCIENTIFIC_ANALYST]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_neon_high"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[roles.R8_INDEPENDENT_REVIEWER]
agent = "codex"
provider = "chatgpt-plus"
model = "codex_gpt_6_2_sol"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]
"#;

struct Fixture {
    temp: tempfile::TempDir,
    home: PathBuf,
    xdg: PathBuf,
    project: PathBuf,
}

impl Fixture {
    fn new() -> io::Result<Self> {
        let temp = tempfile::tempdir()?;
        let home = temp.path().join("home");
        let xdg = temp.path().join("xdg");
        let project = temp.path().join("project");
        fs::create_dir_all(home.join(".config/ai-collaboration-v4"))?;
        fs::create_dir_all(xdg.join("agyflow/profiles"))?;
        fs::create_dir_all(&project)?;
        fs::create_dir_all(temp.path().join("local"))?;
        fs::create_dir_all(temp.path().join("tmp"))?;
        Ok(Self {
            temp,
            home,
            xdg,
            project,
        })
    }

    fn profile(&self, name: &str, text: &str) -> io::Result<()> {
        fs::write(
            self.xdg
                .join("agyflow/profiles")
                .join(format!("{name}.toml")),
            text,
        )
    }

    fn global(&self, text: &str) -> io::Result<()> {
        fs::write(self.xdg.join("agyflow/config.toml"), text)
    }

    fn run(&self, args: &[&str]) -> io::Result<Output> {
        self.run_in(&self.project, args)
    }

    fn run_in(&self, cwd: &Path, args: &[&str]) -> io::Result<Output> {
        Command::new(env!("CARGO_BIN_EXE_agyflow"))
            .env_clear()
            .env(
                "PATH",
                "C:\\Program Files\\Git\\cmd;C:\\Program Files\\Git\\bin;C:\\Windows\\System32;C:\\Windows",
            )
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("XDG_CONFIG_HOME", &self.xdg)
            .env("APPDATA", &self.xdg)
            .env("LOCALAPPDATA", self.temp.path().join("local"))
            .env("TEMP", self.temp.path().join("tmp"))
            .env("TMP", self.temp.path().join("tmp"))
            .env("GIT_CONFIG_GLOBAL", "NUL")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("AGYFLOW_TEST_ISOLATE_GIT_CONFIG", "1")
            .current_dir(cwd)
            .args(args)
            .output()
    }
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("invalid json: {}", String::from_utf8_lossy(&output.stdout)))
}

#[test]
fn windows_status_init_and_idempotent_metadata() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let status = f.run(&["status", "--json"])?;
    assert_eq!(status.status.code(), Some(0));
    let value = json(&status);
    assert_eq!(value["project"]["initialized"], false);
    assert!(
        value["project"]["root"]
            .as_str()
            .is_some_and(|root| Path::new(root).is_absolute())
    );

    let init = f.run(&["init"])?;
    assert_eq!(init.status.code(), Some(0));
    let metadata = f.project.join(".agyflow/project.toml");
    assert!(metadata.is_file(), "metadata file created under .agyflow");
    let first = fs::read_to_string(&metadata)?;

    let again = f.run(&["init"])?;
    assert_eq!(again.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&metadata)?, first, "init is idempotent");
    Ok(())
}

#[test]
fn windows_profiles_list_parses_profile_and_fails_closed_without_policy()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", PROFILE)?;
    f.global("schema = 2\n")?;
    let listed = f.run(&["profiles", "list", "--json"])?;
    assert_eq!(listed.status.code(), Some(0));
    let value = json(&listed);
    let row = value["profiles"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["name"] == "standard"))
        .ok_or("standard row")?;
    assert!(
        row["fingerprint"]
            .as_str()
            .is_some_and(|fingerprint| fingerprint.len() == 64)
    );
    assert_eq!(row["validation"], "FAIL");
    assert_eq!(row["authorization"], "NOT_AUTHORIZED");
    assert!(row["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_NOT_AUTHORIZED")
    }));
    Ok(())
}

#[test]
fn windows_authorization_record_diagnostics_on_unsafe_paths()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", PROFILE)?;
    // Relative authorizations dir is rejected before any path I/O and is
    // still surfaced as a record-set diagnostic even when policy is absent.
    f.global("schema = 2\n[authorizations]\ndir = \"relative\\\\dir\"\n")?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value = json(&output);
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
    }));

    // Absolute drive path containing `..` is rejected for profiles dir.
    f.global("schema = 2\n[profiles]\ndir = \"C:\\\\Users\\\\x\\\\..\\\\profiles\"\n")?;
    let output = f.run(&["profiles", "list", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    Ok(())
}

#[test]
fn windows_gate_denies_and_launcher_stays_blocked() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let gate = f.run(&["gate", "--json"])?;
    assert_eq!(gate.status.code(), Some(2));
    let value = json(&gate);
    assert_eq!(value["decision"], "DENY");
    assert_eq!(value["binding"], "NOT_BOUND");
    assert_eq!(value["contract"]["status"], "UNIMPLEMENTED");
    assert!(value["blockers"].as_array().is_some_and(|blockers| {
        blockers
            .iter()
            .any(|item| item == "RUNTIME_CONTRACT_UNIMPLEMENTED")
    }));
    assert!(
        value["runtime"]["contract"]["missing_capabilities"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item == "ownership_acquire"))
    );

    let start = f.run(&["start", "--dry-run"])?;
    assert_eq!(start.status.code(), Some(2));
    let text = String::from_utf8_lossy(&start.stdout);
    assert!(text.contains("result = \"BLOCKED\""));
    assert!(text.contains("verified_launch_arguments = []"));
    Ok(())
}

#[test]
fn windows_exit_codes_and_unknown_profile_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", PROFILE)?;
    f.global("schema = 1\n")?;

    let validate = f.run(&["config", "validate", "--profile", "missing", "--json"])?;
    assert_eq!(validate.status.code(), Some(2));
    let value = json(&validate);
    assert_eq!(value["validation"], "FAIL");
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "PROFILE_UNKNOWN")
    }));

    // Malformed global schema fails closed with a stable code and exit 2.
    f.global("schema = 999\n")?;
    let output = f.run(&["status", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value = json(&output);
    assert_eq!(value["error_code"], "GLOBAL_CONFIG_SCHEMA_UNSUPPORTED");
    Ok(())
}

fn toml_escaped(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\")
}

fn make_junction(link: &Path, target: &Path) -> io::Result<bool> {
    if std::os::windows::fs::symlink_dir(link, target).is_ok() {
        return Ok(true);
    }
    let script = format!(
        "mklink /J \"{}\" \"{}\"",
        link.to_string_lossy().replace('"', "\"\""),
        target.to_string_lossy().replace('"', "\"\"")
    );
    let status = Command::new("cmd")
        .args(["/C", &script])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    Ok(status.success() && link.exists())
}

#[test]
fn windows_unicode_space_path_status_init_and_canonical_normalization()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let unicode = f.temp.path().join("中文 项目");
    fs::create_dir_all(&unicode)?;

    let status = f.run_in(&unicode, &["status", "--json"])?;
    assert_eq!(
        status.status.code(),
        Some(0),
        "status failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let value = json(&status);
    let root = value["project"]["root"].as_str().ok_or("project root")?;
    assert!(root.ends_with("中文 项目"), "unexpected root {root}");
    assert!(!root.starts_with(r"\\?\"), "extended path leaked: {root}");
    assert!(Path::new(root).is_absolute());

    let init = f.run_in(&unicode, &["init"])?;
    assert_eq!(
        init.status.code(),
        Some(0),
        "init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    let metadata = unicode.join(".agyflow/project.toml");
    assert!(metadata.is_file());
    let first = fs::read_to_string(&metadata)?;
    let again = f.run_in(&unicode, &["init"])?;
    assert_eq!(again.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&metadata)?, first);
    Ok(())
}

#[test]
fn windows_git_project_identity_status_and_init() -> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let project = f.temp.path().join("中文 Git 项目");
    fs::create_dir_all(&project)?;
    let git_candidates = [
        PathBuf::from(r"C:\Program Files\Git\cmd\git.exe"),
        PathBuf::from(r"C:\Program Files\Git\bin\git.exe"),
    ];
    let git = git_candidates
        .into_iter()
        .find(|path| path.is_file())
        .ok_or("Git for Windows is required for native smoke")?;
    let run_git = |args: &[&str]| -> Result<String, Box<dyn std::error::Error>> {
        let output = Command::new(&git)
            .args(args)
            .current_dir(&project)
            .env_clear()
            .env(
                "PATH",
                r"C:\Program Files\Git\cmd;C:\Program Files\Git\bin;C:\Windows\System32;C:\Windows",
            )
            .env("GIT_CONFIG_GLOBAL", "NUL")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()?;
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    run_git(&["init", "-q"])?;
    run_git(&["config", "user.email", "fixture@example.invalid"])?;
    run_git(&["config", "user.name", "Fixture"])?;
    run_git(&["config", "core.autocrlf", "false"])?;
    fs::write(project.join("README.md"), "fixture\n")?;
    run_git(&["add", "README.md"])?;
    run_git(&["commit", "-q", "-m", "fixture"])?;
    let head = run_git(&["rev-parse", "HEAD"])?;

    let status = f.run_in(&project, &["status", "--json"])?;
    assert_eq!(
        status.status.code(),
        Some(0),
        "status failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let value = json(&status);
    assert_eq!(value["project"]["revision"], head);
    let root = value["project"]["root"].as_str().ok_or("root")?;
    assert!(!root.starts_with(r"\\?\"));
    assert!(root.ends_with("中文 Git 项目"));

    let init = f.run_in(&project, &["init"])?;
    assert_eq!(
        init.status.code(),
        Some(0),
        "init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    assert!(project.join(".agyflow/project.toml").is_file());
    Ok(())
}

#[test]
fn windows_reparse_junction_profiles_and_authorizations_fail_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", PROFILE)?;
    f.global("schema = 2\n")?;
    let target = f.temp.path().join("outside-profiles");
    fs::create_dir_all(&target)?;
    fs::write(target.join("standard.toml"), PROFILE)?;
    let profiles_dir = f.xdg.join("agyflow/profiles");
    fs::remove_dir_all(&profiles_dir)?;
    if !make_junction(&profiles_dir, &target)? {
        return Err("unable to create NTFS junction for reparse smoke".into());
    }
    let listed = f.run(&["profiles", "list", "--json"])?;
    assert_eq!(listed.status.code(), Some(2));
    let validate = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(validate.status.code(), Some(2));
    let text = String::from_utf8_lossy(&validate.stdout);
    assert!(
        text.contains("PROFILE_PATH_INVALID"),
        "unexpected validate output: {text}"
    );

    fs::remove_dir(&profiles_dir)?;
    fs::create_dir_all(&profiles_dir)?;
    f.profile("standard", PROFILE)?;
    let records = f.temp.path().join("outside-records");
    fs::create_dir_all(&records)?;
    let junction = f.temp.path().join("records-junction");
    if !make_junction(&junction, &records)? {
        return Err("unable to create NTFS junction for authorization smoke".into());
    }
    f.global(&format!(
        "schema = 2\n[authorizations]\ndir = \"{}\"\n",
        toml_escaped(&junction)
    ))?;
    let validate = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(validate.status.code(), Some(2));
    let value = json(&validate);
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
    }));
    Ok(())
}

#[test]
fn windows_unsafe_authorization_path_forms_rejected_before_io()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    f.profile("standard", PROFILE)?;
    let bad_dirs = [
        r"relative\records".to_owned(),
        r"\\server\share\records".to_owned(),
        r"\\?\C:\records".to_owned(),
        r"C:\Users\x\..\records".to_owned(),
        r"C:\Users\x\CON".to_owned(),
        r"C:\Users\x\NUL.txt".to_owned(),
        r"C:\Users\x\COM".to_owned(),
        r"C:\Users\x\COM¹".to_owned(),
        r"C:\Users\x\records.".to_owned(),
        r"C:\Users\x\records:stream".to_owned(),
    ];
    for dir in bad_dirs {
        f.global(&format!(
            "schema = 2\n[authorizations]\ndir = \"{}\"\n",
            dir.replace('\\', "\\\\")
        ))?;
        let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
        assert_eq!(output.status.code(), Some(2), "path accepted: {dir}");
        let value = json(&output);
        assert!(
            value["violations"].as_array().is_some_and(|violations| {
                violations
                    .iter()
                    .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
            }),
            "missing record invalid for {dir}: {value}"
        );
    }

    let records = f.temp.path().join("case-records");
    fs::create_dir_all(&records)?;
    fs::write(records.join("REVOKED.TOML"), "revoked = []\n")?;
    f.global(&format!(
        "schema = 2\n[authorizations]\ndir = \"{}\"\n",
        toml_escaped(&records)
    ))?;
    let output = f.run(&["config", "validate", "--profile", "standard", "--json"])?;
    assert_eq!(output.status.code(), Some(2));
    let value = json(&output);
    assert!(value["violations"].as_array().is_some_and(|violations| {
        violations
            .iter()
            .any(|item| item["code"] == "AUTHORIZATION_RECORD_INVALID")
    }));
    Ok(())
}

#[test]
fn windows_concurrent_init_never_overwrites_and_existing_bytes_survive()
-> Result<(), Box<dyn std::error::Error>> {
    let f = Fixture::new()?;
    let project = Arc::new(f.project.clone());
    let home = Arc::new(f.home.clone());
    let xdg = Arc::new(f.xdg.clone());
    let temp = Arc::new(f.temp.path().to_path_buf());
    let barrier = Arc::new(Barrier::new(6));
    let mut handles = Vec::new();
    for _ in 0..6 {
        let project = Arc::clone(&project);
        let home = Arc::clone(&home);
        let xdg = Arc::clone(&xdg);
        let temp = Arc::clone(&temp);
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || -> io::Result<Output> {
            barrier.wait();
            Command::new(env!("CARGO_BIN_EXE_agyflow"))
                .env_clear()
                .env("PATH", r"C:\Windows\System32;C:\Windows")
                .env("HOME", home.as_path())
                .env("USERPROFILE", home.as_path())
                .env("XDG_CONFIG_HOME", xdg.as_path())
                .env("APPDATA", xdg.as_path())
                .env("LOCALAPPDATA", temp.join("local"))
                .env("TEMP", temp.join("tmp"))
                .env("TMP", temp.join("tmp"))
                .env("GIT_CONFIG_GLOBAL", "NUL")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("AGYFLOW_TEST_ISOLATE_GIT_CONFIG", "1")
                .current_dir(project.as_path())
                .arg("init")
                .output()
        }));
    }
    for handle in handles {
        let output = handle.join().map_err(|_| "init thread panicked")??;
        assert_eq!(
            output.status.code(),
            Some(0),
            "concurrent init failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let metadata = f.project.join(".agyflow/project.toml");
    let bytes = fs::read(&metadata)?;
    let entries: Vec<_> = fs::read_dir(f.project.join(".agyflow"))?
        .map(|entry| entry.map(|item| item.file_name()))
        .collect::<Result<_, _>>()?;
    assert_eq!(
        entries,
        vec![std::ffi::OsString::from("project.toml")],
        "temporary files leaked"
    );
    let again = f.run(&["init"])?;
    assert_eq!(again.status.code(), Some(0));
    assert_eq!(fs::read(&metadata)?, bytes, "existing metadata overwritten");

    let corrupt_project = f.temp.path().join("corrupt-project");
    fs::create_dir_all(corrupt_project.join(".agyflow"))?;
    let corrupt = corrupt_project.join(".agyflow/project.toml");
    fs::write(&corrupt, b"sentinel bytes that must survive\n")?;
    let output = f.run_in(&corrupt_project, &["init"])?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(&corrupt)?, b"sentinel bytes that must survive\n");
    Ok(())
}
