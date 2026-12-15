//! Project Profile selection (Schema §4).
//!
//! A project may only *select* an already authored Profile; it can never
//! declare roles, defaults or a policy directory. The selection file lives at
//! `.agyflow/profile.toml` and is opened with component-wise `O_NOFOLLOW`
//! descriptors relative to the canonical project root, so neither `.agyflow`
//! nor the leaf can be redirected outside the worktree.
//!
//! Selection is a diagnostic input. It never authorizes dispatch: the
//! resolver still has to satisfy the Schema §7.2 predicate, and `gate` still
//! appends `PROFILE_UNBOUND` because the Runtime contract has no binding.

use std::{fs, os::fd::OwnedFd};

use rustix::{
    fs::{Mode, OFlags, open, openat},
    io::Errno,
};
use sha2::{Digest, Sha256};

use crate::{
    config::{Config, ProjectSelection},
    profile::{self, Profile, Violation},
    project::Project,
};

const MAX_SELECTION_BYTES: u64 = 64 * 1024;
const DIRECTORY: &str = ".agyflow";
const SELECTION: &str = "profile.toml";
const DIR_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);
const FILE_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

/// Where the effective Profile name came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    None,
    Project,
    GlobalDefault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectSource {
    pub(crate) path: String,
    pub(crate) sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selection {
    pub(crate) name: Option<String>,
    pub(crate) source: Origin,
    /// The project selection file that was actually read, if any.
    pub(crate) project: Option<ProjectSource>,
    /// The exact Profile loaded and fingerprint-checked while validating the
    /// project selection. The pipeline reuses it instead of reopening the
    /// file, so the pinned bytes and the resolved bytes cannot diverge.
    pub(crate) checked_profile: Option<(Profile, String)>,
}

impl Selection {
    pub(crate) fn none() -> Self {
        Self {
            name: None,
            source: Origin::None,
            project: None,
            checked_profile: None,
        }
    }
}

/// Resolves the project selection first, then the global default. Any
/// selection-file defect is returned as a violation triple; it is never
/// silently downgraded to "no selection".
pub(crate) fn resolve(
    config: &Config,
    project: &Project,
    initialized: bool,
) -> Result<Selection, Vec<Violation>> {
    match read_selection(project)? {
        Some((source, document)) => {
            if !initialized {
                return Err(vec![violation("PROJECT_NOT_INITIALIZED", "project")]);
            }
            let (profile, path) = document.validate(config)?;
            let name = profile.name.clone();
            Ok(Selection {
                name: Some(name),
                source: Origin::Project,
                project: Some(source),
                checked_profile: Some((profile, path)),
            })
        }
        None => Ok(match &config.profiles.default {
            Some(name) => Selection {
                name: Some(name.clone()),
                source: Origin::GlobalDefault,
                project: None,
                checked_profile: None,
            },
            None => Selection::none(),
        }),
    }
}

/// `true` when the global selection policy lets this project select `name`.
pub(crate) fn allowed_for_project(config: &Config, name: &str) -> bool {
    match config.profiles.project_selection {
        ProjectSelection::Deny => false,
        ProjectSelection::Allowlist => config.profiles.allowed.iter().any(|entry| entry == name),
    }
}

#[derive(Debug)]
struct Document {
    profile: String,
    fingerprint: String,
}

impl Document {
    fn validate(self, config: &Config) -> Result<(Profile, String), Vec<Violation>> {
        if !config.profiles.require_project_fingerprint {
            // v1 only permits `true`; Config refuses `false`, so this guard
            // exists so the setting is never silently ignored.
            return Err(vec![violation(
                "PROFILE_SCHEMA_INVALID",
                "expected_profile_fingerprint",
            )]);
        }
        match config.profiles.project_selection {
            ProjectSelection::Deny => {
                return Err(vec![violation("PROJECT_PROFILE_NOT_ALLOWED", "profile")]);
            }
            ProjectSelection::Allowlist if !allowed_for_project(config, &self.profile) => {
                return Err(vec![violation(
                    "PROFILE_NOT_ALLOWED_FOR_PROJECT",
                    "profile",
                )]);
            }
            ProjectSelection::Allowlist => {}
        }
        let (parsed, path) = match profile::load_in(&config.profiles, &self.profile) {
            Ok(loaded) => loaded,
            Err(profile::LoadError::Invalid(violations)) => return Err(violations),
            Err(profile::LoadError::Unknown) => {
                return Err(vec![violation("PROFILE_UNKNOWN", "profile")]);
            }
            Err(profile::LoadError::Path) => {
                return Err(vec![violation("PROFILE_PATH_INVALID", "profile")]);
            }
        };
        if profile::fingerprint(&parsed) != self.fingerprint {
            return Err(vec![violation("PROFILE_FINGERPRINT_MISMATCH", "profile")]);
        }
        Ok((parsed, path))
    }
}

/// Reads and structurally validates `.agyflow/profile.toml`. `None` means the
/// file is absent; every other failure is a violation.
fn read_selection(project: &Project) -> Result<Option<(ProjectSource, Document)>, Vec<Violation>> {
    let root = open(&project.root, DIR_FLAGS, Mode::empty())
        .map_err(|_| vec![violation("PROFILE_PATH_INVALID", "project")])?;
    let Some(directory) = open_optional(&root, DIRECTORY)? else {
        return Ok(None);
    };
    let Some(file) = open_selection(&directory, SELECTION)? else {
        return Ok(None);
    };
    let bytes = read_limited(fs::File::from(file))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| vec![violation("PROFILE_SCHEMA_INVALID", "document")])?;
    if text.starts_with('\u{feff}') {
        return Err(vec![violation("PROFILE_SCHEMA_INVALID", "document")]);
    }
    let sha256 = format!("{:x}", Sha256::digest(text.as_bytes()));
    let root: toml::Table =
        toml::from_str(&text).map_err(|_| vec![violation("PROFILE_SCHEMA_INVALID", "document")])?;
    let source = ProjectSource {
        path: project
            .root
            .join(DIRECTORY)
            .join(SELECTION)
            .to_string_lossy()
            .into_owned(),
        sha256,
    };
    parse_document(&root).map(|document| Some((source, document)))
}

fn open_optional(parent: &OwnedFd, name: &str) -> Result<Option<OwnedFd>, Vec<Violation>> {
    match openat(parent, name, DIR_FLAGS, Mode::empty()) {
        Ok(fd) => Ok(Some(fd)),
        Err(Errno::NOENT) => Ok(None),
        Err(_) => Err(vec![violation("PROFILE_PATH_INVALID", "profile")]),
    }
}

fn open_selection(parent: &OwnedFd, name: &str) -> Result<Option<OwnedFd>, Vec<Violation>> {
    match openat(parent, name, FILE_FLAGS, Mode::empty()) {
        Ok(fd) => Ok(Some(fd)),
        Err(Errno::NOENT) => Ok(None),
        Err(_) => Err(vec![violation("PROFILE_PATH_INVALID", "profile")]),
    }
}

fn read_limited(file: fs::File) -> Result<Vec<u8>, Vec<Violation>> {
    use std::io::Read;
    let metadata = file
        .metadata()
        .map_err(|_| vec![violation("PROFILE_PATH_INVALID", "profile")])?;
    if !metadata.is_file() || metadata.len() > MAX_SELECTION_BYTES {
        return Err(vec![violation("PROFILE_PATH_INVALID", "profile")]);
    }
    let mut bytes = Vec::new();
    file.take(MAX_SELECTION_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| vec![violation("PROFILE_PATH_INVALID", "profile")])?;
    if bytes.len() as u64 > MAX_SELECTION_BYTES {
        return Err(vec![violation("PROFILE_PATH_INVALID", "profile")]);
    }
    Ok(bytes)
}

fn parse_document(root: &toml::Table) -> Result<Document, Vec<Violation>> {
    let mut violations = Vec::new();
    for key in root.keys() {
        if !matches!(
            key.as_str(),
            "schema" | "version" | "profile" | "expected_profile_fingerprint"
        ) {
            // The raw key is never echoed; the project document may only
            // select, so any other section is a schema violation.
            violations.push(violation("PROFILE_UNKNOWN_FIELD", "[REDACTED_FIELD]"));
        }
    }
    match root.get("schema").and_then(toml::Value::as_str) {
        Some("agyflow.project-profile") => {}
        _ => violations.push(violation("PROFILE_SCHEMA_INVALID", "schema")),
    }
    match root.get("version").and_then(toml::Value::as_integer) {
        Some(1) => {}
        _ => violations.push(violation("PROFILE_SCHEMA_INVALID", "version")),
    }
    let profile = match root.get("profile").and_then(toml::Value::as_str) {
        Some(name) if profile::name_pattern_ok(name) => Some(name.to_owned()),
        Some(_) => {
            // A name that cannot be a Profile name is a grammar defect, not a
            // lookup miss: it is rejected before any path is built.
            violations.push(violation("PROFILE_NAME_INVALID", "profile"));
            None
        }
        None => {
            violations.push(violation("PROFILE_SCHEMA_INVALID", "profile"));
            None
        }
    };
    let fingerprint = match root
        .get("expected_profile_fingerprint")
        .and_then(toml::Value::as_str)
    {
        Some(value) if is_fingerprint(value) => Some(value.to_owned()),
        Some(_) => {
            violations.push(violation(
                "PROFILE_SCHEMA_INVALID",
                "expected_profile_fingerprint",
            ));
            None
        }
        None => {
            violations.push(violation(
                "PROFILE_SCHEMA_INVALID",
                "expected_profile_fingerprint",
            ));
            None
        }
    };
    match (profile, fingerprint) {
        (Some(profile), Some(fingerprint)) if violations.is_empty() => Ok(Document {
            profile,
            fingerprint,
        }),
        _ => Err(violations),
    }
}

fn is_fingerprint(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn violation(code: &'static str, path: &str) -> Violation {
    Violation {
        code,
        path: path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_document_rejects_unsupported_sections() {
        let mut root: toml::Table = toml::from_str(
            "schema = 'agyflow.project-profile'\nversion = 1\nprofile = 'standard'\nexpected_profile_fingerprint = '0000000000000000000000000000000000000000000000000000000000000000'\n[roles]\n",
        )
        .expect("fixture document must parse");
        let codes = parse_document(&root).expect_err("a forbidden section must fail");
        assert!(
            codes
                .iter()
                .any(|item| item.code == "PROFILE_UNKNOWN_FIELD")
        );
        root.remove("roles");
        assert!(
            parse_document(&root).is_ok(),
            "the minimal document must parse"
        );
    }

    #[test]
    fn selection_name_grammar_is_enforced_before_any_path() {
        let mut root: toml::Table = toml::from_str(
            "schema = 'agyflow.project-profile'\nversion = 1\nprofile = '../standard'\nexpected_profile_fingerprint = '0000000000000000000000000000000000000000000000000000000000000000'\n",
        )
        .expect("fixture document must parse");
        let codes = parse_document(&root).expect_err("a traversal name must fail");
        assert!(codes.iter().any(|item| item.code == "PROFILE_NAME_INVALID"));
        root.insert(
            "profile".to_owned(),
            toml::Value::String("standard".to_owned()),
        );
        assert!(parse_document(&root).is_ok(), "a valid name must parse");
    }

    #[test]
    fn fingerprint_requires_lowercase_hex() {
        assert!(is_fingerprint(&"a".repeat(64)));
        assert!(!is_fingerprint(&"A".repeat(64)));
        assert!(!is_fingerprint(&"a".repeat(63)));
        assert!(!is_fingerprint(""));
    }
}
