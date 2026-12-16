#![allow(dead_code)]
//! Unix backend: thin wrapper over the existing rustix openat machinery.
//! Directory opens walk component-wise from `/` with `O_DIRECTORY|O_NOFOLLOW`
//! so no ancestor can be a symlink (identical to the original dirfd chain).

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::fd::AsFd;
use std::path::{Component, Path, PathBuf};
use std::process::{self, ExitStatus};
use std::time::Duration;

use rustix::fs::{AtFlags, Mode, OFlags, fsync, linkat, mkdirat, open, openat, unlinkat};
use rustix::io::Errno;

use super::{OpenFail, PublishFail, PublishOutcome};

pub struct DirHandle(pub(crate) File);

pub struct FileHandle(pub(crate) File);

pub enum CreateFail {
    Exists,
    Other,
}

const DIR_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);
const FILE_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

fn map_open(error: Errno) -> OpenFail {
    if error == Errno::NOENT {
        OpenFail::Missing
    } else {
        OpenFail::Other
    }
}

fn file_from_fd(fd: OwnedFd) -> File {
    File::from(fd)
}

// `OwnedFd` alias for readability.
type OwnedFd = rustix::fd::OwnedFd;

pub(crate) fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    std::fs::canonicalize(path)
}

pub(crate) fn external_absolute_path_ok(path: &Path) -> bool {
    path.is_absolute()
}

pub(crate) fn lexical_normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::RootDir => normalized.push("/"),
            Component::CurDir => {}
            Component::ParentDir => {
                if normalized != Path::new("/") {
                    normalized.pop();
                }
            }
            Component::Normal(part) => normalized.push(part),
            Component::Prefix(_) => {}
        }
    }
    if normalized.as_os_str().is_empty() {
        PathBuf::from("/")
    } else {
        normalized
    }
}

pub(crate) fn path_within(path: &Path, root: &Path) -> bool {
    path.starts_with(root)
}

pub(crate) fn same_path(left: &Path, right: &Path) -> bool {
    left == right
}

pub(crate) fn resolve_program(path: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let canonical = std::fs::canonicalize(path).ok()?;
    let metadata = std::fs::metadata(&canonical).ok()?;
    (metadata.is_file() && metadata.permissions().mode() & 0o111 != 0).then_some(canonical)
}

pub(crate) fn case_insensitive_filenames() -> bool {
    false
}

pub(crate) fn has_dangling_symlink(path: &Path) -> bool {
    let mut prefix = PathBuf::from("/");
    for component in path.components() {
        match component {
            Component::RootDir => continue,
            Component::CurDir => prefix.push("."),
            Component::ParentDir => prefix.push(".."),
            Component::Normal(part) => prefix.push(part),
            Component::Prefix(_) => return false,
        }
        let Ok(metadata) = std::fs::symlink_metadata(&prefix) else {
            return false;
        };
        if metadata.file_type().is_symlink()
            && std::fs::metadata(&prefix)
                .err()
                .is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
        {
            return true;
        }
    }
    false
}

pub(crate) fn open_dir(path: &Path) -> Result<DirHandle, OpenFail> {
    let mut current = open(Path::new("/"), DIR_FLAGS, Mode::empty())
        .map(|fd| DirHandle(file_from_fd(fd)))
        .map_err(map_open)?;
    for component in path.components().skip(1) {
        let name: OsString = component.as_os_str().to_os_string();
        current = match openat(current.0.as_fd(), &name, DIR_FLAGS, Mode::empty()) {
            Ok(fd) => DirHandle(file_from_fd(fd)),
            Err(Errno::NOENT) => return Err(OpenFail::Missing),
            Err(_) => return Err(OpenFail::Other),
        };
    }
    Ok(current)
}

pub(crate) fn open_dir_child(parent: &DirHandle, name: &OsStr) -> Result<DirHandle, OpenFail> {
    openat(parent.0.as_fd(), name, DIR_FLAGS, Mode::empty())
        .map(|fd| DirHandle(file_from_fd(fd)))
        .map_err(map_open)
}

pub(crate) fn open_file_child(parent: &DirHandle, name: &OsStr) -> Result<FileHandle, OpenFail> {
    openat(parent.0.as_fd(), name, FILE_FLAGS, Mode::empty())
        .map(|fd| FileHandle(file_from_fd(fd)))
        .map_err(map_open)
}

pub(crate) fn open_file_path(path: &Path) -> Result<FileHandle, OpenFail> {
    open(path, FILE_FLAGS, Mode::empty())
        .map(|fd| FileHandle(file_from_fd(fd)))
        .map_err(map_open)
}

pub(crate) fn dir_is_dir(dir: &DirHandle) -> bool {
    dir.0
        .metadata()
        .map(|metadata| metadata.is_dir())
        .unwrap_or(false)
}

pub(crate) fn file_is_regular(file: &FileHandle) -> bool {
    file.0
        .metadata()
        .map(|metadata| metadata.is_file())
        .unwrap_or(false)
}

pub(crate) fn file_len(file: &FileHandle) -> io::Result<u64> {
    Ok(file.0.metadata()?.len())
}

pub(crate) fn file_read_to_end(file: &mut FileHandle) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    file.0.read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn dir_names(dir: &DirHandle) -> io::Result<Vec<OsString>> {
    let directory = rustix::fs::Dir::read_from(&dir.0)?;
    let mut names = Vec::new();
    for entry in directory {
        let entry = entry.map_err(io::Error::other)?;
        let bytes = entry.file_name().to_bytes();
        if bytes == b"." || bytes == b".." {
            continue;
        }
        names.push(os_string_from_bytes(bytes.to_vec()));
    }
    Ok(names)
}

pub(crate) fn dir_create_child(dir: &DirHandle, name: &str) -> Result<(), CreateFail> {
    match mkdirat(dir.0.as_fd(), name, Mode::RWXU) {
        Ok(()) => Ok(()),
        Err(Errno::EXIST) => Err(CreateFail::Exists),
        Err(_) => Err(CreateFail::Other),
    }
}

pub(crate) fn dir_sync(dir: &DirHandle) -> io::Result<()> {
    fsync(dir.0.as_fd()).map_err(io::Error::other)
}

pub(crate) fn dir_path(dir: &DirHandle) -> Option<&Path> {
    let _ = dir;
    None
}

pub(crate) fn publish_file(
    dir: &DirHandle,
    name: &str,
    bytes: &[u8],
) -> Result<PublishOutcome, PublishFail> {
    use std::io::Write;
    static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp_name = format!(".{name}.{}.{sequence}.tmp", process::id());
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC;
    let fd = openat(
        dir.0.as_fd(),
        temp_name.as_str(),
        flags,
        Mode::RUSR | Mode::WUSR,
    )
    .map_err(|_| PublishFail::Other)?;
    let mut file = file_from_fd(fd);
    let result = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| PublishFail::Other)
        .and_then(|()| {
            match linkat(
                dir.0.as_fd(),
                temp_name.as_str(),
                dir.0.as_fd(),
                name,
                AtFlags::empty(),
            ) {
                Ok(()) => Ok(PublishOutcome::Created),
                Err(Errno::EXIST) => Ok(PublishOutcome::AlreadyExists),
                Err(_) => Err(PublishFail::Other),
            }
        });
    unlinkat(dir.0.as_fd(), temp_name.as_str(), AtFlags::empty())
        .map_err(|_| PublishFail::Other)?;
    fsync(dir.0.as_fd()).map_err(|_| PublishFail::Other)?;
    result
}

pub(crate) fn child_name_lookup_ok(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('\0')
}

pub(crate) fn spawn_probe(command: &mut std::process::Command) -> io::Result<std::process::Child> {
    use std::os::unix::process::CommandExt;
    command.process_group(0).spawn()
}

pub(crate) fn probe_wait_finished(
    _child: &mut std::process::Child,
    pid: u32,
    start: std::time::Instant,
    timeout: std::time::Duration,
) -> bool {
    let Some(pid) = rustix::process::Pid::from_raw(pid as i32) else {
        return false;
    };
    let options = rustix::process::WaitIdOptions::EXITED
        | rustix::process::WaitIdOptions::NOHANG
        | rustix::process::WaitIdOptions::NOWAIT;
    loop {
        match rustix::process::waitid(rustix::process::WaitId::Pid(pid), options) {
            Ok(Some(_)) => return true,
            Ok(None) | Err(Errno::INTR) if start.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) | Err(_) => return false,
        }
    }
}

pub(crate) fn kill_probe_tree(child: &mut std::process::Child, pid: u32) -> Option<ExitStatus> {
    if let Some(pid) = rustix::process::Pid::from_raw(pid as i32) {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    }
    child.wait().ok()
}

pub(crate) fn probe_scratch_roots() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/tmp/opencode"),
        PathBuf::from("/tmp"),
        PathBuf::from("/var/tmp"),
    ]
}

fn probe_scratch_parent_trusted_unix(parent: &Path, current_uid: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    parent.ancestors().all(|directory| {
        let Ok(metadata) = std::fs::symlink_metadata(directory) else {
            return false;
        };
        let mode = metadata.mode();
        let owned_private =
            (metadata.uid() == 0 || metadata.uid() == current_uid) && mode & 0o022 == 0;
        let root_sticky = metadata.uid() == 0 && mode & 0o1002 == 0o1002;
        metadata.is_dir() && (owned_private || root_sticky)
    })
}

pub(crate) fn probe_scratch_parent_trusted(parent: &Path) -> bool {
    let current_uid = rustix::process::geteuid().as_raw();
    probe_scratch_parent_trusted_unix(parent, current_uid)
}

pub(crate) fn probe_env_path() -> &'static str {
    "/usr/bin:/bin"
}

pub(crate) fn cli_executable_suffix() -> &'static str {
    ""
}

pub(crate) fn cli_candidate_dirs(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".local/bin"),
        home.join(".opencode/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/opt/homebrew/bin"),
    ]
}

pub(crate) fn git_binary(project: Option<&Path>) -> Result<PathBuf, ()> {
    const CANDIDATES: [&str; 4] = [
        "/usr/bin/git",
        "/bin/git",
        "/usr/local/bin/git",
        "/opt/homebrew/bin/git",
    ];
    CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|candidate| {
            std::fs::canonicalize(candidate)
                .map(|canonical| {
                    canonical.is_file()
                        && project
                            .map(|project| !canonical.starts_with(project))
                            .unwrap_or(true)
                })
                .unwrap_or(false)
        })
        .ok_or(())
}

pub(crate) fn git_env_path() -> &'static str {
    "/usr/bin:/bin"
}

pub(crate) fn git_null_device() -> &'static str {
    "/dev/null"
}

pub(crate) fn os_string_from_output(bytes: &[u8]) -> OsString {
    os_string_from_bytes(bytes.to_vec())
}

pub(crate) fn python_candidates(project: Option<&Path>) -> Vec<PathBuf> {
    const CANDIDATES: [&str; 3] = ["/usr/bin/python3", "/usr/local/bin/python3", "/bin/python3"];
    CANDIDATES
        .iter()
        .map(PathBuf::from)
        .filter(|candidate| {
            std::fs::canonicalize(candidate)
                .map(|canonical| {
                    canonical.is_file()
                        && project
                            .map(|project| !canonical.starts_with(project))
                            .unwrap_or(true)
                })
                .unwrap_or(false)
        })
        .collect()
}

pub(crate) fn adapter_env_path() -> &'static str {
    "/usr/bin:/bin"
}

pub(crate) fn home_dir() -> Result<PathBuf, ()> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir())
        .ok_or(())
}

pub(crate) fn config_root(home: &Path) -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
}

pub(crate) fn legacy_config_root(home: &Path) -> Option<PathBuf> {
    Some(home.join(".config"))
}

pub(crate) fn custom_dir_components(dir: &Path) -> Result<Vec<OsString>, ()> {
    use std::os::unix::ffi::OsStrExt;
    let raw = dir.as_os_str().as_bytes();
    if raw.first() != Some(&b'/') || raw.contains(&0) {
        return Err(());
    }
    let mut components = Vec::new();
    for segment in raw.split(|byte| *byte == b'/').skip(1) {
        if segment.is_empty() {
            continue;
        }
        if segment == b"." || segment == b".." {
            return Err(());
        }
        components.push(os_string_from_bytes(segment.to_vec()));
    }
    Ok(components)
}

pub(crate) fn name_sort_key(name: &OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    name.as_bytes().to_vec()
}

pub(crate) fn read_file_at_path(path: &Path) -> io::Result<Vec<u8>> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let mut file = FileHandle(file_from_fd(
        open(path, flags, Mode::empty()).map_err(map_io)?,
    ));
    let metadata = file.0.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a regular file",
        ));
    }
    file_read_to_end(&mut file)
}

fn map_io(error: Errno) -> io::Error {
    io::Error::other(error)
}

fn os_string_from_bytes(bytes: Vec<u8>) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(bytes)
}
