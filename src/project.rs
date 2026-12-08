use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::read_text;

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
    pub root: PathBuf,
    pub git_common_dir: Option<PathBuf>,
    pub revision: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    schema: u32,
    project_id: String,
    worktree: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    validation: Option<Validation>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Validation {
    #[serde(default)]
    test_commands: Vec<Vec<String>>,
    #[serde(default)]
    requires_hpc: bool,
}

impl Project {
    pub fn discover() -> Result<Self, Error> {
        let cwd = env::current_dir()
            .and_then(fs::canonicalize)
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
        let paths = git(
            &cwd,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--show-toplevel",
                "--git-common-dir",
            ],
        )?;
        let text = std::str::from_utf8(&paths.stdout).map_err(|_| Error::Git)?;
        let mut lines = text.lines();
        let (Some(root), Some(common), None) = (lines.next(), lines.next(), lines.next()) else {
            return Err(Error::Git);
        };
        if !paths.status.success()
            || !Path::new(root).is_absolute()
            || !Path::new(common).is_absolute()
        {
            return Err(Error::Git);
        }
        let root = fs::canonicalize(root).map_err(|_| Error::Git)?;
        let common = fs::canonicalize(common).map_err(|_| Error::Git)?;
        if !cwd.starts_with(&root) || !common.is_dir() {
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
        Self {
            id: format!("{:x}", digest.finalize()),
            root,
            git_common_dir,
            revision,
        }
    }

    fn directory(&self) -> PathBuf {
        self.root.join(".agycollab")
    }

    pub fn configured(&self) -> Result<bool, Error> {
        let dir = self.directory();
        match fs::symlink_metadata(&dir) {
            Ok(metadata) if metadata.is_dir() => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            _ => return Err(Error::Path),
        }
        let path = dir.join("project.toml");
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            _ => return Err(Error::Path),
        }
        let text = read_text(&path).map_err(|_| Error::Config)?;
        let metadata: Metadata = toml::from_str(&text).map_err(|_| Error::Config)?;
        if metadata.schema != 1 || metadata.project_id != self.id || metadata.worktree != self.root
        {
            return Err(Error::Config);
        }
        Ok(true)
    }

    pub fn init(&self) -> Result<bool, Error> {
        if self.configured()? {
            return Ok(false);
        }
        let dir = self.directory();
        if let Err(error) = fs::create_dir(&dir)
            && error.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(Error::Write);
        }
        if self.configured()? {
            return Ok(false);
        }
        let text = toml::to_string(&Metadata {
            schema: 1,
            project_id: self.id.clone(),
            worktree: self.root.clone(),
            validation: None,
        })
        .map_err(|_| Error::Config)?;
        let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(|_| Error::Write)?;
        file.write_all(text.as_bytes())
            .and_then(|()| file.as_file().sync_all())
            .map_err(|_| Error::Write)?;
        match file.persist_noclobber(dir.join("project.toml")) {
            Ok(_) => Ok(true),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                if self.configured()? {
                    Ok(false)
                } else {
                    Err(Error::Write)
                }
            }
            Err(_) => Err(Error::Write),
        }
    }
}

fn git(root: &Path, args: &[&str]) -> Result<Output, Error> {
    let path = env::var_os("PATH").ok_or(Error::Git)?;
    let path = env::join_paths(
        env::split_paths(&path).filter(|dir| dir.is_absolute() && !dir.starts_with(root)),
    )
    .map_err(|_| Error::Git)?;
    Command::new("git")
        .env_clear()
        .env("PATH", path)
        .env("LC_ALL", "C")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .current_dir(root)
        .stdin(Stdio::null())
        .args(args)
        .output()
        .map_err(|_| Error::Git)
}
