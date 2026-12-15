use std::{
    env, fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Global configuration defects, each with a code from the frozen Schema §8.1
/// vocabulary. Codes are exposed through `cli::Error::code`; the human strings
/// stay stable for scripts that already match on them.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HOME must be an absolute directory")]
    Home,
    #[error("global configuration is unreadable or not a regular file")]
    Read,
    #[error("global configuration path is invalid or traverses a symbolic link")]
    Path,
    #[error("global configuration schema must be 1 or 2")]
    SchemaUnsupported,
    #[error("global configuration has an unknown section or key")]
    UnknownField,
    #[error("global Profile settings are self-contradictory")]
    ConfigInvalid,
    #[error("global Profile settings contain an invalid Profile name")]
    NameInvalid,
    #[error("global Profile settings declare the same name twice")]
    Duplicate,
    #[error("global configuration has an invalid schema, value or path")]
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

/// `[profiles]` from global schema 2 (Schema §2.2). Every field is optional;
/// the frozen defaults live in `ProfileSettings::resolve`.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profiles {
    dir: Option<PathBuf>,
    default: Option<String>,
    project_selection: Option<String>,
    #[serde(default)]
    allowed: Vec<String>,
    require_project_fingerprint: Option<bool>,
}

/// `[authorizations]` from global schema 2 (Schema §2.2).
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Authorizations {
    dir: Option<PathBuf>,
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
    profiles: Option<Profiles>,
    authorizations: Option<Authorizations>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectSelection {
    Deny,
    Allowlist,
}

/// Resolved `[profiles]` selection policy. `dir` is absolute but is not
/// required to exist: an absent directory means "no Profiles".
#[derive(Debug, Clone)]
pub struct ProfileSettings {
    pub dir: PathBuf,
    /// `Some` when `dir` is the default `$XDG_CONFIG_HOME/agyflow/profiles`
    /// location; the XDG root is canonicalised and the two path components are
    /// opened with `O_NOFOLLOW`. `None` for an explicit absolute `profiles.dir`.
    pub(crate) xdg: Option<PathBuf>,
    /// The default XDG root was missing when this command pinned it; loaders
    /// must keep treating it as missing and never re-resolve the alias.
    pub(crate) xdg_missing: bool,
    pub default: Option<String>,
    pub project_selection: ProjectSelection,
    pub allowed: Vec<String>,
    pub require_project_fingerprint: bool,
}

/// Resolved authorization-record directory. `dir` is absolute and must not
/// contain `.`/`..` components; an absent directory means "no records".
#[derive(Debug, Clone)]
pub struct AuthorizationSettings {
    pub dir: PathBuf,
    /// `Some` for the default `$XDG_CONFIG_HOME/agyflow/authorizations`
    /// location: the XDG root is canonicalised and `agyflow/` plus
    /// `authorizations/` are opened with `O_NOFOLLOW`. `None` for an explicit
    /// absolute `authorizations.dir`.
    pub(crate) xdg: Option<PathBuf>,
    /// The default XDG root was missing when this command pinned it.
    pub(crate) xdg_missing: bool,
}

pub struct Config {
    pub home: PathBuf,
    pub cli: Executables,
    pub policy_dir: PathBuf,
    pub policy_source: &'static str,
    pub runtime_dir: Option<PathBuf>,
    pub expected_policy_fingerprint: Option<String>,
    pub profiles: ProfileSettings,
    pub authorizations: AuthorizationSettings,
    /// The global file that was actually read, with the SHA-256 of its raw
    /// bytes, for the `sources[]` audit trail.
    pub global_source: Option<(PathBuf, String)>,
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
        Self::load_in(home, xdg, policy_override)
    }

    fn load_in(home: PathBuf, xdg: PathBuf, policy_override: Option<&Path>) -> Result<Self, Error> {
        // Canonicalise the XDG root exactly once per command. The resulting
        // target is pinned for both global-config reading and the default
        // Profiles/authorization directories, so a symlink repoint cannot mix
        // documents from one target with records from another.
        let pinned_xdg = match fs::canonicalize(&xdg) {
            Ok(root) => Some(root),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(_) => return Err(Error::Path),
        };
        let unresolved_alias = pinned_xdg.is_none() && has_dangling_symlink(&xdg);
        let xdg_missing = pinned_xdg.is_none() && !unresolved_alias;
        let xdg_root = pinned_xdg.as_deref().unwrap_or(&xdg);
        let (global, global_source) = read_global(&xdg, pinned_xdg.as_deref())?;
        let Global {
            schema,
            policy_dir,
            runtime_dir,
            expected_policy_fingerprint,
            cli,
            profiles,
            authorizations,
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
        if !valid_paths || !valid_fingerprint {
            return Err(Error::Schema);
        }
        // A schema-1 document cannot carry `[profiles]`; the deserialiser
        // already rejected unknown sections, so the presence check is only
        // defence in depth.
        let (profiles, authorizations) = match schema {
            1 if profiles.is_none() && authorizations.is_none() => (
                default_profiles(&xdg, xdg_root, xdg_missing),
                default_authorizations(&xdg, xdg_root, xdg_missing),
            ),
            2 => (
                profiles_settings(profiles, &xdg, xdg_root, xdg_missing)?,
                authorization_settings(authorizations, &xdg, xdg_root, xdg_missing),
            ),
            _ => return Err(Error::SchemaUnsupported),
        };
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
        let policy_source = if policy_override.is_some() {
            "OVERRIDE"
        } else {
            "AUTHORITATIVE"
        };
        Ok(Self {
            policy_dir,
            policy_source,
            home,
            cli,
            runtime_dir,
            expected_policy_fingerprint,
            profiles,
            authorizations,
            global_source,
        })
    }
}

/// A dangling symlink in the XDG root is an existing but unresolvable path,
/// not an absent root. Leaving `xdg_missing` false keeps defaults pinned to
/// the raw alias so NOFOLLOW component walks fail closed instead of treating
/// authorization records as empty.
fn has_dangling_symlink(path: &Path) -> bool {
    let mut prefix = PathBuf::from("/");
    for component in path.components() {
        match component {
            Component::RootDir => continue,
            Component::CurDir => prefix.push("."),
            Component::ParentDir => prefix.push(".."),
            Component::Normal(part) => prefix.push(part),
            Component::Prefix(_) => return false,
        }
        let Ok(metadata) = fs::symlink_metadata(&prefix) else {
            return false;
        };
        if metadata.file_type().is_symlink()
            && fs::metadata(&prefix)
                .err()
                .is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
        {
            return true;
        }
    }
    false
}

fn default_profiles(xdg: &Path, xdg_root: &Path, xdg_missing: bool) -> ProfileSettings {
    ProfileSettings {
        dir: xdg.join("agyflow/profiles"),
        xdg: Some(xdg_root.to_path_buf()),
        xdg_missing,
        default: None,
        project_selection: ProjectSelection::Deny,
        allowed: Vec::new(),
        require_project_fingerprint: true,
    }
}

fn default_authorizations(xdg: &Path, xdg_root: &Path, xdg_missing: bool) -> AuthorizationSettings {
    AuthorizationSettings {
        dir: xdg.join("agyflow/authorizations"),
        xdg: Some(xdg_root.to_path_buf()),
        xdg_missing,
    }
}

/// `[authorizations] dir` is kept as declared here; the authorization loader
/// rejects relative paths and raw `.`/`..` components before touching that
/// path, reporting a record-set `AUTHORIZATION_RECORD_INVALID` diagnostic that
/// `gate` folds into `PROFILE_NOT_AUTHORIZED`.
fn authorization_settings(
    authorizations: Option<Authorizations>,
    xdg: &Path,
    xdg_root: &Path,
    xdg_missing: bool,
) -> AuthorizationSettings {
    let Some(Authorizations { dir: Some(dir) }) = authorizations else {
        return default_authorizations(xdg, xdg_root, xdg_missing);
    };
    AuthorizationSettings {
        dir,
        xdg: None,
        xdg_missing: false,
    }
}

fn profiles_settings(
    profiles: Option<Profiles>,
    xdg: &Path,
    xdg_root: &Path,
    xdg_missing: bool,
) -> Result<ProfileSettings, Error> {
    let Profiles {
        dir,
        default,
        project_selection,
        mut allowed,
        require_project_fingerprint,
    } = profiles.unwrap_or_default();
    let (dir, xdg_root) = match dir {
        Some(dir) if dir.is_absolute() => (dir, None),
        Some(_) => return Err(Error::Schema),
        None => (xdg.join("agyflow/profiles"), Some(xdg_root.to_path_buf())),
    };
    let default = match default {
        Some(name) if crate::profile::name_pattern_ok(&name) => Some(name),
        Some(_) => return Err(Error::NameInvalid),
        None => None,
    };
    let project_selection = match project_selection.as_deref() {
        None | Some("DENY") => ProjectSelection::Deny,
        Some("ALLOWLIST") => ProjectSelection::Allowlist,
        Some(_) => return Err(Error::Schema),
    };
    // v1 only defines the strict form: a project selection is always pinned to
    // a fingerprint. Accepting `false` would silently weaken §4.
    if require_project_fingerprint == Some(false) {
        return Err(Error::ConfigInvalid);
    }
    if allowed
        .iter()
        .any(|name| !crate::profile::name_pattern_ok(name))
    {
        return Err(Error::NameInvalid);
    }
    // A repeated allow-list entry is a same-layer duplicate declaration, not a
    // set to be normalised: silently collapsing it would hide a typo.
    let mut unique = std::collections::BTreeSet::new();
    if allowed.iter().any(|name| !unique.insert(name)) {
        return Err(Error::Duplicate);
    }
    allowed.sort();
    if project_selection == ProjectSelection::Allowlist && allowed.is_empty() {
        return Err(Error::ConfigInvalid);
    }
    Ok(ProfileSettings {
        dir,
        xdg: xdg_root,
        xdg_missing,
        default,
        project_selection,
        allowed,
        require_project_fingerprint: true,
    })
}

type GlobalSource = Option<(PathBuf, String)>;

/// Top-level keys each schema defines. `[profiles]` exists only from schema 2,
/// so a schema-1 document carrying it is an unknown section rather than a
/// silently ignored one.
const SCHEMA_1_KEYS: [&str; 5] = [
    "schema",
    "policy_dir",
    "runtime_dir",
    "expected_policy_fingerprint",
    "cli",
];
const SCHEMA_2_KEYS: [&str; 7] = [
    "schema",
    "policy_dir",
    "runtime_dir",
    "expected_policy_fingerprint",
    "cli",
    "profiles",
    "authorizations",
];
const PROFILE_KEYS: [&str; 5] = [
    "dir",
    "default",
    "project_selection",
    "allowed",
    "require_project_fingerprint",
];
const AUTHORIZATION_KEYS: [&str; 1] = ["dir"];

/// Parses a global document with schema-specific vocabulary: an unsupported
/// schema, an unknown section or key, and a structural defect each get their
/// own code instead of collapsing into one opaque failure.
fn parse_global(data: &str) -> Result<Global, Error> {
    let root: toml::Table = match toml::from_str(data) {
        Ok(root) => root,
        Err(error) if error.message().contains("duplicate key") => return Err(Error::Duplicate),
        Err(_) => return Err(Error::Schema),
    };
    let schema = match root.get("schema").and_then(toml::Value::as_integer) {
        Some(schema @ (1 | 2)) => schema,
        Some(_) => return Err(Error::SchemaUnsupported),
        None => return Err(Error::Schema),
    };
    let known: &[&str] = if schema == 1 {
        &SCHEMA_1_KEYS
    } else {
        &SCHEMA_2_KEYS
    };
    if root.keys().any(|key| !known.contains(&key.as_str())) {
        return Err(Error::UnknownField);
    }
    if let Some(profiles) = root.get("profiles").and_then(toml::Value::as_table)
        && profiles
            .keys()
            .any(|key| !PROFILE_KEYS.contains(&key.as_str()))
    {
        return Err(Error::UnknownField);
    }
    if let Some(authorizations) = root.get("authorizations").and_then(toml::Value::as_table)
        && authorizations
            .keys()
            .any(|key| !AUTHORIZATION_KEYS.contains(&key.as_str()))
    {
        return Err(Error::UnknownField);
    }
    if let Some(cli) = root.get("cli").and_then(toml::Value::as_table)
        && cli
            .keys()
            .any(|key| !matches!(key.as_str(), "agy" | "opencode" | "codex"))
    {
        return Err(Error::UnknownField);
    }
    // `serde` still owns type checking and rejects a non-table `[profiles]`.
    toml::Value::Table(root)
        .try_into()
        .map_err(|_| Error::Schema)
}

fn read_global(xdg: &Path, canonical: Option<&Path>) -> Result<(Global, GlobalSource), Error> {
    use rustix::fs::{Mode, OFlags, openat};
    use rustix::io::Errno;

    const DIR_FLAGS: OFlags = OFlags::RDONLY
        .union(OFlags::DIRECTORY)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC);
    const FILE_FLAGS: OFlags = OFlags::RDONLY
        .union(OFlags::NOFOLLOW)
        .union(OFlags::NONBLOCK)
        .union(OFlags::CLOEXEC);

    let Some(canonical) = canonical else {
        return Ok(default_global());
    };
    let root = open_canonical_directory(canonical)?;
    for component in ["agyflow", "agy-collab"] {
        let dir = match openat(&root, component, DIR_FLAGS, Mode::empty()) {
            Ok(dir) => dir,
            Err(Errno::NOENT) => continue,
            Err(_) => return Err(Error::Path),
        };
        let file = match openat(&dir, "config.toml", FILE_FLAGS, Mode::empty()) {
            Ok(file) => fs::File::from(file),
            Err(Errno::NOENT) => continue,
            Err(_) => return Err(Error::Path),
        };
        let data = read_global_text(file)?;
        let global = parse_global(&data)?;
        let sha256 = format!("{:x}", Sha256::digest(data.as_bytes()));
        let candidate = xdg.join(component).join("config.toml");
        return Ok((global, Some((candidate, sha256))));
    }
    Ok(default_global())
}

/// Reads the global configuration with path/size failures kept distinct from
/// content failures: a regular file that is not valid UTF-8 is a document
/// schema error (`PROFILE_SCHEMA_INVALID`), while a non-regular, unreadable
/// or oversized file is a path/config failure (`PROFILE_CONFIG_INVALID`).
fn open_canonical_directory(path: &Path) -> Result<std::os::fd::OwnedFd, Error> {
    use rustix::fs::{Mode, OFlags, open, openat};
    use std::{
        ffi::OsStr,
        os::{fd::OwnedFd, unix::ffi::OsStrExt},
    };
    const DIR_FLAGS: OFlags = OFlags::RDONLY
        .union(OFlags::DIRECTORY)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC);
    let raw = path.as_os_str().as_bytes();
    if raw.first() != Some(&b'/') {
        return Err(Error::Path);
    }
    let mut current: OwnedFd =
        open(Path::new("/"), DIR_FLAGS, Mode::empty()).map_err(|_| Error::Path)?;
    for segment in raw.split(|byte| *byte == b'/').skip(1) {
        if segment.is_empty() {
            continue;
        }
        if segment == b"." || segment == b".." {
            return Err(Error::Path);
        }
        current = openat(
            &current,
            OsStr::from_bytes(segment),
            DIR_FLAGS,
            Mode::empty(),
        )
        .map_err(|_| Error::Path)?;
    }
    Ok(current)
}

fn read_global_text(file: fs::File) -> Result<String, Error> {
    const MAX_BYTES: u64 = 1024 * 1024;
    let metadata = file.metadata().map_err(|_| Error::Read)?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(Error::Path);
    }
    let mut bytes = Vec::new();
    let mut handle = file.take(MAX_BYTES + 1);
    handle.read_to_end(&mut bytes).map_err(|_| Error::Read)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Error::Path);
    }
    String::from_utf8(bytes).map_err(|_| Error::Schema)
}

fn default_global() -> (Global, GlobalSource) {
    (
        Global {
            schema: 1,
            policy_dir: None,
            runtime_dir: None,
            expected_policy_fingerprint: None,
            cli: Executables::default(),
            profiles: None,
            authorizations: None,
        },
        None,
    )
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn default_xdg_root_is_pinned_once_per_command() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        let home = temp.path().join("home");
        fs::create_dir_all(&home)?;
        let first = temp.path().join("cfg-a");
        let second = temp.path().join("cfg-b");
        fs::create_dir_all(first.join("agyflow/profiles"))?;
        fs::create_dir_all(first.join("agyflow/authorizations"))?;
        fs::write(first.join("agyflow/config.toml"), "schema = 2\n")?;
        fs::create_dir_all(second.join("agyflow/authorizations"))?;
        fs::write(
            second.join("agyflow/authorizations/bad.toml"),
            "schema = \"wrong\"\n",
        )?;
        let alias = temp.path().join("current");
        symlink(&first, &alias)?;

        let config = Config::load_in(home.clone(), alias.clone(), None)?;
        let pinned = fs::canonicalize(&first)?;
        assert_eq!(config.authorizations.xdg.as_deref(), Some(pinned.as_path()));
        assert_eq!(config.profiles.xdg.as_deref(), Some(pinned.as_path()));

        // Repoint the alias after load; the command must still read the pinned
        // canonical root (empty record set), never the new target's bad file.
        fs::remove_file(&alias)?;
        symlink(&second, &alias)?;
        let project_root = temp.path().join("project");
        fs::create_dir_all(&project_root)?;
        let project_root = fs::canonicalize(&project_root)?;
        let project = crate::project::Project {
            id: "a".repeat(64),
            worktree_id: crate::project::Project::derive_worktree_id(&project_root),
            root: project_root,
            git_common_dir: None,
            revision: None,
        };
        let context = crate::authorization::Context::load(&config.authorizations, &project);
        let evaluation = context.snapshot.evaluate(
            "p",
            "q",
            "r",
            &project.id,
            &project.worktree_id,
            0,
            &BTreeSet::new(),
        );
        assert!(evaluation.violations.is_empty());
        assert!(evaluation.record_gate_ok);

        // An initially missing XDG root is pinned missing for the command.
        let missing = temp.path().join("missing-xdg");
        let missing_config = Config::load_in(home.clone(), missing.clone(), None)?;
        assert!(missing_config.authorizations.xdg_missing);
        assert!(missing_config.profiles.xdg_missing);
        fs::create_dir_all(missing.join("agyflow/authorizations"))?;
        fs::write(
            missing.join("agyflow/authorizations/bad.toml"),
            "schema = \"wrong\"\n",
        )?;
        let context = crate::authorization::Context::load(&missing_config.authorizations, &project);
        let evaluation = context.snapshot.evaluate(
            "p",
            "q",
            "r",
            &project.id,
            &project.worktree_id,
            0,
            &BTreeSet::new(),
        );
        assert!(evaluation.violations.is_empty());
        assert!(evaluation.record_gate_ok);

        // A dangling alias reached through a ParentDir component is still a
        // path defect, never a missing root.
        let existing = temp.path().join("existing-dir");
        fs::create_dir_all(&existing)?;
        let dangling = temp.path().join("dangling-alias");
        symlink(temp.path().join("no-such-target"), &dangling)?;
        let dotted = existing.join("..").join("dangling-alias");
        let dotted_config = Config::load_in(home.clone(), dotted.clone(), None)?;
        assert!(!dotted_config.authorizations.xdg_missing);
        assert_eq!(
            dotted_config.authorizations.xdg.as_deref(),
            Some(dotted.as_path())
        );
        let context = crate::authorization::Context::load(&dotted_config.authorizations, &project);
        assert!(context.snapshot.has_structural_failure());
        Ok(())
    }
}
