use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde::Serialize;

use crate::{platform, process};

#[derive(Clone, Copy)]
enum Stream {
    Stdout,
    Stderr,
}

#[derive(Clone, Copy)]
pub enum Tool {
    Antigravity,
    OpenCode,
    Codex,
}

impl Tool {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Antigravity => "agy",
            Self::OpenCode => "opencode",
            Self::Codex => "codex",
        }
    }
}

#[derive(Serialize)]
pub struct Probe {
    pub cli: &'static str,
    pub executable: Option<PathBuf>,
    pub version: Option<String>,
    pub version_evidence: &'static str,
    pub state: &'static str,
    pub detail: &'static str,
}

pub fn resolve(
    tool: Tool,
    explicit: Option<&Path>,
    project: &Path,
    home: &Path,
) -> Option<PathBuf> {
    let valid = |path: &Path| {
        let canonical = platform::resolve_program(path)?;
        (!platform::path_within(path, project) && !platform::path_within(&canonical, project))
            .then_some(canonical)
    };
    if let Some(path) = explicit {
        return valid(path);
    }
    let exe_name = format!("{}{}", tool.name(), platform::cli_executable_suffix());
    platform::cli_candidate_dirs(home)
        .iter()
        .find_map(|dir| valid(&dir.join(&exe_name)))
}

fn trusted_temp_parent(parent: &Path) -> bool {
    platform::probe_scratch_parent_trusted(parent)
}

fn inside_git_repository(directory: &Path) -> bool {
    // A bare repository has no `.git` entry, so Git discovery itself decides.
    // Reuse the fixed-path resolver from project discovery; anything other
    // than an explicit "not a git repository" failure fails closed.
    let Ok(git) = crate::project::git_binary(directory) else {
        return true;
    };
    let mut command = Command::new(git);
    command
        .env_clear()
        .env("PATH", platform::git_env_path())
        .env("LC_ALL", "C")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", platform::git_null_device())
        .env("GIT_DISCOVERY_ACROSS_FILESYSTEM", "1")
        .current_dir(directory)
        .args(["rev-parse", "--is-inside-work-tree"]);
    match process::run_limited(&mut command, Duration::from_secs(4), 64 * 1024, 64 * 1024) {
        Some(output) => {
            output.status.success() || !output.stderr.starts_with(b"fatal: not a git repository")
        }
        None => true,
    }
}

fn has_git_marker(path: &Path) -> bool {
    // An ancestor `.git` entry (even an incomplete or foreign one) means the
    // candidate sits beneath some checkout; Git discovery is checked next, but
    // this pre-screen keeps probes outside project trees.
    path.ancestors().any(
        |directory| match fs::symlink_metadata(directory.join(".git")) {
            Ok(_) => true,
            Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        },
    )
}

fn trusted_tempdir(project: &Path) -> Option<tempfile::TempDir> {
    // Fixed scratch roots only: inherited TMPDIR may point into production
    // directories that ownership alone does not authorize for diagnostics.
    for candidate in platform::probe_scratch_roots() {
        let Some(candidate) = candidate.to_str() else {
            continue;
        };
        let candidate = PathBuf::from(candidate);
        let Ok(parent) = platform::canonicalize(&candidate) else {
            continue;
        };
        // Reject candidates that redirect outside the approved scratch root.
        if !platform::same_path(&parent, &candidate) {
            continue;
        }
        if !parent.is_dir()
            || !trusted_temp_parent(&parent)
            || has_git_marker(&parent)
            || inside_git_repository(&parent)
            || platform::path_within(&parent, project)
        {
            continue;
        }
        if let Ok(temporary) = tempfile::tempdir_in(&parent) {
            return Some(temporary);
        }
    }
    None
}

pub fn inspect(tool: Tool, exe: Option<PathBuf>, project: &Path) -> Probe {
    let mut report = Probe {
        cli: tool.name(),
        executable: exe,
        version: None,
        version_evidence: "UNVERIFIED",
        state: "FAIL",
        detail: "Executable missing or resolved inside project",
    };
    let Some(exe) = &report.executable else {
        return report;
    };
    // OpenCode creates cache and log directories even for metadata commands.
    let Some(home) = trusted_tempdir(project) else {
        report.detail = "Unable to create isolated probe directory";
        return report;
    };
    let help_stream = match tool {
        Tool::Antigravity => Stream::Stderr,
        Tool::OpenCode | Tool::Codex => Stream::Stdout,
    };
    let Some(help) = capture(exe, &["--help"], home.path(), help_stream) else {
        report.detail = "Help probe failed, timed out, or exceeded output limit";
        return report;
    };
    let required: &[&str] = match tool {
        Tool::Antigravity => &[
            "--model",
            "--effort",
            "--agent",
            "--conversation",
            "--sandbox",
            "models",
            "plugin",
        ],
        Tool::OpenCode => &["--version", "run", "models", "session"],
        Tool::Codex => &["--version", "--model", "--sandbox", "exec", "resume"],
    };
    if !required.iter().all(|flag| has_word(&help, flag)) {
        report.detail = "Required help capability is absent";
        return report;
    }
    if matches!(tool, Tool::Antigravity) {
        if has_word(&help, "changelog") {
            report.version =
                capture(exe, &["changelog"], home.path(), Stream::Stdout).and_then(|output| {
                    output
                        .lines()
                        .next()?
                        .strip_suffix(':')
                        .and_then(version_number)
                });
            if report.version.is_some() {
                report.version_evidence = "CHANGELOG_FIRST_ENTRY";
            }
        }
        report.state = "UNVERIFIED";
        report.detail =
            "Required flags advertised; binary version and enforced behavior unverified";
        return report;
    }

    let version = capture(exe, &["--version"], home.path(), Stream::Stdout).and_then(|output| {
        let value = output.trim();
        match tool {
            Tool::Antigravity => None,
            Tool::OpenCode => version_number(
                value
                    .strip_prefix("opencode v")
                    .or_else(|| value.strip_prefix('v'))
                    .unwrap_or(value),
            ),
            Tool::Codex => version_number(value.strip_prefix("codex-cli ")?),
        }
    });
    report.version = version;
    if let Some(version) = &report.version {
        report.version_evidence = "VERSION_FLAG";
        let baseline = match tool {
            Tool::Antigravity => "",
            Tool::OpenCode => "2.4.4",
            Tool::Codex => "0.172.0",
        };
        if version == baseline {
            report.state = "PASS";
            report.detail = "R0 version and top-level help capabilities matched";
        } else {
            report.state = "UNVERIFIED";
            report.detail = "Version is outside the audited R0 baseline";
        }
    } else {
        report.detail = "Version probe failed or returned an unrecognized format";
    }
    report
}

fn has_word(help: &str, token: &str) -> bool {
    help.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .any(|word| word == token)
}

fn version_number(value: &str) -> Option<String> {
    let numeric_triplet = value.split('.').count() == 3
        && value
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    (numeric_triplet && value.len() <= 24).then(|| value.to_owned())
}

fn capture(exe: &Path, args: &[&str], home: &Path, stream: Stream) -> Option<String> {
    const MAX_BYTES: u64 = 2 * 1024 * 1024;
    const TIMEOUT: Duration = Duration::from_secs(4);
    let temp = tempfile::tempfile().ok()?;
    let child_file = temp.try_clone().ok()?;
    let (stdout, stderr) = match stream {
        Stream::Stdout => (Stdio::from(child_file), Stdio::null()),
        Stream::Stderr => (Stdio::null(), Stdio::from(child_file)),
    };
    let mut command = Command::new(exe);
    command
        .args(args)
        .current_dir(home)
        .env_clear()
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("PATH", platform::probe_env_path())
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr);
    let mut child = platform::spawn_probe(&mut command).ok()?;
    let pid = child.id();
    let start = Instant::now();
    let finished = platform::probe_wait_finished(&mut child, pid, start, TIMEOUT);
    let status = platform::kill_probe_tree(&mut child, pid)?;
    if !finished || !status.success() {
        return None;
    }
    let mut output = temp;
    output.seek(SeekFrom::Start(0)).ok()?;
    let mut data = Vec::new();
    output.take(MAX_BYTES + 1).read_to_end(&mut data).ok()?;
    if data.len() as u64 > MAX_BYTES {
        return None;
    }
    String::from_utf8(data).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_have_exact_token_boundaries() {
        assert!(has_word(" -m, --model <MODEL>", "--model"));
        assert!(!has_word(" --model-override", "--model"));
        assert!(!has_word(" applications", "app"));
    }

    #[test]
    fn only_version_number_can_be_printed() {
        assert_eq!(version_number("2.4.4").as_deref(), Some("2.4.4"));
        assert_eq!(version_number("2.4.4 secret"), None);
        assert_eq!(version_number("2..4"), None);
    }
}
