use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::Duration,
};

use crate::{platform, process};

use serde::{Serialize, Serializer};
use sha2::{Digest, Sha256};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("unable to resolve project directory")]
    Directory,
    #[error("Git worktree identity unavailable")]
    Git,
    #[error("project metadata must be a real directory and a regular file")]
    Path,
    #[error(
        "project configuration is invalid, contains unknown fields, or belongs to another worktree"
    )]
    Config,
    #[error("unable to create project configuration")]
    Write,
}

#[derive(Serialize)]
pub struct Project {
    pub id: String,
    /// Internal §4.2 worktree identity; not part of the serialized project
    /// envelope so existing `status`/`doctor`/`start`/`resume` output stays
    /// byte-compatible when no Profile is selected.
    #[serde(skip)]
    pub worktree_id: String,
    #[serde(serialize_with = "serialize_path")]
    pub root: PathBuf,
    #[serde(serialize_with = "serialize_optional_path")]
    pub git_common_dir: Option<PathBuf>,
    pub revision: Option<String>,
}

/// JSON cannot carry arbitrary filesystem bytes; render a lossy label while
/// the raw bytes still feed `worktree_id` and all path comparisons.
pub(crate) fn serialize_path<S>(path: &Path, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(&path.to_string_lossy())
}

pub(crate) fn serialize_optional_path<S>(
    path: &Option<PathBuf>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    match path {
        Some(path) => serializer.serialize_some(&path.to_string_lossy()),
        None => serializer.serialize_none(),
    }
}

impl Project {
    pub fn discover() -> Result<Self, Error> {
        let cwd = env::current_dir()
            .and_then(|path| platform::canonicalize(&path))
            .map_err(|_| Error::Directory)?;
        let inspection = git(&cwd, &["rev-parse", "--is-inside-work-tree"])?;
        if !inspection.status.success() {
            let no_repo = inspection
                .stderr
                .starts_with(b"fatal: not a git repository")
                && cwd.ancestors().all(|dir| {
                    fs::symlink_metadata(dir.join(".git"))
                        .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
                });
            if no_repo {
                return Ok(Self::from_parts(cwd, None, None));
            }
            return Err(Error::Git);
        }
        if inspection.stdout != b"true\n" {
            return Err(Error::Git);
        }
        let root = git_path(
            &cwd,
            &["rev-parse", "--path-format=absolute", "--show-toplevel"],
        )?;
        let common = git_path(
            &cwd,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?;
        let root = platform::canonicalize(&root).map_err(|_| Error::Git)?;
        let common = platform::canonicalize(&common).map_err(|_| Error::Git)?;
        if !platform::path_within(&cwd, &root) || !common.is_dir() {
            return Err(Error::Git);
        }
        let head = git(&root, &["rev-parse", "--verify", "HEAD"])?;
        let revision = if head.status.success() {
            let value = std::str::from_utf8(&head.stdout)
                .map_err(|_| Error::Git)?
                .trim();
            if !matches!(value.len(), 40 | 64)
                || !value.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err(Error::Git);
            }
            Some(value.to_owned())
        } else {
            None
        };
        Ok(Self::from_parts(root, Some(common), revision))
    }

    fn from_parts(
        root: PathBuf,
        git_common_dir: Option<PathBuf>,
        revision: Option<String>,
    ) -> Self {
        let (domain, path) = match &git_common_dir {
            Some(dir) => ("git", dir),
            None => ("directory", &root),
        };
        let mut digest = Sha256::new();
        digest.update(b"agy-collab/project/v1\0");
        digest.update(domain.as_bytes());
        digest.update(b"\0");
        digest.update(path.as_os_str().as_encoded_bytes());
        let worktree_id = Self::derive_worktree_id(&root);
        Self {
            id: format!("{:x}", digest.finalize()),
            worktree_id,
            root,
            git_common_dir,
            revision,
        }
    }

    /// Shared §4.2 worktree identity: lowercase hex SHA-256 of the domain
    /// prefix followed by the raw bytes of the canonical worktree root.
    pub(crate) fn derive_worktree_id(root: &Path) -> String {
        let mut digest = Sha256::new();
        digest.update(b"agy-collab/worktree/v1\0");
        digest.update(root.as_os_str().as_encoded_bytes());
        format!("{:x}", digest.finalize())
    }
}

fn git_path(root: &Path, args: &[&str]) -> Result<PathBuf, Error> {
    let output = git(root, args)?;
    if !output.status.success() {
        return Err(Error::Git);
    }
    git_path_bytes(&output.stdout).ok_or(Error::Git)
}

/// Decodes one raw Git path output: only the single output terminator newline
/// is removed, embedded newlines and non-UTF-8 bytes are preserved.
fn git_path_bytes(bytes: &[u8]) -> Option<PathBuf> {
    let bytes = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    if bytes.is_empty() {
        return None;
    }
    let value = platform::os_path_from_output(bytes);
    if Path::new(&value).is_absolute() {
        Some(PathBuf::from(value))
    } else {
        None
    }
}

fn git(root: &Path, args: &[&str]) -> Result<Output, Error> {
    let isolate_configuration = env::var_os("AGYFLOW_TEST_ISOLATE_GIT_CONFIG").is_some();
    let mut command = git_command(root, isolate_configuration)?;
    command.args(args);
    process::run_limited(
        &mut command,
        Duration::from_secs(5),
        2 * 1024 * 1024,
        2 * 1024 * 1024,
    )
    .ok_or(Error::Git)
}

pub(crate) fn git_binary(project_root: &Path) -> Result<PathBuf, Error> {
    platform::git_binary(Some(project_root)).map_err(|_| Error::Git)
}

fn git_command(root: &Path, isolate_configuration: bool) -> Result<Command, Error> {
    let mut command = Command::new(git_binary(root)?);
    command
        .env_clear()
        .env("PATH", platform::git_env_path())
        .env("LC_ALL", "C")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .current_dir(root)
        .stdin(Stdio::null());
    if isolate_configuration {
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", platform::git_null_device());
    }
    Ok(command)
}

#[cfg(all(test, unix))]
mod tests {
    use std::ffi::OsStr;

    use super::{Path, git_command};
    use crate::platform;

    #[test]
    fn git_paths_preserve_raw_bytes_and_embedded_newlines() {
        use std::os::unix::ffi::OsStrExt;
        let raw = super::git_path_bytes(b"/tmp/caf\xe9\n").expect("raw path");
        assert_eq!(raw.as_os_str().as_bytes(), b"/tmp/caf\xe9");
        let dotted = super::git_path_bytes(b"/tmp/a\nb\n").expect("newline path");
        assert_eq!(dotted.as_os_str().as_bytes(), b"/tmp/a\nb");
        assert!(super::git_path_bytes(b"relative/path\n").is_none());
        assert!(super::git_path_bytes(b"\n").is_none());
    }

    #[test]
    fn git_configuration_is_isolated_only_for_fixtures() -> Result<(), super::Error> {
        let command = git_command(Path::new("/tmp"), true)?;
        for (name, expected) in [
            ("GIT_CONFIG_NOSYSTEM", "1"),
            ("GIT_CONFIG_GLOBAL", platform::git_null_device()),
        ] {
            assert!(
                command.get_envs().any(|(key, value)| {
                    key == OsStr::new(name) && value == Some(OsStr::new(expected))
                }),
                "missing isolated Git setting {name}"
            );
        }
        let normal_command = git_command(Path::new("/tmp"), false)?;
        assert!(
            normal_command
                .get_envs()
                .all(|(key, _)| key != OsStr::new("GIT_CONFIG_NOSYSTEM")
                    && key != OsStr::new("GIT_CONFIG_GLOBAL"))
        );
        Ok(())
    }
}
