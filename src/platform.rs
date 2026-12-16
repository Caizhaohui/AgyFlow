#![allow(dead_code)]
//! Minimal platform abstraction layer (Batch W).
//!
//! One repository, one source tree: every filesystem primitive with
//! platform-specific security semantics lives behind this module. The Unix
//! backend reuses the existing rustix `openat`/`O_NOFOLLOW` machinery so
//! Linux behavior (CLI output, exit codes, security invariants) is
//! byte-identical. The Windows backend provides the closest safe equivalent
//! using std-only APIs: per-component opens with
//! `FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS`, handle-based
//! metadata that rejects every reparse point (symlinks, junctions, mount
//! points), UNC/`\\?\` rejection, reserved-name rejection, and a
//! post-open `canonicalize` equality check. Where a Linux guarantee cannot
//! be fully reproduced on Windows (dirfd-chained TOCTOU elimination, journaled
//! directory fsync), the deviation is documented in
//! `docs/AGYFLOW_WINDOWS_IMPLEMENTATION_REPORT.md` and the operation stays
//! fail closed.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenFail {
    /// The final component (or an intermediate one) does not exist.
    Missing,
    /// Any other error; callers fail closed.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishOutcome {
    /// The file was created with exactly `bytes`.
    Created,
    /// The destination already existed; nothing was written.
    AlreadyExists,
}

#[derive(Debug)]
pub enum PublishFail {
    Other,
}

pub type DirHandle = inner::DirHandle;
pub type FileHandle = inner::FileHandle;
pub type CreateFail = inner::CreateFail;

/// Opens a directory by full path. The handle pins the directory: subsequent
/// child opens resolve through the trusted root chain on Unix (dirfd) and
/// through the recorded path with handle-based reparse rejection on Windows.
pub fn open_dir(path: &Path) -> Result<DirHandle, OpenFail> {
    inner::open_dir(path)
}

/// Validates an explicitly configured absolute directory path component-wise
/// and opens it from its filesystem root. External `.`/`..`, NUL, UNC and
/// extended-length (`\\\\?\\`) paths fail closed before any open.
pub fn open_absolute_dir(path: &Path) -> Result<DirHandle, OpenFail> {
    inner::custom_dir_components(path).map_err(|_| OpenFail::Other)?;
    inner::open_dir(path)
}

/// Platform canonicalization for trusted internal paths. On Windows this
/// strips the `\\\\?\\C:\\...` prefix returned by std and rejects UNC /
/// non-drive-absolute results, while rejecting extended/UNC input paths.
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    inner::canonicalize(path)
}

/// True when `path` is an accepted drive-letter absolute path (Windows) or an
/// absolute path (Unix). Used at external boundaries where extended-length
/// and UNC forms are not accepted.
pub fn external_absolute_path_ok(path: &Path) -> bool {
    inner::external_absolute_path_ok(path)
}

/// Lexical normalization (removing `.`/`..` without filesystem I/O). Preserves
/// drive-letter roots on Windows and `/` on Unix.
pub fn lexical_normalize(path: &Path) -> PathBuf {
    inner::lexical_normalize(path)
}

/// Case-aware containment check: case-sensitive on Unix, case-insensitive on
/// Windows (drive-letter paths; trailing separators ignored).
pub fn path_within(path: &Path, root: &Path) -> bool {
    inner::path_within(path, root)
}

/// Case-aware path equality matching the host filesystem semantics.
pub fn same_path(left: &Path, right: &Path) -> bool {
    inner::same_path(left, right)
}

/// Validates and resolves an executable program path using the host's
/// native executable rules. Windows rejects reparse aliases, relative/UNC/
/// extended paths and non-`.exe` wrappers; Unix requires the executable bit.
pub fn resolve_program(path: &Path) -> Option<PathBuf> {
    inner::resolve_program(path)
}

/// True on filesystems whose filename lookup is case-insensitive by default
/// (Windows NTFS); used to fail closed on case-variant revocation names.
pub fn case_insensitive_filenames() -> bool {
    inner::case_insensitive_filenames()
}

/// True only when an existing path component is a dangling symlink/reparse
/// point (used to distinguish an absent config root from an unresolved alias).
pub fn has_dangling_symlink(path: &Path) -> bool {
    inner::has_dangling_symlink(path)
}

/// Opens a directory that must already exist inside a pinned parent.
pub fn open_dir_child(parent: &DirHandle, name: &OsStr) -> Result<DirHandle, OpenFail> {
    inner::open_dir_child(parent, name)
}

/// Opens a regular file that must already exist inside a pinned parent.
/// Callers still enforce their own size caps and content rules.
pub fn open_file_child(parent: &DirHandle, name: &OsStr) -> Result<FileHandle, OpenFail> {
    inner::open_file_child(parent, name)
}

impl FileHandle {
    /// `true` only for a regular file; on Windows also rejects every reparse
    /// point (symlink, junction, mount point, name-surrogate tag).
    pub fn is_regular(&self) -> bool {
        inner::file_is_regular(self)
    }

    pub fn len(&self) -> io::Result<u64> {
        inner::file_len(self)
    }

    pub fn read_to_end(&mut self) -> io::Result<Vec<u8>> {
        inner::file_read_to_end(self)
    }
}

impl DirHandle {
    /// `true` only for a real directory; on Windows also rejects every
    /// reparse point.
    pub fn is_dir(&self) -> bool {
        inner::dir_is_dir(self)
    }

    /// Directory entry names. Ordering is unspecified; callers sort.
    pub fn names(&self) -> io::Result<Vec<std::ffi::OsString>> {
        inner::dir_names(self)
    }

    /// Creates a child directory. `Err(CreateFail::Exists)` when it already
    /// exists.
    pub fn create_dir_child(&self, name: &str) -> Result<(), inner::CreateFail> {
        inner::dir_create_child(self, name)
    }

    /// Best-effort directory synchronization. On Windows there is no portable
    /// read-handle directory flush; this is a documented deviation and the
    /// publication protocol treats it as advisory.
    pub fn sync(&self) -> io::Result<()> {
        inner::dir_sync(self)
    }

    /// The filesystem path this handle refers to (always available on
    /// Windows; `None` on Unix, where dirfds carry no path).
    pub fn path(&self) -> Option<&Path> {
        inner::dir_path(self)
    }
}

/// Atomically publishes `bytes` as `name` inside the pinned directory.
///
/// Unix: temp file + `sync_all` + no-clobber `linkat` + unlink temp + dir
/// fsync. Windows: exclusive-create probe for idempotency, then temp file +
/// `sync_all` + no-clobber `hard_link` + unlink temp; `AlreadyExists` never
/// destroys the existing file on either platform.
pub fn publish_file(
    dir: &DirHandle,
    name: &str,
    bytes: &[u8],
) -> Result<PublishOutcome, PublishFail> {
    inner::publish_file(dir, name, bytes)
}

/// Creates a child directory (`RWXU` on Unix). `Err(Exists)` when present.
pub fn create_dir_child(parent: &DirHandle, name: &str) -> Result<(), inner::CreateFail> {
    inner::dir_create_child(parent, name)
}

/// Rejected/normalized component validation for *lookups* under a trusted
/// root: rejects empty, `.`, `..`, embedded NUL, trailing dots/spaces, and
/// (Windows) reserved device names. This is defense in depth; trusted-root
/// pinning remains the primary control.
pub fn child_name_lookup_ok(name: &str) -> bool {
    inner::child_name_lookup_ok(name)
}

#[cfg(unix)]
#[path = "platform_unix.rs"]
pub mod inner;

#[cfg(windows)]
#[path = "platform_windows.rs"]
pub mod inner;

/// Creates a child process with the platform-appropriate process-group
/// discipline (Unix: group 0 so the whole tree can be signalled; Windows:
/// default, tree cleanup goes through `taskkill /T /F`).
pub fn spawn_probe(command: &mut std::process::Command) -> io::Result<std::process::Child> {
    inner::spawn_probe(command)
}

/// Polls whether the probe child exited without Unix-reaping it, keeping the
/// PID valid for the process-group kill. Returns `true` when exited.
pub fn probe_wait_finished(
    child: &mut std::process::Child,
    pid: u32,
    start: std::time::Instant,
    timeout: std::time::Duration,
) -> bool {
    inner::probe_wait_finished(child, pid, start, timeout)
}

/// Kills the whole probe process tree and reaps the direct child, returning
/// the exit status when reaping succeeded.
pub fn kill_probe_tree(
    child: &mut std::process::Child,
    pid: u32,
) -> Option<std::process::ExitStatus> {
    inner::kill_probe_tree(child, pid)
}

/// Trusted scratch roots for doctor-style isolated probes.
pub fn probe_scratch_roots() -> Vec<PathBuf> {
    inner::probe_scratch_roots()
}

/// Scratch-parent trust check (Unix: frozen uid/mode policy; Windows:
/// existing writable directory — the writable probe-file check stays with
/// the caller).
pub fn probe_scratch_parent_trusted(parent: &Path) -> bool {
    inner::probe_scratch_parent_trusted(parent)
}

/// Shell-free probe environment PATH value.
pub fn probe_env_path() -> &'static str {
    inner::probe_env_path()
}

/// Platform suffix for CLI executables (empty on Unix, `.exe` on Windows).
pub fn cli_executable_suffix() -> &'static str {
    inner::cli_executable_suffix()
}

/// Candidate directories for Agent CLI discovery (Antigravity, Codex,
/// OpenCode). Never contains a project directory; callers still reject
/// project-contained resolutions.
pub fn cli_candidate_dirs(home: &Path) -> Vec<PathBuf> {
    inner::cli_candidate_dirs(home)
}

/// Resolves the trusted Git executable; rejects any resolution inside
/// `project` (a project must never execute a same-named program from its own
/// tree).
pub fn git_binary(project: Option<&Path>) -> Result<PathBuf, ()> {
    inner::git_binary(project)
}

/// Minimal clean environment PATH value for Git child processes.
pub fn git_env_path() -> &'static str {
    inner::git_env_path()
}

/// Null-device literal for `GIT_CONFIG_GLOBAL` isolation.
pub fn git_null_device() -> &'static str {
    inner::git_null_device()
}

/// Converts raw child-process output bytes into an `OsString` path value.
pub fn os_path_from_output(bytes: &[u8]) -> OsString {
    inner::os_string_from_output(bytes)
}

/// Trusted Python interpreter candidates for the Runtime adapter.
pub fn python_candidates(project: Option<&Path>) -> Vec<PathBuf> {
    inner::python_candidates(project)
}

/// Adapter child-process environment PATH value.
pub fn adapter_env_path() -> &'static str {
    inner::adapter_env_path()
}

/// Resolves the user home directory: `HOME` first (contract tests set it on
/// both platforms), then `USERPROFILE` on Windows. Must be absolute and an
/// existing directory.
pub fn home_dir() -> Result<PathBuf, ()> {
    inner::home_dir()
}

/// Configuration root that `agyflow/` lives under: XDG on Unix;
/// `XDG_CONFIG_HOME` → `%APPDATA%` → `%USERPROFILE%\AppData\Roaming` on
/// Windows (documented, deterministic precedence).
pub fn config_root(home: &Path) -> PathBuf {
    inner::config_root(home)
}

/// Legacy read-only fallback configuration root (`agy-collab/`). Unix-only.
pub fn legacy_config_root(home: &Path) -> Option<PathBuf> {
    inner::legacy_config_root(home)
}

/// Validates and splits an explicitly configured absolute directory
/// (Profiles dir, authorizations dir) into trusted components.
pub fn custom_dir_components(dir: &Path) -> Result<Vec<OsString>, ()> {
    inner::custom_dir_components(dir)
}

/// Sort key for directory entry names (Unix: raw bytes, unchanged order).
pub fn name_sort_key(name: &OsStr) -> Vec<u8> {
    inner::name_sort_key(name)
}

/// Reads a regular file by path with symlink rejection. Size caps and
/// content rules stay with the caller.
pub fn read_file_at_path(path: &Path) -> io::Result<Vec<u8>> {
    inner::read_file_at_path(path)
}

/// Directory entry names (OsString; ordering unspecified — callers sort by
/// [`name_sort_key`]).
pub fn dir_names(dir: &DirHandle) -> io::Result<Vec<OsString>> {
    inner::dir_names(dir)
}

/// Opens a regular file by full path with symlink rejection.
pub fn open_file_path(path: &Path) -> Result<FileHandle, OpenFail> {
    inner::open_file_path(path)
}
