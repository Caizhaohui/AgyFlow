use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;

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

pub fn resolve(tool: Tool, explicit: Option<&Path>, project: &Path) -> Option<PathBuf> {
    let valid = |path: &Path| {
        let canonical = fs::canonicalize(path).ok()?;
        (!path.starts_with(project) && !canonical.starts_with(project) && is_executable(&canonical))
            .then_some(canonical)
    };
    if let Some(path) = explicit {
        return valid(path);
    }
    env::var_os("PATH").and_then(|path| {
        env::split_paths(&path)
            .filter(|dir| dir.is_absolute())
            .find_map(|dir| valid(&dir.join(tool.name())))
    })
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

pub fn inspect(tool: Tool, exe: Option<PathBuf>, home: &Path) -> Probe {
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
    let Some(help) = capture(exe, &["--help"], home) else {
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
            report.version = capture(exe, &["changelog"], home).and_then(|output| {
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

    let version = capture(exe, &["--version"], home).and_then(|output| {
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

fn capture(exe: &Path, args: &[&str], home: &Path) -> Option<String> {
    const MAX_BYTES: u64 = 2 * 1024 * 1024;
    const TIMEOUT: Duration = Duration::from_secs(4);
    let mut child = Command::new(exe)
        .args(args)
        .current_dir(std::path::MAIN_SEPARATOR_STR)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    let start = Instant::now();
    let (sender, receiver) = mpsc::sync_channel(1);
    let reader = thread::Builder::new().spawn(move || {
        let mut data = Vec::new();
        let result = stdout
            .take(MAX_BYTES + 1)
            .read_to_end(&mut data)
            .ok()
            .filter(|len| *len as u64 <= MAX_BYTES)
            .and_then(|_| String::from_utf8(data).ok());
        let _ = sender.send(result);
    });
    if reader.is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return receiver
                    .recv_timeout(TIMEOUT.saturating_sub(start.elapsed()))
                    .ok()
                    .flatten();
            }
            Ok(Some(_)) => return None,
            Ok(None) if start.elapsed() < TIMEOUT => thread::sleep(Duration::from_millis(10)),
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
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
