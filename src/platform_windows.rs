#![allow(dead_code)]
//! Windows backend: std-only safe APIs with handle-based reparse rejection.
//!
//! Security model (docs/AGYFLOW_WINDOWS_IMPLEMENTATION_REPORT.md §W2):
//! every absolute path is walked from its drive-letter root, opening each
//! component with `FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS`.
//! Handle metadata must have no `FILE_ATTRIBUTE_REPARSE_POINT` and the right
//! object type and canonical pathname. The complete ancestor handle chain is
//! retained in `DirHandle` and directory handles request
//! read/write sharing (never delete/rename sharing), so replacement of any
//! opened ancestor or child directory is refused while the handle is live.
//! File handles request read-only sharing, blocking concurrent writers and
//! deleters while trusted reads are in progress. External UNC, `\\?\`
//! extended input, reserved device names (including superscript aliases),
//! ADS colons, separators in child names, raw `.`/`..` segments and trailing
//! dots/spaces fail closed before I/O. Internal `std::fs::canonicalize`
//! results are normalized by stripping only the drive-letter verbatim prefix.
//! There is no dirfd chaining on Windows; residual races are documented and
//! fail closed.

use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{self, Child, Command, ExitStatus, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::{OpenFail, PublishFail, PublishOutcome};

struct DirNode {
    file: File,
    path: PathBuf,
    key: String,
}

pub struct DirHandle {
    chain: Vec<Rc<DirNode>>,
}

pub struct FileHandle {
    file: File,
}

pub enum CreateFail {
    Exists,
    Other,
}

const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;

fn open_reparse(path: &Path, directory: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(if directory {
            FILE_SHARE_READ | FILE_SHARE_WRITE
        } else {
            FILE_SHARE_READ
        });
    options.open(path)
}

fn handle_metadata(file: &File) -> io::Result<std::fs::Metadata> {
    file.metadata()
}

fn metadata_has_reparse_point(metadata: &std::fs::Metadata) -> bool {
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn map_io_open(error: &io::Error) -> OpenFail {
    if error.kind() == io::ErrorKind::NotFound {
        OpenFail::Missing
    } else {
        OpenFail::Other
    }
}

fn is_drive_absolute_text(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/')
}

fn is_drive_absolute_path(path: &Path) -> bool {
    path.to_str().is_some_and(is_drive_absolute_text)
}

/// Rejects reserved device names (CON/PRN/AUX/NUL/CONIN$/CONOUT$/COM0-9/
/// LPT0-9 including superscript aliases and optional extensions), alternate
/// data stream colons, path separators/illegal characters, control
/// characters, unpaired UTF-16 surrogates, trailing dots/spaces and
/// overlong components.
fn component_lookup_ok_os(component: &OsStr) -> bool {
    let Some(text) = component.to_str() else {
        return false;
    };
    if text.is_empty()
        || text == "."
        || text == ".."
        || text.encode_utf16().count() > 255
        || text.ends_with(' ')
        || text.ends_with('.')
        || text.chars().any(|ch| {
            ch < ' ' || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
    {
        return false;
    }
    let stem = text
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches([' ', '.'])
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return false;
    }
    for prefix in ["COM", "LPT"] {
        if let Some(rest) = stem.strip_prefix(prefix) {
            let mut chars = rest.chars();
            if matches!(
                (chars.next(), chars.next()),
                (Some(ch), None)
                    if matches!(ch, '0'..='9' | '\u{00B9}' | '\u{00B2}' | '\u{00B3}')
            ) {
                return false;
            }
        }
    }
    true
}

fn component_lookup_ok(component: &str) -> bool {
    component_lookup_ok_os(OsStr::new(component))
}

fn raw_components_ok(text: &str) -> bool {
    if !is_drive_absolute_text(text) || text.contains('\0') {
        return false;
    }
    let tail = &text[2..];
    for (index, segment) in tail.split(['\\', '/']).enumerate() {
        if index == 0 {
            continue;
        }
        if segment.is_empty() {
            continue;
        }
        if !component_lookup_ok(segment) {
            return false;
        }
    }
    true
}

fn path_components_ok(path: &Path) -> bool {
    let Some(text) = path.to_str() else {
        return false;
    };
    if !raw_components_ok(text) {
        return false;
    }
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => {}
            Component::Normal(part) => {
                if !component_lookup_ok_os(part) {
                    return false;
                }
            }
            Component::CurDir | Component::ParentDir => return false,
        }
    }
    true
}

fn strip_verbatim(path: &Path) -> Option<PathBuf> {
    let text = path.to_str()?;
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        if is_drive_absolute_text(rest) {
            Some(PathBuf::from(rest))
        } else {
            None
        }
    } else if is_drive_absolute_text(text) {
        Some(PathBuf::from(text))
    } else {
        None
    }
}

fn path_key(path: &Path) -> String {
    let mut text = path.to_string_lossy().replace('/', "\\").to_lowercase();
    while text.len() > 3 && text.ends_with('\\') {
        text.pop();
    }
    text
}

fn canonicalize_checked(path: &Path) -> io::Result<PathBuf> {
    if !is_drive_absolute_path(path) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a drive-letter absolute path",
        ));
    }
    let resolved = std::fs::canonicalize(path)?;
    let normalized = strip_verbatim(&resolved).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "canonical path is not drive-letter absolute",
        )
    })?;
    if !path_components_ok(&normalized) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "canonical path failed validation",
        ));
    }
    Ok(normalized)
}

fn verified_handle(file: &File, directory: bool) -> io::Result<std::fs::Metadata> {
    let metadata = handle_metadata(file)?;
    if metadata_has_reparse_point(&metadata)
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "reparse point or wrong file type",
        ));
    }
    Ok(metadata)
}

fn open_verified_node(path: &Path, directory: bool) -> io::Result<DirNode> {
    let file = open_reparse(path, directory)?;
    let _ = verified_handle(&file, directory)?;
    let canonical = canonicalize_checked(path)?;
    if path_key(&canonical) != path_key(path) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "pathname is a reparse alias or non-canonical",
        ));
    }
    let key = path_key(&canonical);
    Ok(DirNode {
        file,
        path: canonical,
        key,
    })
}

fn open_verified_file(path: &Path) -> Result<FileHandle, OpenFail> {
    let file = open_reparse(path, false).map_err(|error| map_io_open(&error))?;
    let _ = verified_handle(&file, false).map_err(|_| OpenFail::Other)?;
    let canonical = canonicalize_checked(path).map_err(|_| OpenFail::Other)?;
    if path_key(&canonical) != path_key(path) {
        return Err(OpenFail::Other);
    }
    Ok(FileHandle { file })
}

fn last_node(dir: &DirHandle) -> Option<&DirNode> {
    dir.chain.last().map(Rc::as_ref)
}

fn verify_dir_handle(dir: &DirHandle) -> bool {
    if dir.chain.is_empty() {
        return false;
    }
    for node in &dir.chain {
        let Ok(metadata) = verified_handle(&node.file, true) else {
            return false;
        };
        if !metadata.is_dir() {
            return false;
        }
        let Ok(canonical) = canonicalize_checked(&node.path) else {
            return false;
        };
        if path_key(&canonical) != node.key || path_key(&node.path) != node.key {
            return false;
        }
    }
    true
}

fn drive_root(path: &Path) -> Option<PathBuf> {
    let text = path.to_str()?;
    (is_drive_absolute_text(text) && text.len() >= 3)
        .then(|| PathBuf::from(format!("{}\\", &text[..2])))
}

pub(crate) fn open_dir(path: &Path) -> Result<DirHandle, OpenFail> {
    if !path_components_ok(path) {
        return Err(OpenFail::Other);
    }
    let root_path = drive_root(path).ok_or(OpenFail::Other)?;
    let root_node = open_verified_node(&root_path, true).map_err(|error| map_io_open(&error))?;
    let mut chain = vec![Rc::new(root_node)];
    for component in path.components() {
        if let Component::Normal(part) = component {
            if !component_lookup_ok_os(part) {
                return Err(OpenFail::Other);
            }
            let parent = match chain.last() {
                Some(node) => node,
                None => return Err(OpenFail::Other),
            };
            let child_path = parent.path.join(part);
            let node =
                open_verified_node(&child_path, true).map_err(|error| map_io_open(&error))?;
            if node.path.parent().map(path_key).as_deref() != Some(parent.key.as_str()) {
                return Err(OpenFail::Other);
            }
            chain.push(Rc::new(node));
        }
    }
    let handle = DirHandle { chain };
    if !verify_dir_handle(&handle) {
        return Err(OpenFail::Other);
    }
    Ok(handle)
}

pub(crate) fn open_dir_child(parent: &DirHandle, name: &OsStr) -> Result<DirHandle, OpenFail> {
    if !component_lookup_ok_os(name) || !verify_dir_handle(parent) {
        return Err(OpenFail::Other);
    }
    let parent_node = match last_node(parent) {
        Some(node) => node,
        None => return Err(OpenFail::Other),
    };
    let child_path = parent_node.path.join(name);
    let node = open_verified_node(&child_path, true).map_err(|error| map_io_open(&error))?;
    if node.path.parent().map(path_key).as_deref() != Some(parent_node.key.as_str()) {
        return Err(OpenFail::Other);
    }
    let mut chain = parent.chain.clone();
    chain.push(Rc::new(node));
    let handle = DirHandle { chain };
    if !verify_dir_handle(&handle) || !verify_dir_handle(parent) {
        return Err(OpenFail::Other);
    }
    Ok(handle)
}

pub(crate) fn open_file_child(parent: &DirHandle, name: &OsStr) -> Result<FileHandle, OpenFail> {
    if !component_lookup_ok_os(name) || !verify_dir_handle(parent) {
        return Err(OpenFail::Other);
    }
    let parent_node = match last_node(parent) {
        Some(node) => node,
        None => return Err(OpenFail::Other),
    };
    let child_path = parent_node.path.join(name);
    let handle = open_verified_file(&child_path)?;
    let canonical = canonicalize_checked(&child_path).map_err(|_| OpenFail::Other)?;
    if canonical.parent().map(path_key).as_deref() != Some(parent_node.key.as_str())
        || !verify_dir_handle(parent)
    {
        return Err(OpenFail::Other);
    }
    Ok(handle)
}

pub(crate) fn dir_is_dir(dir: &DirHandle) -> bool {
    verify_dir_handle(dir)
}

pub(crate) fn file_is_regular(file: &FileHandle) -> bool {
    verified_handle(&file.file, false).is_ok()
}

pub(crate) fn file_len(file: &FileHandle) -> io::Result<u64> {
    let metadata = verified_handle(&file.file, false)?;
    Ok(metadata.len())
}

pub(crate) fn file_read_to_end(file: &mut FileHandle) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let before = verified_handle(&file.file, false)?;
    let mut bytes = Vec::new();
    file.file.read_to_end(&mut bytes)?;
    let after = verified_handle(&file.file, false)?;
    if before.len() != after.len() || bytes.len() as u64 != before.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file changed while reading",
        ));
    }
    Ok(bytes)
}

pub(crate) fn open_file_path(path: &Path) -> Result<FileHandle, OpenFail> {
    if !path_components_ok(path) {
        return Err(OpenFail::Other);
    }
    let parent_path = path.parent().ok_or(OpenFail::Other)?;
    let name = path.file_name().ok_or(OpenFail::Other)?;
    let parent = open_dir(parent_path)?;
    open_file_child(&parent, name)
}

pub(crate) fn dir_names(dir: &DirHandle) -> io::Result<Vec<OsString>> {
    if !verify_dir_handle(dir) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "directory handle no longer trusted",
        ));
    }
    let path = match last_node(dir) {
        Some(node) => node.path.clone(),
        None => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "empty directory handle",
            ));
        }
    };
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&path)? {
        let name = entry?.file_name();
        if name == OsStr::new(".") || name == OsStr::new("..") {
            continue;
        }
        names.push(name);
    }
    if !verify_dir_handle(dir) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "directory changed while enumerating",
        ));
    }
    Ok(names)
}

pub(crate) fn dir_create_child(dir: &DirHandle, name: &str) -> Result<(), CreateFail> {
    if !component_lookup_ok(name) || !verify_dir_handle(dir) {
        return Err(CreateFail::Other);
    }
    let path = match last_node(dir) {
        Some(node) => node.path.join(name),
        None => return Err(CreateFail::Other),
    };
    match std::fs::create_dir(&path) {
        Ok(()) => {
            if verify_dir_handle(dir) {
                Ok(())
            } else {
                Err(CreateFail::Other)
            }
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(CreateFail::Exists),
        Err(_) => Err(CreateFail::Other),
    }
}

pub(crate) fn dir_sync(dir: &DirHandle) -> io::Result<()> {
    // No portable read-handle directory flush on Windows; documented
    // advisory-only deviation. Still fail closed if the pinned handle chain is
    // no longer valid.
    if !verify_dir_handle(dir) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "directory handle no longer trusted",
        ));
    }
    Ok(())
}

pub(crate) fn dir_path(dir: &DirHandle) -> Option<&Path> {
    last_node(dir).map(|node| node.path.as_path())
}

pub(crate) fn publish_file(
    dir: &DirHandle,
    name: &str,
    bytes: &[u8],
) -> Result<PublishOutcome, PublishFail> {
    if !component_lookup_ok(name) || !verify_dir_handle(dir) {
        return Err(PublishFail::Other);
    }
    let parent_path = match last_node(dir) {
        Some(node) => &node.path,
        None => return Err(PublishFail::Other),
    };
    let final_path = parent_path.join(name);
    // Idempotency probe: an existing destination makes the publish a no-op.
    // The hard-link below is the authoritative no-clobber publication step.
    if std::fs::symlink_metadata(&final_path).is_ok() {
        return Ok(PublishOutcome::AlreadyExists);
    }
    static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp_path = parent_path.join(format!(".{name}.{}.{sequence}.tmp", process::id()));
    let temp_name = temp_path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default();
    if !component_lookup_ok(temp_name) {
        return Err(PublishFail::Other);
    }
    let write_result = (|| -> io::Result<()> {
        use std::io::Write;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&temp_path)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if write_result.is_err() {
        let _removed = std::fs::remove_file(&temp_path);
        return Err(PublishFail::Other);
    }
    let link_result = std::fs::hard_link(&temp_path, &final_path);
    let cleanup_ok = std::fs::remove_file(&temp_path).is_ok() && verify_dir_handle(dir);
    match link_result {
        Ok(()) if cleanup_ok => Ok(PublishOutcome::Created),
        Ok(()) => {
            // Only remove a destination this call actually created.
            let _ = std::fs::remove_file(&final_path);
            Err(PublishFail::Other)
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if cleanup_ok {
                Ok(PublishOutcome::AlreadyExists)
            } else {
                Err(PublishFail::Other)
            }
        }
        Err(_) => Err(PublishFail::Other),
    }
}

pub(crate) fn child_name_lookup_ok(name: &str) -> bool {
    component_lookup_ok(name)
}

pub(crate) fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    canonicalize_checked(path)
}

pub(crate) fn external_absolute_path_ok(path: &Path) -> bool {
    path_components_ok(path)
}

pub(crate) fn lexical_normalize(path: &Path) -> PathBuf {
    let mut prefix: Option<OsString> = None;
    let mut rooted = false;
    let mut stack: Vec<OsString> = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(part) => prefix = Some(part.as_os_str().to_os_string()),
            Component::RootDir => rooted = true,
            Component::CurDir => {}
            Component::ParentDir => {
                let _ = stack.pop();
            }
            Component::Normal(part) => stack.push(part.to_os_string()),
        }
    }
    let mut normalized = PathBuf::new();
    if let Some(prefix) = prefix {
        normalized.push(prefix);
    }
    if rooted {
        normalized.push("\\");
    }
    for part in stack {
        normalized.push(part);
    }
    if normalized.as_os_str().is_empty() {
        PathBuf::from("\\")
    } else {
        normalized
    }
}

pub(crate) fn path_within(path: &Path, root: &Path) -> bool {
    let path = path_key(path);
    let root = path_key(root);
    if path == root {
        return true;
    }
    if root.ends_with('\\') {
        path.starts_with(&root)
    } else {
        path.strip_prefix(&root)
            .is_some_and(|rest| rest.starts_with('\\'))
    }
}

pub(crate) fn same_path(left: &Path, right: &Path) -> bool {
    path_key(left) == path_key(right)
}

pub(crate) fn has_dangling_symlink(path: &Path) -> bool {
    let mut prefix = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(part) => prefix.push(part.as_os_str()),
            Component::RootDir => prefix.push("\\"),
            Component::CurDir => prefix.push("."),
            Component::ParentDir => prefix.push(".."),
            Component::Normal(part) => prefix.push(part),
        }
        let Ok(metadata) = std::fs::symlink_metadata(&prefix) else {
            return false;
        };
        if metadata_has_reparse_point(&metadata)
            && std::fs::metadata(&prefix)
                .err()
                .is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
        {
            return true;
        }
    }
    false
}

pub(crate) fn resolve_program(path: &Path) -> Option<PathBuf> {
    if !path_components_ok(path) {
        return None;
    }
    let canonical = canonicalize_checked(path).ok()?;
    if path_key(&canonical) != path_key(path) {
        return None;
    }
    let name = canonical.file_name()?.to_str()?;
    if !name.to_ascii_lowercase().ends_with(".exe") {
        return None;
    }
    let handle = open_file_path(&canonical).ok()?;
    handle.is_regular().then_some(canonical)
}

pub(crate) fn case_insensitive_filenames() -> bool {
    true
}

pub(crate) fn spawn_probe(command: &mut std::process::Command) -> io::Result<std::process::Child> {
    command.spawn()
}

pub(crate) fn probe_wait_finished(
    child: &mut std::process::Child,
    _pid: u32,
    start: std::time::Instant,
    timeout: std::time::Duration,
) -> bool {
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) if start.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) | Err(_) => return false,
        }
    }
}

const TASKKILL: &str = "C:\\Windows\\System32\\taskkill.exe";

fn wait_child_bounded(child: &mut Child, timeout: Duration) -> Option<ExitStatus> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if start.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) | Err(_) => return None,
        }
    }
}

pub(crate) fn kill_probe_tree(child: &mut Child, pid: u32) -> Option<ExitStatus> {
    // `taskkill /T /F` is the reviewed temporary process-tree cleanup:
    // literal System32 path, fixed numeric PID argument, no shell, cleared
    // environment, system working directory, bounded helper wait. The live
    // `Child` handle keeps the PID reserved while we signal. If the helper is
    // unavailable or fails, the direct child is killed and cleanup uncertainty
    // is reported as `None` to the caller (fail closed).
    let mut taskkill_ok = false;
    if let Ok(mut helper) = Command::new(TASKKILL)
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .env_clear()
        .env("SystemRoot", "C:\\Windows")
        .current_dir("C:\\Windows\\System32")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(status) = wait_child_bounded(&mut helper, Duration::from_secs(2)) {
            taskkill_ok = status.success();
        } else {
            let _killed = helper.kill();
            let _ = wait_child_bounded(&mut helper, Duration::from_millis(500));
        }
    }
    if let Some(status) = child.try_wait().ok().flatten() {
        return Some(status);
    }
    if !taskkill_ok {
        let _killed = child.kill();
    }
    wait_child_bounded(child, Duration::from_secs(2))
}

pub(crate) fn probe_scratch_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Temp"));
    }
    if let Some(temp) = std::env::var_os("TEMP") {
        roots.push(PathBuf::from(temp));
    }
    roots.push(PathBuf::from("C:\\Temp"));
    roots
}

pub(crate) fn probe_scratch_parent_trusted(parent: &Path) -> bool {
    // Windows scratch policy: existing directory; uid/mode checks are
    // Unix-only. Git markers and project containment are checked by the
    // caller; the writable probe-file check runs when creating the TempDir.
    parent.is_dir()
}

pub(crate) fn probe_env_path() -> &'static str {
    "C:\\Windows\\System32;C:\\Windows"
}

pub(crate) fn cli_executable_suffix() -> &'static str {
    ".exe"
}

pub(crate) fn cli_candidate_dirs(home: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![home.join(".local/bin"), home.join(".opencode/bin")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Programs"));
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        dirs.push(PathBuf::from(program_files));
    }
    if let Some(program_files_x86) = std::env::var_os("ProgramFiles(x86)") {
        dirs.push(PathBuf::from(program_files_x86));
    }
    dirs
}

const GIT_CANDIDATES: [&str; 4] = [
    "C:\\Program Files\\Git\\cmd\\git.exe",
    "C:\\Program Files\\Git\\bin\\git.exe",
    "C:\\Program Files (x86)\\Git\\cmd\\git.exe",
    "C:\\Program Files (x86)\\Git\\bin\\git.exe",
];

fn trusted_executable(candidate: &Path, project: Option<&Path>) -> Option<PathBuf> {
    let canonical = resolve_program(candidate)?;
    if project.is_some_and(|project| path_within(&canonical, project)) {
        return None;
    }
    Some(canonical)
}

pub(crate) fn git_binary(project: Option<&Path>) -> Result<PathBuf, ()> {
    for candidate in GIT_CANDIDATES {
        if let Some(found) = trusted_executable(Path::new(candidate), project) {
            return Ok(found);
        }
    }
    // PATH scan performed without spawning `where`: each entry and candidate
    // must be drive-letter absolute, non-reparse and canonical; return the
    // verified canonical path that is actually spawned.
    if let Some(path_value) = std::env::var_os("PATH") {
        for entry in std::env::split_paths(&path_value) {
            let candidate = entry.join("git.exe");
            if let Some(found) = trusted_executable(&candidate, project) {
                return Ok(found);
            }
        }
    }
    Err(())
}

pub(crate) fn git_env_path() -> &'static str {
    "C:\\Windows\\System32;C:\\Windows;C:\\Program Files\\Git\\cmd"
}

pub(crate) fn git_null_device() -> &'static str {
    "NUL"
}

pub(crate) fn os_string_from_output(bytes: &[u8]) -> OsString {
    // Git for Windows emits UTF-8 (core.quotepath aside); lossy keeps valid
    // paths intact and fails closed later on identity checks.
    OsString::from(String::from_utf8_lossy(bytes).into_owned())
}

pub(crate) fn python_candidates(project: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    const VERSIONS: [&str; 6] = ["313", "312", "311", "310", "39", "38"];
    for version in VERSIONS {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(
                PathBuf::from(local)
                    .join("Programs")
                    .join("Python")
                    .join(format!("Python{version}"))
                    .join("python.exe"),
            );
        }
        candidates.push(
            PathBuf::from("C:\\Program Files")
                .join(format!("Python{version}"))
                .join("python.exe"),
        );
    }
    candidates
        .into_iter()
        .filter_map(|candidate| trusted_executable(&candidate, project))
        .collect()
}

pub(crate) fn adapter_env_path() -> &'static str {
    "C:\\Windows\\System32;C:\\Windows"
}

pub(crate) fn home_dir() -> Result<PathBuf, ()> {
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        if is_drive_absolute_path(&home) && home.is_dir() {
            return Ok(home);
        }
    }
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .filter(|path| is_drive_absolute_path(path) && path.is_dir())
        .ok_or(())
}

pub(crate) fn config_root(home: &Path) -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        let xdg = PathBuf::from(xdg);
        if is_drive_absolute_path(&xdg) {
            return xdg;
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let appdata = PathBuf::from(appdata);
        if is_drive_absolute_path(&appdata) {
            return appdata;
        }
    }
    home.join("AppData").join("Roaming")
}

pub(crate) fn legacy_config_root(_home: &Path) -> Option<PathBuf> {
    // The old `agy-collab/` fallback is a Unix deployment artifact.
    None
}

pub(crate) fn custom_dir_components(dir: &Path) -> Result<Vec<OsString>, ()> {
    let text = dir.to_str().ok_or(())?;
    if !raw_components_ok(text) {
        return Err(());
    }
    let mut components = Vec::new();
    for component in dir.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => {}
            Component::Normal(part) => {
                if !component_lookup_ok_os(part) {
                    return Err(());
                }
                components.push(part.to_os_string());
            }
            _ => return Err(()),
        }
    }
    Ok(components)
}

pub(crate) fn name_sort_key(name: &OsStr) -> Vec<u8> {
    name.to_string_lossy().to_lowercase().into_bytes()
}

pub(crate) fn read_file_at_path(path: &Path) -> io::Result<Vec<u8>> {
    if !path_components_ok(path) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid path"));
    }
    let mut handle = open_file_path(path).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "path is not canonical or contains a reparse point",
        )
    })?;
    file_read_to_end(&mut handle)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn rejects_ads_reserved_separators_and_superscript_devices() {
        for bad in [
            "CON", "NUL.txt", "COM1", "COM¹", "LPT²", "CONIN$", "CONOUT$", "a:b", "a/b", "a\\b",
            "trail.", "trail ", "..",
        ] {
            assert!(!component_lookup_ok_os(OsStr::new(bad)), "accepted {bad:?}");
        }
        assert!(component_lookup_ok_os(OsStr::new("中文 项目")));
        assert!(component_lookup_ok_os(OsStr::new("normal-file.toml")));
    }

    #[test]
    fn rejects_raw_dot_and_external_namespace_paths() {
        for bad in [
            r"relative\dir",
            r"\\server\share\dir",
            r"\\?\C:\dir",
            r"C:\dir\.\child",
            r"C:\dir\..\child",
            r"C:\dir\CON",
            r"C:\dir\file:stream",
        ] {
            assert!(!path_components_ok(Path::new(bad)), "accepted {bad}");
        }
        assert!(path_components_ok(Path::new(r"C:\Users\测试 项目")));
    }

    #[test]
    fn lexical_normalize_preserves_drive_and_root() {
        let normalized = lexical_normalize(Path::new(r"C:\Users\x\..\y"));
        assert_eq!(normalized, PathBuf::from(r"C:\y"));
        assert!(same_path(
            &lexical_normalize(Path::new(r"c:/Users/Y")),
            Path::new(r"C:\users\y")
        ));
        assert!(path_within(
            Path::new(r"C:\Work\Proj"),
            Path::new(r"c:\work")
        ));
        assert!(!path_within(
            Path::new(r"C:\Work\Proj2"),
            Path::new(r"c:\work\proj")
        ));
    }

    #[test]
    fn publish_file_is_no_clobber_and_leaves_no_temp_files() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = open_dir(temp.path()).expect("open dir");
        assert_eq!(
            publish_file(&dir, "project.toml", b"first").expect("publish"),
            PublishOutcome::Created
        );
        assert_eq!(
            publish_file(&dir, "project.toml", b"second").expect("publish"),
            PublishOutcome::AlreadyExists
        );
        let handle = open_file_child(&dir, OsStr::new("project.toml")).expect("open");
        let mut handle = handle;
        assert_eq!(file_read_to_end(&mut handle).expect("read"), b"first");
        let names = dir_names(&dir).expect("names");
        assert_eq!(names, vec![OsString::from("project.toml")]);
    }
}
