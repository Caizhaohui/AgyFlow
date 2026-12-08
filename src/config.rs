use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use serde::Deserialize;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HOME must be an absolute directory")]
    Home,
    #[error("global configuration is unreadable or not a regular file")]
    Read,
    #[error("global configuration has an invalid schema or path")]
    Schema,
    #[error("policy directory override must be an absolute, canonical directory")]
    PolicyDir,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Executables {
    pub agy: Option<PathBuf>,
    pub opencode: Option<PathBuf>,
    pub codex: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Global {
    schema: u32,
    policy_dir: Option<PathBuf>,
    runtime_dir: Option<PathBuf>,
    expected_policy_fingerprint: Option<String>,
    #[serde(default)]
    cli: Executables,
}

pub struct Config {
    pub home: PathBuf,
    pub cli: Executables,
    pub policy_dir: PathBuf,
    pub runtime_dir: Option<PathBuf>,
    pub expected_policy_fingerprint: Option<String>,
}

impl Config {
    pub fn load(policy_override: Option<&Path>) -> Result<Self, Error> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute() && path.is_dir())
            .ok_or(Error::Home)?;
        let xdg = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        let path = xdg.join("agyflow/config.toml");
        let legacy_path = xdg.join("agy-collab/config.toml");
        let path = match fs::symlink_metadata(&path) {
            Ok(_) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match fs::symlink_metadata(&legacy_path) {
                    Ok(_) => legacy_path,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => path,
                    Err(_) => return Err(Error::Read),
                }
            }
            Err(_) => return Err(Error::Read),
        };
        let global = match fs::symlink_metadata(&path) {
            Ok(_) => {
                let data = read_text(&path).map_err(|_| Error::Read)?;
                toml::from_str(&data).map_err(|_| Error::Schema)?
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Global {
                schema: 1,
                policy_dir: None,
                runtime_dir: None,
                expected_policy_fingerprint: None,
                cli: Executables::default(),
            },
            Err(_) => return Err(Error::Read),
        };
        let Global {
            schema,
            policy_dir,
            runtime_dir,
            expected_policy_fingerprint,
            cli,
        } = global;
        let valid_paths = [
            &cli.agy,
            &cli.opencode,
            &cli.codex,
            &policy_dir,
            &runtime_dir,
        ]
        .into_iter()
        .flatten()
        .all(|path| path.is_absolute());
        let valid_fingerprint = expected_policy_fingerprint.as_ref().is_none_or(|value| {
            value.len() == 64
                && value
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        });
        if schema != 1 || !valid_paths || !valid_fingerprint {
            return Err(Error::Schema);
        }
        let policy_dir = match policy_override {
            Some(path) if path.is_absolute() => {
                let canonical = fs::canonicalize(path).map_err(|_| Error::PolicyDir)?;
                if canonical.as_os_str() != path.as_os_str() || !canonical.is_dir() {
                    return Err(Error::PolicyDir);
                }
                canonical
            }
            Some(_) => return Err(Error::PolicyDir),
            None => policy_dir.unwrap_or_else(|| home.join(".config/ai-collaboration-v4")),
        };
        Ok(Self {
            policy_dir,
            home,
            cli,
            runtime_dir,
            expected_policy_fingerprint,
        })
    }
}

pub fn read_text(path: &Path) -> io::Result<String> {
    use rustix::fs::{Mode, OFlags, open};
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    read_file(fs::File::from(open(path, flags, Mode::empty())?))
}

pub fn read_file(file: fs::File) -> io::Result<String> {
    const MAX_BYTES: u64 = 1024 * 1024;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid file"));
    }
    let mut text = String::new();
    file.take(MAX_BYTES + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "file too large"));
    }
    Ok(text)
}
