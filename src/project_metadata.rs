//! Project metadata (`.agyflow/project.toml`) via the platform PAL:
//! component-wise secure opens, exclusive no-clobber publication (Unix
//! hard-link trick; Windows exclusive-create probe + temp/rename) and dir
//! sync. Identity rules are unchanged: `project_id` must match and
//! `worktree` must equal the canonical worktree root.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{
    platform,
    project::{Error, Project},
};

const DIRECTORY: &str = ".agyflow";
const LEGACY_DIRECTORY: &str = ".agycollab";
const CONFIG: &str = "project.toml";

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
        let root = platform::open_dir(&self.root).map_err(|_| Error::Path)?;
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
        let root = platform::open_dir(&self.root).map_err(|_| Error::Path)?;
        if let Err(platform::CreateFail::Other) = platform::create_dir_child(&root, DIRECTORY) {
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
        match platform::publish_file(&dir, CONFIG, data.as_bytes()) {
            Ok(platform::PublishOutcome::Created) => {
                dir.sync().map_err(|_| Error::Write)?;
                root.sync().map_err(|_| Error::Write)?;
                Ok(true)
            }
            Ok(platform::PublishOutcome::AlreadyExists) => {
                if self.read_metadata(&dir)?.is_some() {
                    Ok(false)
                } else {
                    Err(Error::Write)
                }
            }
            Err(_) => Err(Error::Write),
        }
    }

    fn read_metadata(&self, dir: &platform::DirHandle) -> Result<Option<String>, Error> {
        let mut file = match platform::open_file_child(dir, std::ffi::OsStr::new(CONFIG)) {
            Ok(file) => file,
            Err(platform::OpenFail::Missing) => return Ok(None),
            Err(_) => return Err(Error::Path),
        };
        if !file.is_regular() {
            return Err(Error::Path);
        }
        let data = file
            .read_to_end()
            .map_err(|_| Error::Config)
            .map(String::from_utf8)?
            .map_err(|_| Error::Config)?;
        let stored: Metadata = toml::from_str(&data).map_err(|_| Error::Config)?;
        if stored.schema != 1 || stored.project_id != self.id || stored.worktree != self.root {
            return Err(Error::Config);
        }
        Ok(Some(data))
    }
}

fn metadata_dir(
    root: &platform::DirHandle,
    name: &str,
) -> Result<Option<platform::DirHandle>, Error> {
    match platform::open_dir_child(root, std::ffi::OsStr::new(name)) {
        Ok(dir) => Ok(Some(dir)),
        Err(platform::OpenFail::Missing) => Ok(None),
        Err(_) => Err(Error::Path),
    }
}
