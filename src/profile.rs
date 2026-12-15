//! Profile document parsing, canonicalisation and fingerprinting (4A-3).
//!
//! This module only owns the document layer: structural validation, provenance
//! of the source bytes, the canonical JSON of Schema §7.1 and the resulting
//! `profile_fingerprint`. Registry-dependent rules (agent, provider, model,
//! effort and fallback membership) belong to the resolver, which is a later
//! increment; `config validate` therefore reports the structure stage only.

use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs, io,
    os::fd::{AsFd, OwnedFd},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{config::ProfileSettings, constraints::Constraints};

pub(crate) const MAX_PROFILE_BYTES: u64 = 64 * 1024;
const PROFILE_DOMAIN: &[u8] = b"agyflow/profile/v1\0";

/// Authorized slots, in canonical order.
pub(crate) const AUTHORIZED_SLOTS: [&str; 6] = [
    "R0_CONTROLLER",
    "R2_ARCHITECT",
    "R3_PRIMARY_DEVELOPER",
    "R4_SECONDARY_DEVELOPER",
    "R7_SCIENTIFIC_ANALYST",
    "R8_INDEPENDENT_REVIEWER",
];

pub(crate) const KNOWN_SLOTS: [&str; 11] = [
    "R0_CONTROLLER",
    "R1_SENIOR_PLANNER",
    "R2_ARCHITECT",
    "R3_PRIMARY_DEVELOPER",
    "R4_SECONDARY_DEVELOPER",
    "R5_UTILITY_WORKER",
    "R6_ADVANCED_DEVELOPER",
    "R7_SCIENTIFIC_ANALYST",
    "R8_INDEPENDENT_REVIEWER",
    "R9_FINAL_AUDITOR",
    "R10_VALIDATOR",
];

const CAPABILITIES: [&str; 6] = [
    "model_call",
    "read_only",
    "worktree_write",
    "effort_control",
    "session_ref",
    "tool_permissions",
];

const EFFORTS: [&str; 6] = ["low", "medium", "high", "xhigh", "max", "ultra"];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct Violation {
    pub(crate) code: &'static str,
    pub(crate) path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ExecuteParams {
    pub(crate) timeout_s: Option<u32>,
    pub(crate) max_attempts: Option<u32>,
    pub(crate) max_repair_rounds: Option<u32>,
    pub(crate) concurrency: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fallback {
    pub(crate) agent: String,
    pub(crate) provider: String,
    pub(crate) model: String,
    pub(crate) effort: Option<String>,
    pub(crate) capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Binding {
    pub(crate) agent: String,
    pub(crate) provider: String,
    pub(crate) model: String,
    pub(crate) effort: Option<String>,
    pub(crate) params: ExecuteParams,
    pub(crate) capabilities: Vec<String>,
    pub(crate) fallbacks: Vec<Fallback>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Profile {
    pub(crate) schema: String,
    pub(crate) version: u32,
    pub(crate) name: String,
    pub(crate) defaults: ExecuteParams,
    pub(crate) roles: BTreeMap<String, Binding>,
    /// Canonical JSON `P`, computed from the same bytes that were parsed.
    canonical: String,
    /// SHA-256 of the exact bytes that were parsed.
    pub(crate) source_sha256: String,
}

/// Source record for the audit trail; the digest covers the raw bytes.
#[derive(Debug, Serialize)]
pub(crate) struct Source {
    pub(crate) kind: &'static str,
    /// Set for a Profile source; omitted for sources without a stable id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
    pub(crate) path: String,
    pub(crate) sha256: String,
}

#[derive(Debug)]
pub(crate) enum LoadError {
    /// The document itself is readable but violates the schema.
    Invalid(Vec<Violation>),
    /// Unknown names are rejected before any path is built, and a selected
    /// name with no readable file is unknown rather than a path defect.
    Unknown,
    /// Symlinked components, non-regular files, oversized files or bad paths.
    Path,
}

/// Parses a Profile with the embedded constraint set. `parse_with` exists so
/// the resolver and the CLI can share one loaded document, but the defaults are
/// never re-declared here: ceilings and ranges come from `Constraints`.
pub(crate) fn parse(doc: &str, expected_name: Option<&str>) -> Result<Profile, Vec<Violation>> {
    let constraints = crate::constraints::load()
        .map_err(|_| vec![violation("PROFILE_SCHEMA_INVALID", "document")])?;
    parse_with(doc, expected_name, &constraints)
}

pub(crate) fn parse_with(
    doc: &str,
    expected_name: Option<&str>,
    constraints: &Constraints,
) -> Result<Profile, Vec<Violation>> {
    if doc.starts_with('\u{feff}') {
        return Err(vec![violation("PROFILE_SCHEMA_INVALID", "document")]);
    }
    // The slot table lives in the embedded constraint set; a divergence means
    // the binary and the reviewed constraints disagree, so fail closed.
    if constraints.slot_names() != Some(AUTHORIZED_SLOTS) {
        return Err(vec![violation("PROFILE_SCHEMA_INVALID", "constraints")]);
    }
    let mut violations = Vec::new();
    // `Value::from_str` parses a TOML *value*; a document needs the
    // document deserializer, otherwise every Profile would fail to parse.
    let root: toml::Table = match toml::from_str(doc) {
        Ok(root) => root,
        Err(_) => return Err(vec![violation("PROFILE_SCHEMA_INVALID", "document")]),
    };
    for key in root.keys() {
        if !matches!(
            key.as_str(),
            "schema" | "version" | "name" | "description" | "defaults" | "roles"
        ) {
            violations.push(violation("PROFILE_UNKNOWN_FIELD", "[REDACTED_FIELD]"));
        }
    }

    let schema = string_value(root.get("schema"), "schema", &mut violations)
        .unwrap_or_else(|| "agyflow.profile".to_string());
    if schema != "agyflow.profile" {
        violations.push(violation("PROFILE_SCHEMA_INVALID", "schema"));
    }

    let version = match root.get("version") {
        Some(value) => match value.as_integer() {
            Some(1) => 1,
            _ => {
                violations.push(violation("PROFILE_SCHEMA_INVALID", "version"));
                1
            }
        },
        None => {
            violations.push(violation("PROFILE_SCHEMA_INVALID", "version"));
            1
        }
    };

    let name_value = root.get("name");
    let name = string_value(name_value, "name", &mut violations).unwrap_or_default();
    if name_value
        .and_then(toml::Value::as_str)
        .is_some_and(|text| !name_pattern_ok(text))
    {
        violations.push(violation("PROFILE_NAME_INVALID", "name"));
    }
    if let Some(expected) = expected_name
        && name_value
            .and_then(toml::Value::as_str)
            .is_some_and(|text| text != expected)
    {
        violations.push(violation("PROFILE_NAME_INVALID", "name"));
    }

    if let Some(description) = root.get("description") {
        match description.as_str() {
            Some(text) if text.len() <= 256 && !text.chars().any(char::is_control) => {}
            _ => violations.push(violation("PROFILE_SCHEMA_INVALID", "description")),
        }
    }

    if let Some(table) = root.get("defaults") {
        match table.as_table() {
            Some(table) => {
                for key in table.keys() {
                    if !is_param_key(key) {
                        violations.push(violation(
                            "PROFILE_UNKNOWN_FIELD",
                            "defaults.[REDACTED_FIELD]",
                        ));
                    }
                }
            }
            None => violations.push(violation("PROFILE_SCHEMA_INVALID", "defaults")),
        }
    }
    let defaults = root
        .get("defaults")
        .and_then(toml::Value::as_table)
        .map(|table| params(table, "defaults", constraints, &mut violations))
        .unwrap_or_default();

    let mut roles = BTreeMap::new();
    if let Some(value) = root.get("roles") {
        match value.as_table() {
            Some(table) => {
                for (slot, value) in table {
                    if !KNOWN_SLOTS.contains(&slot.as_str()) {
                        violations.push(violation("ROLE_UNKNOWN", "roles.[REDACTED_ROLE]"));
                        continue;
                    }
                    if !AUTHORIZED_SLOTS.contains(&slot.as_str()) {
                        violations.push(violation("ROLE_NOT_AUTHORIZED", "roles.[REDACTED_ROLE]"));
                        continue;
                    }
                    if let Some(binding) = binding(slot, value, constraints, &mut violations) {
                        roles.insert(slot.clone(), binding);
                    }
                }
            }
            None => violations.push(violation("PROFILE_SCHEMA_INVALID", "roles")),
        }
    }
    for slot in AUTHORIZED_SLOTS {
        if !roles.contains_key(slot) {
            violations.push(violation("ROLE_BINDING_MISSING", &format!("roles.{slot}")));
        }
    }

    if !violations.is_empty() {
        return Err(violations);
    }
    let Some(canonical) = canonicalise(&root) else {
        return Err(vec![violation("PROFILE_SCHEMA_INVALID", "document")]);
    };
    Ok(Profile {
        schema,
        version,
        name,
        defaults,
        roles,
        canonical,
        source_sha256: hex(&Sha256::digest(doc.as_bytes())),
    })
}

/// Reads `<dir>/<name>.toml` using the configured Profile directory mode.
/// The default XDG directory is reached by canonicalising `$XDG_CONFIG_HOME`
/// (the root itself may be a symlink) and then walking `agyflow/` and
/// `profiles/` with `O_DIRECTORY|O_NOFOLLOW`. An explicit absolute
/// `profiles.dir` is walked component-wise from `/` with `O_NOFOLLOW`, so no
/// symlinked ancestor can redirect the read.
pub(crate) fn load_in(
    settings: &ProfileSettings,
    name: &str,
) -> Result<(Profile, String), LoadError> {
    if !name_pattern_ok(name) {
        return Err(LoadError::Invalid(vec![violation(
            "PROFILE_NAME_INVALID",
            "name",
        )]));
    }
    let (profiles, root) = open_profiles(settings)?;
    let file_name = format!("{name}.toml");
    let file = open_file(&profiles, &file_name)?;
    let path = root.join(&file_name).to_string_lossy().into_owned();
    let bytes = read_limited(file).map_err(|_| LoadError::Path)?;
    let doc = String::from_utf8(bytes)
        .map_err(|_| LoadError::Invalid(vec![violation("PROFILE_SCHEMA_INVALID", "document")]))?;
    let profile = parse(&doc, Some(name)).map_err(LoadError::Invalid)?;
    Ok((profile, path))
}

/// Opens the configured Profiles directory and returns the descriptor plus the
/// logical path prefix used in `sources[]`.
fn open_profiles(settings: &ProfileSettings) -> Result<(OwnedFd, PathBuf), LoadError> {
    if settings.xdg_missing {
        return Err(LoadError::Unknown);
    }
    if let Some(pinned_root) = &settings.xdg {
        // The canonical root was pinned once by Config::load; walk it without
        // re-canonicalising so a later symlink replacement cannot redirect us.
        let root = open_pinned_directory(pinned_root)?;
        let agyflow = open_component(&root, "agyflow")?;
        let profiles = open_component(&agyflow, "profiles")?;
        let path = pinned_root.join("agyflow").join("profiles");
        return Ok((profiles, path));
    }
    let dir = &settings.dir;
    let components = custom_dir_components(dir)?;
    let mut path = PathBuf::from("/");
    let mut current = open_directory(Path::new("/"))?;
    for name in components {
        current = open_component_os(&current, name)?;
        path.push(name);
    }
    Ok((current, path))
}

/// Opens an absolute canonical directory component-wise from `/` with
/// `O_DIRECTORY|O_NOFOLLOW`, without re-resolving symlinks. Missing or
/// replaced components fail closed as path defects.
fn open_pinned_directory(path: &Path) -> Result<OwnedFd, LoadError> {
    let components = custom_dir_components(path)?;
    let mut current = open_directory(Path::new("/"))?;
    for name in components {
        current = open_component_strict(&current, name)?;
    }
    Ok(current)
}

fn open_component_strict(parent: impl AsFd, name: &std::ffi::OsStr) -> Result<OwnedFd, LoadError> {
    use rustix::fs::{Mode, OFlags, openat};
    openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| LoadError::Path)
}

/// Validates the raw path bytes before any filesystem I/O. `Path::components`
/// silently drops interior/trailing `.` and can only be inspected while
/// walking, which used to turn an earlier missing component into
/// `PROFILE_UNKNOWN` before a later `..` was ever seen. Custom Profile
/// directories are absolute and may contain neither `.` nor `..`; repeated or
/// trailing slashes are ignored the same way `Path::components` does.
fn custom_dir_components(dir: &Path) -> Result<Vec<&OsStr>, LoadError> {
    let raw = dir.as_os_str().as_bytes();
    if raw.first() != Some(&b'/') {
        return Err(LoadError::Path);
    }
    let mut components = Vec::new();
    for segment in raw.split(|byte| *byte == b'/').skip(1) {
        if segment.is_empty() {
            continue;
        }
        if segment == b"." || segment == b".." {
            return Err(LoadError::Path);
        }
        components.push(OsStr::from_bytes(segment));
    }
    Ok(components)
}

/// Canonical JSON `P` from Schema §7.1: the parsed document with the
/// top-level `description` removed, keys sorted, no spacing and integers only.
///
/// The projection is the document itself, not a re-typed struct, so a third
/// party can reproduce `P` from the file bytes without knowing this module. The
/// parsed value is kept from the single read that produced `source_sha256`.
pub(crate) fn canonical_json(profile: &Profile) -> &str {
    &profile.canonical
}

/// `sha256("agyflow/profile/v1\0" || u64be(len(P)) || P)`.
pub(crate) fn fingerprint(profile: &Profile) -> String {
    let canonical = canonical_json(profile);
    let mut digest = Sha256::new();
    digest.update(PROFILE_DOMAIN);
    digest.update((canonical.len() as u64).to_be_bytes());
    digest.update(canonical.as_bytes());
    hex(&digest.finalize())
}

/// TOML value -> canonical JSON. `serde_json::Map` sorts keys by UTF-8 byte
/// order, and TOML keys are always strings, so this is deterministic.
fn canonicalise(root: &toml::Table) -> Option<String> {
    let mut root = root.clone();
    root.remove("description");
    serde_json::to_string(&root).ok()
}

fn binding(
    slot: &str,
    value: &toml::Value,
    constraints: &Constraints,
    sink: &mut Vec<Violation>,
) -> Option<Binding> {
    let base = format!("roles.{slot}");
    let Some(table) = value.as_table() else {
        sink.push(violation("PROFILE_SCHEMA_INVALID", &base));
        return None;
    };
    for key in table.keys() {
        if !matches!(
            key.as_str(),
            "agent"
                | "provider"
                | "model"
                | "effort"
                | "timeout_s"
                | "max_attempts"
                | "max_repair_rounds"
                | "concurrency"
                | "required_capabilities"
                | "fallbacks"
        ) {
            // `model_id` and every undeclared key land here; the raw key is
            // never echoed.
            sink.push(violation(
                "PROFILE_UNKNOWN_FIELD",
                &format!("{base}.[REDACTED_FIELD]"),
            ));
        }
    }
    let agent = required_string(table.get("agent"), &base, "agent", sink).unwrap_or_default();
    let provider =
        required_string(table.get("provider"), &base, "provider", sink).unwrap_or_default();
    let model = required_string(table.get("model"), &base, "model", sink).unwrap_or_default();
    let effort = optional_string(table.get("effort"), &format!("{base}.effort"), sink);
    if let Some(effort) = &effort
        && !EFFORTS.contains(&effort.as_str())
    {
        sink.push(violation("EFFORT_UNSUPPORTED", &format!("{base}.effort")));
    }
    let params = params(table, &base, constraints, sink);
    let capabilities = capabilities(table.get("required_capabilities"), &base, sink);
    let fallbacks = fallbacks(
        slot,
        table.get("fallbacks"),
        &base,
        &model,
        constraints,
        sink,
    );
    Some(Binding {
        agent,
        provider,
        model,
        effort,
        params,
        capabilities,
        fallbacks,
    })
}

fn fallbacks(
    slot: &str,
    value: Option<&toml::Value>,
    base: &str,
    primary: &str,
    constraints: &Constraints,
    sink: &mut Vec<Violation>,
) -> Vec<Fallback> {
    let ceiling = constraints.fallback_count(slot).unwrap_or(0);
    let mut parsed = Vec::new();
    let Some(value) = value else {
        return parsed;
    };
    let Some(entries) = value.as_array() else {
        sink.push(violation(
            "PROFILE_SCHEMA_INVALID",
            &format!("{base}.fallbacks"),
        ));
        return parsed;
    };
    if entries.len() > ceiling {
        let code = match slot {
            "R0_CONTROLLER" => "CONTROLLER_FALLBACK_FORBIDDEN",
            "R2_ARCHITECT" => "FALLBACK_UNAUTHORIZED",
            "R7_SCIENTIFIC_ANALYST" => "ESCALATION_FORBIDDEN",
            _ => "FALLBACK_CHAIN_TOO_LONG",
        };
        sink.push(violation(code, &format!("{base}.fallbacks")));
    }
    let mut seen = BTreeSet::new();
    for entry in entries {
        let Some(table) = entry.as_table() else {
            sink.push(violation(
                "PROFILE_SCHEMA_INVALID",
                &format!("{base}.fallbacks"),
            ));
            continue;
        };
        for key in table.keys() {
            if !matches!(
                key.as_str(),
                "agent" | "provider" | "model" | "effort" | "required_capabilities"
            ) {
                sink.push(violation(
                    "PROFILE_UNKNOWN_FIELD",
                    &format!("{base}.fallbacks.[REDACTED_FIELD]"),
                ));
            }
        }
        let agent = fallback_string(table, "agent", base, sink).unwrap_or_default();
        let provider = fallback_string(table, "provider", base, sink).unwrap_or_default();
        let model = fallback_string(table, "model", base, sink).unwrap_or_default();
        let effort = optional_string(
            table.get("effort"),
            &format!("{base}.fallbacks.effort"),
            sink,
        );
        if let Some(effort) = &effort
            && !EFFORTS.contains(&effort.as_str())
        {
            sink.push(violation(
                "EFFORT_UNSUPPORTED",
                &format!("{base}.fallbacks.effort"),
            ));
        }
        if model == primary || !seen.insert(model.clone()) {
            sink.push(violation(
                "FALLBACK_DUPLICATE",
                &format!("{base}.fallbacks"),
            ));
        }
        let capability_start = sink.len();
        let capabilities = capabilities(
            table.get("required_capabilities"),
            &format!("{base}.fallbacks"),
            sink,
        );
        if sink
            .get(capability_start..)
            .is_some_and(|items| items.iter().any(|item| item.code == "CAPABILITY_MISSING"))
        {
            sink.push(violation(
                "FALLBACK_UNAUTHORIZED",
                &format!("{base}.fallbacks.required_capabilities"),
            ));
        }
        parsed.push(Fallback {
            agent,
            provider,
            model,
            effort,
            capabilities,
        });
    }
    parsed
}

fn params(
    table: &toml::Table,
    base: &str,
    constraints: &Constraints,
    sink: &mut Vec<Violation>,
) -> ExecuteParams {
    let [
        [timeout_low, timeout_high],
        [attempts_low, attempts_high],
        [rounds_low, rounds_high],
        [concurrency_low, concurrency_high],
    ] = constraints.limit_bounds();
    ExecuteParams {
        timeout_s: bounded(
            table.get("timeout_s"),
            &format!("{base}.timeout_s"),
            timeout_low,
            timeout_high,
            "TIMEOUT_OUT_OF_RANGE",
            sink,
        ),
        max_attempts: bounded(
            table.get("max_attempts"),
            &format!("{base}.max_attempts"),
            attempts_low,
            attempts_high,
            "BUDGET_EXCEEDS_CEILING",
            sink,
        ),
        max_repair_rounds: bounded(
            table.get("max_repair_rounds"),
            &format!("{base}.max_repair_rounds"),
            rounds_low,
            rounds_high,
            "BUDGET_EXCEEDS_CEILING",
            sink,
        ),
        concurrency: bounded(
            table.get("concurrency"),
            &format!("{base}.concurrency"),
            concurrency_low,
            concurrency_high,
            "CONCURRENCY_EXCEEDS_CEILING",
            sink,
        ),
    }
}

fn bounded(
    value: Option<&toml::Value>,
    path: &str,
    low: u32,
    high: u32,
    code: &'static str,
    sink: &mut Vec<Violation>,
) -> Option<u32> {
    let value = value?;
    let Some(number) = value.as_integer() else {
        sink.push(violation("PROFILE_SCHEMA_INVALID", path));
        return None;
    };
    if number < i64::from(low) || number > i64::from(high) {
        sink.push(violation(code, path));
        return None;
    }
    u32::try_from(number).ok()
}

fn capabilities(value: Option<&toml::Value>, base: &str, sink: &mut Vec<Violation>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    let Some(entries) = value.as_array() else {
        sink.push(violation(
            "PROFILE_SCHEMA_INVALID",
            &format!("{base}.required_capabilities"),
        ));
        return Vec::new();
    };
    if entries.is_empty() {
        sink.push(violation(
            "CAPABILITY_MISSING",
            &format!("{base}.required_capabilities"),
        ));
        return Vec::new();
    }
    let mut parsed = Vec::new();
    for entry in entries {
        let Some(name) = entry.as_str() else {
            sink.push(violation(
                "PROFILE_SCHEMA_INVALID",
                &format!("{base}.required_capabilities"),
            ));
            continue;
        };
        if !CAPABILITIES.contains(&name) {
            sink.push(violation(
                "CAPABILITY_MISSING",
                &format!("{base}.required_capabilities"),
            ));
            continue;
        }
        if !parsed.iter().any(|value: &String| value == name) {
            parsed.push(name.to_string());
        }
    }
    parsed
}

fn required_string(
    value: Option<&toml::Value>,
    base: &str,
    key: &str,
    sink: &mut Vec<Violation>,
) -> Option<String> {
    let path = if base.is_empty() {
        key.to_string()
    } else {
        format!("{base}.{key}")
    };
    match value {
        Some(value) => match value.as_str() {
            Some(text) if !text.is_empty() => Some(text.to_string()),
            _ => {
                sink.push(violation("PROFILE_SCHEMA_INVALID", &path));
                None
            }
        },
        None => {
            sink.push(violation("PROFILE_SCHEMA_INVALID", &path));
            None
        }
    }
}

/// Fallback entries may not use empty or missing values as placeholders
/// (Schema §3.6: `FALLBACK_DUPLICATE`); a wrong type stays a schema error.
fn fallback_string(
    table: &toml::Table,
    key: &str,
    base: &str,
    sink: &mut Vec<Violation>,
) -> Option<String> {
    let path = format!("{base}.fallbacks");
    match table.get(key) {
        None => {
            sink.push(violation("FALLBACK_DUPLICATE", &path));
            None
        }
        Some(value) => match value.as_str() {
            Some("") => {
                sink.push(violation("FALLBACK_DUPLICATE", &path));
                None
            }
            Some(text) => Some(text.to_string()),
            None => {
                sink.push(violation(
                    "PROFILE_SCHEMA_INVALID",
                    &format!("{base}.fallbacks.{key}"),
                ));
                None
            }
        },
    }
}

fn string_value(
    value: Option<&toml::Value>,
    path: &str,
    sink: &mut Vec<Violation>,
) -> Option<String> {
    match value {
        Some(value) => match value.as_str() {
            Some(text) => Some(text.to_string()),
            None => {
                sink.push(violation("PROFILE_SCHEMA_INVALID", path));
                None
            }
        },
        None => {
            sink.push(violation("PROFILE_SCHEMA_INVALID", path));
            None
        }
    }
}

fn optional_string(
    value: Option<&toml::Value>,
    path: &str,
    sink: &mut Vec<Violation>,
) -> Option<String> {
    let value = value?;
    match value.as_str() {
        Some(text) => Some(text.to_string()),
        None => {
            sink.push(violation("PROFILE_SCHEMA_INVALID", path));
            None
        }
    }
}

fn is_param_key(key: &str) -> bool {
    matches!(
        key,
        "timeout_s" | "max_attempts" | "max_repair_rounds" | "concurrency"
    )
}

pub(crate) fn list_in(settings: &ProfileSettings) -> Result<Vec<(String, String)>, LoadError> {
    let (profiles, root) = match open_profiles(settings) {
        Ok(found) => found,
        Err(LoadError::Unknown) => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let directory = rustix::fs::Dir::read_from(&profiles).map_err(|_| LoadError::Path)?;
    let mut names = Vec::new();
    for entry in directory {
        let Ok(entry) = entry else {
            return Err(LoadError::Path);
        };
        let Some(file_name) = entry.file_name().to_str().ok() else {
            continue;
        };
        let Some(stem) = file_name.strip_suffix(".toml") else {
            continue;
        };
        if name_pattern_ok(stem) {
            let path = root.join(file_name).to_string_lossy().into_owned();
            names.push((stem.to_owned(), path));
        }
    }
    names.sort();
    names.dedup();
    Ok(names)
}

pub(crate) fn name_pattern_ok(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return false;
    }
    bytes[1..].iter().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
    })
}

fn violation(code: &'static str, path: &str) -> Violation {
    Violation {
        code,
        path: path.to_string(),
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

fn open_directory(path: &Path) -> Result<OwnedFd, LoadError> {
    use rustix::fs::{Mode, OFlags, open};
    open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| LoadError::Path)
}

fn open_component(parent: impl AsFd, name: &str) -> Result<OwnedFd, LoadError> {
    open_component_os(&parent, std::ffi::OsStr::new(name))
}

fn open_component_os(parent: impl AsFd, name: &std::ffi::OsStr) -> Result<OwnedFd, LoadError> {
    use rustix::fs::{Mode, OFlags, openat};
    openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(open_error)
}

fn open_file(parent: impl AsFd, name: &str) -> Result<fs::File, LoadError> {
    use rustix::fs::{Mode, OFlags, openat};
    let fd = openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(open_error)?;
    Ok(fs::File::from(fd))
}

/// A missing `agyflow/`, `profiles/` or `<name>.toml` means the selected
/// Profile does not exist; every other open failure is a path defect.
fn open_error(error: rustix::io::Errno) -> LoadError {
    if error == rustix::io::Errno::NOENT {
        LoadError::Unknown
    } else {
        LoadError::Path
    }
}

fn read_limited(file: fs::File) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > MAX_PROFILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid file"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_PROFILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_PROFILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "file too large"));
    }
    Ok(bytes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    pub(crate) const DOC: &str = r#"
schema = "agyflow.profile"
version = 1
name = "standard"
description = "baseline"

[defaults]
timeout_s = 1800
max_attempts = 4
max_repair_rounds = 3
concurrency = 1

[roles.R0_CONTROLLER]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_hydrogen_medium"
effort = "medium"
required_capabilities = ["model_call", "read_only"]

[roles.R2_ARCHITECT]
agent = "codex"
provider = "chatgpt-plus"
model = "codex_gpt_6_2_astra"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[roles.R3_PRIMARY_DEVELOPER]
agent = "opencode"
provider = "zhipuai-coding-plan"
model = "opencode_glm_5_4"
required_capabilities = ["model_call", "worktree_write"]

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "google"
model = "opencode_gemini_4_hydrogen"
required_capabilities = ["model_call", "worktree_write"]

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "deepseek"
model = "opencode_deepseek_flash"
required_capabilities = ["model_call", "worktree_write"]

[roles.R4_SECONDARY_DEVELOPER]
agent = "opencode"
provider = "zhipuai-coding-plan"
model = "opencode_glm_5_3_flash"
required_capabilities = ["model_call", "worktree_write"]

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "google"
model = "opencode_gemini_4_hydrogen"
required_capabilities = ["model_call", "worktree_write"]

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "deepseek"
model = "opencode_deepseek_flash"
required_capabilities = ["model_call", "worktree_write"]

[roles.R7_SCIENTIFIC_ANALYST]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_neon_high"
effort = "high"
required_capabilities = ["model_call", "read_only"]

[roles.R8_INDEPENDENT_REVIEWER]
agent = "codex"
provider = "chatgpt-plus"
model = "codex_gpt_6_2_sol"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_neon_high"
effort = "high"
required_capabilities = ["model_call", "read_only"]
"#;

    fn codes(doc: &str) -> Vec<&'static str> {
        match parse(doc, Some("standard")) {
            Ok(_) => Vec::new(),
            Err(violations) => violations.into_iter().map(|item| item.code).collect(),
        }
    }

    #[test]
    fn a_complete_profile_parses_and_is_stable() {
        let profile = match parse(DOC, Some("standard")) {
            Ok(profile) => profile,
            Err(violations) => panic!("valid profile rejected: {violations:?}"),
        };
        assert_eq!(profile.roles.len(), 6);
        assert_eq!(profile.roles["R3_PRIMARY_DEVELOPER"].fallbacks.len(), 2);
        assert_eq!(
            fingerprint(&profile),
            fingerprint(&parse(DOC, Some("standard")).expect("stable parse"))
        );
        assert_eq!(profile.source_sha256.len(), 64);
    }

    #[test]
    fn schema_version_and_name_are_enforced() {
        assert!(
            codes(&DOC.replace("agyflow.profile", "other")).contains(&"PROFILE_SCHEMA_INVALID")
        );
        assert!(
            codes(&DOC.replace("version = 1", "version = 2")).contains(&"PROFILE_SCHEMA_INVALID")
        );
        assert!(
            codes(&DOC.replace("name = \"standard\"", "name = \"Standard\""))
                .contains(&"PROFILE_NAME_INVALID")
        );
        // The filename matches, so only the grammar can reject this one.
        assert!(matches!(
            parse(
                &DOC.replace("name = \"standard\"", "name = \"Standard\""),
                Some("Standard")
            ),
            Err(ref violations)
                if violations.iter().any(|item| item.code == "PROFILE_NAME_INVALID")
        ));
        assert!(codes(DOC).is_empty());
        assert!(matches!(
            parse(DOC, Some("other")),
            Err(ref violations) if violations.iter().any(|item| item.code == "PROFILE_NAME_INVALID")
        ));
    }

    #[test]
    fn description_is_bounded_and_control_free() {
        assert!(
            codes(&DOC.replace("\"baseline\"", &format!("\"{}\"", "x".repeat(257))))
                .contains(&"PROFILE_SCHEMA_INVALID")
        );
        assert!(
            codes(&DOC.replace("\"baseline\"", "\"bad\\u0007\""))
                .contains(&"PROFILE_SCHEMA_INVALID")
        );
    }

    #[test]
    fn unknown_fields_never_echo_the_key() {
        let doc = DOC.replace(
            "schema = \"agyflow.profile\"",
            "surprise = 1\nschema = \"agyflow.profile\"",
        );
        let violations = match parse(&doc, Some("standard")) {
            Err(violations) => violations,
            Ok(_) => panic!("unknown top-level key must fail"),
        };
        assert!(violations.iter().any(|item| {
            item.code == "PROFILE_UNKNOWN_FIELD" && item.path == "[REDACTED_FIELD]"
        }));
        assert!(!violations.iter().any(|item| item.path.contains("surprise")));

        let doc = DOC.replace(
            "[roles.R0_CONTROLLER]",
            "[roles.secret_role]\nagent = \"agy\"\nprovider = \"x\"\nmodel = \"y\"\n\n[roles.R0_CONTROLLER]",
        );
        let violations = match parse(&doc, Some("standard")) {
            Err(violations) => violations,
            Ok(_) => panic!("unknown slot must fail"),
        };
        assert!(
            violations.iter().any(|item| {
                item.code == "ROLE_UNKNOWN" && item.path == "roles.[REDACTED_ROLE]"
            })
        );
        assert!(
            !violations
                .iter()
                .any(|item| item.path.contains("secret_role"))
        );
    }

    #[test]
    fn model_id_and_unknown_role_fields_are_rejected() {
        let doc = DOC.replace(
            "model = \"agy_gemini_hydrogen_medium\"",
            "model = \"agy_gemini_hydrogen_medium\"\nmodel_id = \"gemini-4-hydrogen-medium\"",
        );
        let violations = match parse(&doc, Some("standard")) {
            Ok(_) => panic!("model_id must be forbidden"),
            Err(violations) => violations,
        };
        assert!(violations.iter().any(|item| {
            item.code == "PROFILE_UNKNOWN_FIELD"
                && item.path == "roles.R0_CONTROLLER.[REDACTED_FIELD]"
        }));
    }

    #[test]
    fn execute_parameters_are_capped() {
        for (from, to, code) in [
            (
                "timeout_s = 1800",
                "timeout_s = 1801",
                "TIMEOUT_OUT_OF_RANGE",
            ),
            ("timeout_s = 1800", "timeout_s = 59", "TIMEOUT_OUT_OF_RANGE"),
            (
                "max_attempts = 4",
                "max_attempts = 5",
                "BUDGET_EXCEEDS_CEILING",
            ),
            (
                "max_attempts = 4",
                "max_attempts = 0",
                "BUDGET_EXCEEDS_CEILING",
            ),
            (
                "max_repair_rounds = 3",
                "max_repair_rounds = 4",
                "BUDGET_EXCEEDS_CEILING",
            ),
            (
                "concurrency = 1",
                "concurrency = 2",
                "CONCURRENCY_EXCEEDS_CEILING",
            ),
        ] {
            assert!(
                codes(&DOC.replace(from, to)).contains(&code),
                "{to} must fail"
            );
        }
    }

    #[test]
    fn capabilities_must_be_known_and_non_empty() {
        assert!(
            codes(&DOC.replace(
                "required_capabilities = [\"model_call\", \"read_only\"]",
                "required_capabilities = []"
            ))
            .contains(&"CAPABILITY_MISSING")
        );
        assert!(
            codes(&DOC.replace(
                "required_capabilities = [\"model_call\", \"read_only\"]",
                "required_capabilities = [\"telepathy\"]"
            ))
            .contains(&"CAPABILITY_MISSING")
        );
        let fallback_capability = DOC.replace(
            "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"\nrequired_capabilities = [\"model_call\", \"worktree_write\"]",
            "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"\nrequired_capabilities = []",
        );
        assert_ne!(fallback_capability, DOC);
        let found = codes(&fallback_capability);
        assert!(found.contains(&"CAPABILITY_MISSING"), "{found:?}");
        assert!(found.contains(&"FALLBACK_UNAUTHORIZED"), "{found:?}");
    }

    #[test]
    fn fallback_counts_and_uniqueness_are_structural() {
        // Duplicate model keys inside one chain.
        let duplicate = DOC.replace(
            "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"deepseek\"\nmodel = \"opencode_deepseek_flash\"",
            "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"",
        );
        assert_ne!(duplicate, DOC);
        assert!(codes(&duplicate).contains(&"FALLBACK_DUPLICATE"));

        // A controller fallback is forbidden.
        let controller = DOC.replace(
            "required_capabilities = [\"model_call\", \"read_only\"]\n\n[roles.R2_ARCHITECT]",
            "required_capabilities = [\"model_call\", \"read_only\"]\n\n[[roles.R0_CONTROLLER.fallbacks]]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_neon_high\"\n\n[roles.R2_ARCHITECT]",
        );
        assert_ne!(controller, DOC);
        assert!(codes(&controller).contains(&"CONTROLLER_FALLBACK_FORBIDDEN"));

        // A missing or empty fallback member is a placeholder, not a skip.
        let placeholder = DOC.replace(
            "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_neon_high\"",
            "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"\"",
        );
        assert_ne!(placeholder, DOC);
        assert!(codes(&placeholder).contains(&"FALLBACK_DUPLICATE"));

        // A third developer fallback exceeds the two-entry ceiling.
        let too_many = DOC.replace(
            "[roles.R4_SECONDARY_DEVELOPER]",
            "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"zhipuai-coding-plan\"\nmodel = \"opencode_glm_5_4\"\n\n[roles.R4_SECONDARY_DEVELOPER]",
        );
        assert_ne!(too_many, DOC);
        assert!(codes(&too_many).contains(&"FALLBACK_CHAIN_TOO_LONG"));

        // R7 may never escalate: any fallback is a structural violation.
        let escalation = DOC.replace(
            "[roles.R8_INDEPENDENT_REVIEWER]",
            "[[roles.R7_SCIENTIFIC_ANALYST.fallbacks]]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_neon_high\"\n\n[roles.R8_INDEPENDENT_REVIEWER]",
        );
        assert_ne!(escalation, DOC);
        assert!(codes(&escalation).contains(&"ESCALATION_FORBIDDEN"));
    }

    #[test]
    fn missing_required_roles_are_reported_per_slot() {
        let doc = DOC.replace("[roles.R2_ARCHITECT]", "[roles.R1_SENIOR_PLANNER]");
        let codes = codes(&doc);
        assert!(codes.contains(&"ROLE_NOT_AUTHORIZED"));
        assert!(codes.contains(&"ROLE_BINDING_MISSING"));
    }

    #[test]
    fn fingerprint_ignores_key_order_and_description_but_not_content() {
        let first = parse(DOC, Some("standard")).expect("valid");
        let reordered = DOC.replace(
            "schema = \"agyflow.profile\"\nversion = 1\nname = \"standard\"",
            "name = \"standard\"\nversion = 1\nschema = \"agyflow.profile\"",
        );
        let second = parse(&reordered, Some("standard")).expect("valid");
        assert_eq!(fingerprint(&first), fingerprint(&second));

        let described = DOC.replace("description = \"baseline\"", "description = \"other\"");
        let third = parse(&described, Some("standard")).expect("valid");
        assert_eq!(fingerprint(&first), fingerprint(&third));

        let changed = DOC.replace(
            "model = \"opencode_glm_5_4\"",
            "model = \"opencode_glm_5_3_flash\"",
        );
        let fourth = parse(&changed, Some("standard")).expect("valid");
        assert_ne!(fingerprint(&first), fingerprint(&fourth));
    }

    #[test]
    fn canonical_form_is_the_document_without_description() {
        let profile = parse(DOC, Some("standard")).expect("valid");
        let mut root: toml::Table = toml::from_str(DOC).expect("toml");
        root.remove("description");
        let expected = serde_json::to_string(&root).expect("json");
        assert_eq!(canonical_json(&profile), expected);
        assert!(!canonical_json(&profile).contains("baseline"));

        // Description is the only removed field; whitespace and key order in
        // the source do not reach `P`.
        let spaced = DOC.replace(
            "schema = \"agyflow.profile\"",
            "schema   =   \"agyflow.profile\"",
        );
        let profile = parse(&spaced, Some("standard")).expect("valid");
        assert_eq!(canonical_json(&profile), expected);
    }

    #[test]
    fn fingerprint_uses_the_frozen_domain_and_length_frame() {
        let profile = parse(DOC, Some("standard")).expect("valid");
        let canonical = canonical_json(&profile);
        let mut digest = Sha256::new();
        digest.update(b"agyflow/profile/v1\0");
        digest.update((canonical.len() as u64).to_be_bytes());
        digest.update(canonical.as_bytes());
        assert_eq!(fingerprint(&profile), hex(&digest.finalize()));

        let unframed = hex(&Sha256::digest(canonical.as_bytes()));
        assert_ne!(fingerprint(&profile), unframed);
    }

    #[test]
    fn invalid_names_never_reach_the_filesystem() {
        for name in [
            "../standard",
            "Standard",
            "",
            "a/b",
            "x".repeat(65).as_str(),
        ] {
            assert!(matches!(
                profile_load(name),
                LoadError::Invalid(violations)
                    if violations.iter().any(|item| item.code == "PROFILE_NAME_INVALID")
            ));
        }
    }

    #[test]
    fn a_bom_and_a_toml_syntax_error_are_document_defects() {
        assert!(codes(&format!("{}{DOC}", '\u{feff}')).contains(&"PROFILE_SCHEMA_INVALID"));
        assert!(
            codes(&DOC.replace("schema = \"agyflow.profile\"", "schema = \"agyflow.profile"))
                .contains(&"PROFILE_SCHEMA_INVALID")
        );
    }

    #[test]
    fn a_divergent_constraint_table_fails_closed() {
        let constraints = crate::constraints::divergent_for_test();
        match parse_with(DOC, Some("standard"), &constraints) {
            Ok(_) => panic!("a divergent slot table must be rejected"),
            Err(violations) => assert!(violations.iter().any(|item| {
                item.code == "PROFILE_SCHEMA_INVALID" && item.path == "constraints"
            })),
        }
    }

    #[test]
    fn a_wrong_typed_fallback_member_names_the_fallback() {
        let doc = DOC.replace(
            "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"",
            "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = 5",
        );
        assert_ne!(doc, DOC);
        match parse(&doc, Some("standard")) {
            Ok(_) => panic!("a wrong-typed fallback member must be rejected"),
            Err(violations) => assert!(violations.iter().any(|item| {
                item.code == "PROFILE_SCHEMA_INVALID"
                    && item.path == "roles.R8_INDEPENDENT_REVIEWER.fallbacks.agent"
            })),
        }
    }

    fn profile_load(name: &str) -> LoadError {
        let settings = ProfileSettings {
            dir: PathBuf::from("/nonexistent-profiles"),
            xdg: None,
            xdg_missing: false,
            default: None,
            project_selection: crate::config::ProjectSelection::Deny,
            allowed: Vec::new(),
            require_project_fingerprint: true,
        };
        load_in(&settings, name).expect_err("invalid names must not resolve")
    }
}
