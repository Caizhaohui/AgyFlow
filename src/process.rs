//! Bounded child-process capture for trusted metadata commands.
//!
//! Output is written to unlinked temporary files rather than pipes, so a
//! child (or a surviving descendant) holding stdout/stderr cannot block the
//! parent or exceed an in-memory cap. Wait uses the platform timeout loop and
//! tree cleanup; oversized captures fail closed (`None`).

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};

use crate::platform;

fn read_limited(mut file: File, max_bytes: u64) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(0)).ok()?;
    let mut bytes = Vec::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > max_bytes {
        return None;
    }
    Some(bytes)
}

pub(crate) fn run_limited(
    command: &mut Command,
    timeout: Duration,
    max_stdout: u64,
    max_stderr: u64,
) -> Option<Output> {
    let stdout_file = tempfile::tempfile().ok()?;
    let stderr_file = tempfile::tempfile().ok()?;
    let stdout_child = stdout_file.try_clone().ok()?;
    let stderr_child = stderr_file.try_clone().ok()?;
    command
        .stdout(Stdio::from(stdout_child))
        .stderr(Stdio::from(stderr_child));
    let mut child = platform::spawn_probe(command).ok()?;
    let pid = child.id();
    let start = Instant::now();
    let finished = platform::probe_wait_finished(&mut child, pid, start, timeout);
    let status = platform::kill_probe_tree(&mut child, pid)?;
    if !finished {
        return None;
    }
    let stdout = read_limited(stdout_file, max_stdout)?;
    let stderr = read_limited(stderr_file, max_stderr)?;
    Some(Output {
        status,
        stdout,
        stderr,
    })
}
