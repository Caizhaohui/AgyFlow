use std::{
    fs::File,
    io::Write,
    os::fd::OwnedFd,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use rustix::{
    fs::{AtFlags, Mode, OFlags, fsync, linkat, mkdirat, open, openat, unlinkat},
    io::Errno,
};
use serde::{Deserialize, Serialize};

use crate::{
    config::read_file,
    project::{Error, Project},
};

const DIRECTORY: &str = ".agyflow";
const LEGACY_DIRECTORY: &str = ".agycollab";
const CONFIG: &str = "project.toml";
const DIR_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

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
    pub fn configured(&self) -> Result<bool, Error> {
        let root = open(&self.root, DIR_FLAGS, Mode::empty()).map_err(|_| Error::Path)?;
        if let Some(dir) = metadata_dir(&root, DIRECTORY)?
            && self.read_metadata(&dir)?.is_some()
        {
            return Ok(true);
        }
        let Some(legacy_dir) = metadata_dir(&root, LEGACY_DIRECTORY)? else {
            return Ok(false);
        };
        Ok(self.read_metadata(&legacy_dir)?.is_some())
    }

    pub fn init(&self) -> Result<bool, Error> {
        let root = open(&self.root, DIR_FLAGS, Mode::empty()).map_err(|_| Error::Path)?;
        if let Err(error) = mkdirat(&root, DIRECTORY, Mode::RWXU)
            && error != Errno::EXIST
        {
            return Err(Error::Write);
        }
        let dir = metadata_dir(&root, DIRECTORY)?.ok_or(Error::Path)?;
        if self.read_metadata(&dir)?.is_some() {
            return Ok(false);
        }
        let legacy = match metadata_dir(&root, LEGACY_DIRECTORY)? {
            Some(legacy_dir) => self.read_metadata(&legacy_dir)?,
            None => None,
        };
        let data = match legacy {
            Some(data) => data,
            None => toml::to_string(&Metadata {
                schema: 1,
                project_id: self.id.clone(),
                worktree: self.root.clone(),
                validation: None,
            })
            .map_err(|_| Error::Config)?,
        };
        if publish(&dir, data.as_bytes())? {
            fsync(&root).map_err(|_| Error::Write)?;
            return Ok(true);
        }
        if self.read_metadata(&dir)?.is_some() {
            Ok(false)
        } else {
            Err(Error::Write)
        }
    }

    fn read_metadata(&self, dir: &OwnedFd) -> Result<Option<String>, Error> {
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let file = match openat(dir, CONFIG, flags, Mode::empty()) {
            Ok(fd) => File::from(fd),
            Err(Errno::NOENT) => return Ok(None),
            Err(_) => return Err(Error::Path),
        };
        let data = read_file(file).map_err(|_| Error::Config)?;
        let stored: Metadata = toml::from_str(&data).map_err(|_| Error::Config)?;
        if stored.schema != 1 || stored.project_id != self.id || stored.worktree != self.root {
            return Err(Error::Config);
        }
        Ok(Some(data))
    }
}

fn metadata_dir(root: &OwnedFd, name: &str) -> Result<Option<OwnedFd>, Error> {
    match openat(root, name, DIR_FLAGS, Mode::empty()) {
        Ok(fd) => Ok(Some(fd)),
        Err(Errno::NOENT) => Ok(None),
        Err(_) => Err(Error::Path),
    }
}

fn publish(dir: &OwnedFd, data: &[u8]) -> Result<bool, Error> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let name = format!(".project.{}.{sequence}.tmp", std::process::id());
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC;
    let fd =
        openat(dir, name.as_str(), flags, Mode::RUSR | Mode::WUSR).map_err(|_| Error::Write)?;
    let mut file = File::from(fd);
    let result = file
        .write_all(data)
        .and_then(|()| file.sync_all())
        .map_err(|_| Error::Write)
        .and_then(
            |()| match linkat(dir, name.as_str(), dir, CONFIG, AtFlags::empty()) {
                Ok(()) => Ok(true),
                Err(Errno::EXIST) => Ok(false),
                Err(_) => Err(Error::Write),
            },
        );
    unlinkat(dir, name.as_str(), AtFlags::empty()).map_err(|_| Error::Write)?;
    fsync(dir).map_err(|_| Error::Write)?;
    result
}
