use std::{
    fs,
    io::Read,
    os::unix::fs::MetadataExt,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, geteuid, kill_process_group, waitid};
use serde::Serialize;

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
        let canonical = fs::canonicalize(path).ok()?;
        (!path.starts_with(project) && !canonical.starts_with(project) && is_executable(&canonical))
            .then_some(canonical)
    };
    if let Some(path) = explicit {
        return valid(path);
    }
    [
        home.join(".local/bin"),
        home.join(".opencode/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/opt/homebrew/bin"),
    ]
    .iter()
    .find_map(|dir| valid(&dir.join(tool.name())))
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    metadata.is_file()
}

fn trusted_temp_parent(parent: &Path, current_uid: u32) -> bool {
    parent.ancestors().all(|directory| {
        let Ok(metadata) = fs::symlink_metadata(directory) else {
            return false;
        };
        let mode = metadata.mode();
        let owned_private =
            (metadata.uid() == 0 || metadata.uid() == current_uid) && mode & 0o022 == 0;
        let root_sticky = metadata.uid() == 0 && mode & 0o1002 == 0o1002;
        metadata.is_dir() && (owned_private || root_sticky)
    })
}

fn inside_git_repository(directory: &Path) -> bool {
    // A bare repository has no `.git` entry, so Git discovery itself decides.
    // Reuse the fixed-path resolver from project discovery; anything other
    // than an explicit "not a git repository" failure fails closed.
    let Ok(git) = crate::project::git_binary() else {
        return true;
    };
    match Command::new(git)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_DISCOVERY_ACROSS_FILESYSTEM", "1")
        .current_dir(directory)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
    {
        Ok(output) => {
            output.status.success() || !output.stderr.starts_with(b"fatal: not a git repository")
        }
        Err(_) => true,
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
    let current_uid = geteuid().as_raw();
    // Fixed scratch roots only: inherited TMPDIR may point into production
    // directories that ownership alone does not authorize for diagnostics.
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
        if !parent.is_dir()
            || !trusted_temp_parent(&parent, current_uid)
            || has_git_marker(&parent)
            || inside_git_repository(&parent)
            || parent.starts_with(project)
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
    let (stdout, stderr) = match stream {
        Stream::Stdout => (Stdio::piped(), Stdio::null()),
        Stream::Stderr => (Stdio::null(), Stdio::piped()),
    };
    let mut child = Command::new(exe)
        .args(args)
        .current_dir(home)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .spawn()
        .ok()?;
    let Some(pid) = i32::try_from(child.id()).ok().and_then(Pid::from_raw) else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    let pipe: Option<Box<dyn Read + Send>> = match stream {
        Stream::Stdout => child.stdout.take().map(|pipe| Box::new(pipe) as _),
        Stream::Stderr => child.stderr.take().map(|pipe| Box::new(pipe) as _),
    };
    let start = Instant::now();
    let (sender, receiver) = mpsc::sync_channel(1);
    let reader = thread::Builder::new().spawn(move || {
        let result = pipe.and_then(|pipe| {
            let mut data = Vec::new();
            pipe.take(MAX_BYTES + 1)
                .read_to_end(&mut data)
                .ok()
                .filter(|len| *len as u64 <= MAX_BYTES)
                .and_then(|_| String::from_utf8(data).ok())
        });
        let _ = sender.send(result);
    });
    let finished = reader.is_ok() && wait_without_reaping(pid, start, TIMEOUT);
    // The group leader is still our unreaped child, so its PID cannot be reused.
    let _ = kill_process_group(pid, Signal::KILL);
    let status = child.wait().ok()?;
    if finished && status.success() {
        receiver
            .recv_timeout(TIMEOUT.saturating_sub(start.elapsed()))
            .ok()
            .flatten()
    } else {
        None
    }
}

fn wait_without_reaping(pid: Pid, start: Instant, timeout: Duration) -> bool {
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    loop {
        match waitid(WaitId::Pid(pid), options) {
            Ok(Some(_)) => return true,
            Ok(None) | Err(rustix::io::Errno::INTR) if start.elapsed() < timeout => {
                thread::sleep(Duration::from_millis(10));
            }
            Ok(None) | Err(_) => return false,
        }
    }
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
