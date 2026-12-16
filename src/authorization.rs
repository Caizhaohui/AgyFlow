//! Authorization-record directory reading, structural validation, revocation
//! and diagnostics (4A-4).
//!
//! Records are read-only inputs. This module only owns the record-document
//! layer: dirfd traversal, strict TOML/field validation, directory-wide id
//! uniqueness, revocations and the §11 violation vocabulary. The final
//! effective-binding predicate lives in `effective.rs`; Runtime v2 consumption
//! remains blocked on the Runtime contract.

use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs,
    io::Read,
    os::fd::OwnedFd,
    os::unix::ffi::OsStrExt,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    config::AuthorizationSettings,
    profile::{AUTHORIZED_SLOTS, KNOWN_SLOTS, Violation},
    project::Project,
};

const MAX_RECORD_BYTES: u64 = 16 * 1024;
const DIR_FLAGS: rustix::fs::OFlags = rustix::fs::OFlags::RDONLY
    .union(rustix::fs::OFlags::DIRECTORY)
    .union(rustix::fs::OFlags::NOFOLLOW)
    .union(rustix::fs::OFlags::CLOEXEC);
const FILE_FLAGS: rustix::fs::OFlags = rustix::fs::OFlags::RDONLY
    .union(rustix::fs::OFlags::NOFOLLOW)
    .union(rustix::fs::OFlags::NONBLOCK)
    .union(rustix::fs::OFlags::CLOEXEC);

pub(crate) const AUTHORIZATION_RECORD_INVALID: &str = "AUTHORIZATION_RECORD_INVALID";
pub(crate) const AUTHORIZATION_RECORD_DUPLICATE: &str = "AUTHORIZATION_RECORD_DUPLICATE";
pub(crate) const AUTHORIZATION_RECORD_AMBIGUOUS: &str = "AUTHORIZATION_RECORD_AMBIGUOUS";
pub(crate) const AUTHORIZATION_RECORD_REVOKED: &str = "AUTHORIZATION_RECORD_REVOKED";
pub(crate) const AUTHORIZATION_RECORD_NOT_YET_VALID: &str = "AUTHORIZATION_RECORD_NOT_YET_VALID";
pub(crate) const AUTHORIZATION_RECORD_EXPIRED: &str = "AUTHORIZATION_RECORD_EXPIRED";
pub(crate) const AUTHORIZATION_RECORD_MISMATCH: &str = "AUTHORIZATION_RECORD_MISMATCH";

const RECORD_KEYS: [&str; 15] = [
    "schema",
    "version",
    "id",
    "issuer",
    "review_ref",
    "issued_at",
    "not_before",
    "expires_at",
    "project_id",
    "worktree_id",
    "profile_fingerprint",
    "policy_fingerprint",
    "constraints_fingerprint",
    "roles",
    "reason",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct RecordSummary {
    pub(crate) id: String,
    pub(crate) sha256: String,
    pub(crate) expires_at: String,
    pub(crate) roles: Vec<String>,
}

#[derive(Debug, Clone)]
struct Record {
    id: String,
    not_before: i64,
    expires_at: i64,
    expires_at_text: String,
    project_id: String,
    worktree_id: Option<String>,
    profile_fingerprint: String,
    policy_fingerprint: String,
    constraints_fingerprint: String,
    roles: Vec<String>,
    sha256: String,
}

impl Record {
    fn summary(&self) -> RecordSummary {
        RecordSummary {
            id: self.id.clone(),
            sha256: self.sha256.clone(),
            expires_at: self.expires_at_text.clone(),
            roles: self.roles.clone(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RecordSnapshot {
    records: Vec<Record>,
    revocations: BTreeSet<String>,
    structural_violations: Vec<Violation>,
    set_ok: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Context {
    pub(crate) snapshot: RecordSnapshot,
    pub(crate) project_id: String,
    pub(crate) worktree_id: String,
    pub(crate) now: i64,
}

impl Context {
    pub(crate) fn load(settings: &AuthorizationSettings, project: &Project) -> Self {
        Self::load_at(settings, project, now_unix_seconds())
    }

    pub(crate) fn load_at(settings: &AuthorizationSettings, project: &Project, now: i64) -> Self {
        Self {
            snapshot: RecordSnapshot::load(settings, project),
            project_id: project.id.clone(),
            worktree_id: project.worktree_id.clone(),
            now,
        }
    }
}

pub(crate) struct RecordEvaluation {
    pub(crate) violations: Vec<Violation>,
    pub(crate) record_gate_ok: bool,
    pub(crate) active: Vec<RecordSummary>,
    pub(crate) contributor: Option<RecordSummary>,
}

pub(crate) fn now_unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
        .unwrap_or(0)
}

fn violation(code: &'static str, path: impl Into<String>) -> Violation {
    Violation {
        code,
        path: path.into(),
    }
}

fn push_unique(sink: &mut Vec<Violation>, code: &'static str, path: String) {
    if !sink
        .iter()
        .any(|item| item.code == code && item.path == path)
    {
        sink.push(violation(code, path));
    }
}

fn violation_priority(code: &str) -> u8 {
    match code {
        AUTHORIZATION_RECORD_INVALID | "ROLE_NOT_AUTHORIZED" | "ROLE_UNKNOWN" => 1,
        AUTHORIZATION_RECORD_DUPLICATE => 2,
        AUTHORIZATION_RECORD_AMBIGUOUS => 3,
        AUTHORIZATION_RECORD_REVOKED => 4,
        AUTHORIZATION_RECORD_NOT_YET_VALID => 5,
        AUTHORIZATION_RECORD_EXPIRED => 6,
        AUTHORIZATION_RECORD_MISMATCH => 7,
        _ => 8,
    }
}

fn sort_record_violations(violations: &mut [Violation]) {
    violations.sort_by(|left, right| {
        violation_priority(left.code)
            .cmp(&violation_priority(right.code))
            .then_with(|| match (record_key(&left.path), record_key(&right.path)) {
                (Some((left_id, left_slot)), Some((right_id, right_slot))) => left_id
                    .cmp(right_id)
                    .then_with(|| left_slot.cmp(right_slot)),
                _ => left.path.cmp(&right.path),
            })
            .then_with(|| left.path.cmp(&right.path))
            .then_with(|| left.code.cmp(right.code))
    });
}

fn record_key(path: &str) -> Option<(&str, &str)> {
    if path == "authorization_record" {
        return Some(("", ""));
    }
    if path == "authorization_record.revoked" {
        return Some(("revoked", ""));
    }
    let rest = path.strip_prefix("authorization_record.")?;
    match rest.split_once(".roles.") {
        Some((id, slot)) => Some((id, slot)),
        None => Some((rest, "")),
    }
}

fn record_path(id: &str) -> String {
    format!("authorization_record.{id}")
}

fn record_base(id_hint: Option<&str>) -> String {
    match id_hint {
        Some(id) => record_path(id),
        None => "authorization_record.[REDACTED_ID]".to_owned(),
    }
}

impl RecordSnapshot {
    pub(crate) fn empty() -> Self {
        Self {
            records: Vec::new(),
            revocations: BTreeSet::new(),
            structural_violations: Vec::new(),
            set_ok: true,
        }
    }

    fn invalid() -> Self {
        Self {
            records: Vec::new(),
            revocations: BTreeSet::new(),
            structural_violations: vec![violation(
                AUTHORIZATION_RECORD_INVALID,
                "authorization_record",
            )],
            set_ok: false,
        }
    }

    pub(crate) fn has_structural_failure(&self) -> bool {
        !self.set_ok
    }

    pub(crate) fn sorted_structural_violations(&self) -> Vec<Violation> {
        let mut violations = self.structural_violations.clone();
        sort_record_violations(&mut violations);
        violations
    }

    pub(crate) fn load(settings: &AuthorizationSettings, project: &Project) -> Self {
        // Project.root is already the canonical worktree root from
        // Project::discover; do not re-resolve it here or the containment check
        // could diverge from the worktree_id used for record binding.
        let project_root = lexical_normalize(&project.root);
        let directory = if let Some(pinned_root) = &settings.xdg {
            if settings.xdg_missing {
                let candidate = lexical_normalize(&settings.dir);
                if candidate.starts_with(&project_root) {
                    return Self::invalid();
                }
                return Self::empty();
            }
            let candidate = pinned_root.join("agyflow").join("authorizations");
            if lexical_normalize(&candidate).starts_with(&project_root) {
                return Self::invalid();
            }
            let root = match open_pinned_directory(pinned_root) {
                Ok(Some(fd)) => fd,
                Ok(None) | Err(()) => return Self::invalid(),
            };
            let Some(agyflow) = open_optional_component(&root, "agyflow") else {
                return Self::invalid();
            };
            let Some(agyflow) = agyflow else {
                return Self::empty();
            };
            let Some(authorizations) = open_optional_component(&agyflow, "authorizations") else {
                return Self::invalid();
            };
            let Some(authorizations) = authorizations else {
                return Self::empty();
            };
            authorizations
        } else {
            let components = match custom_components(&settings.dir) {
                Ok(components) => components,
                Err(()) => return Self::invalid(),
            };
            let mut candidate = PathBuf::from("/");
            for name in &components {
                candidate.push(name);
            }
            if lexical_normalize(&candidate).starts_with(&project_root) {
                return Self::invalid();
            }
            let mut current = match open_directory(Path::new("/")) {
                Ok(fd) => fd,
                Err(()) => return Self::invalid(),
            };
            let mut missing = false;
            for name in components {
                match rustix::fs::openat(&current, name, DIR_FLAGS, rustix::fs::Mode::empty()) {
                    Ok(next) => current = next,
                    Err(rustix::io::Errno::NOENT) => {
                        missing = true;
                        break;
                    }
                    Err(_) => return Self::invalid(),
                }
            }
            if missing {
                return Self::empty();
            }
            current
        };
        enumerate_directory(&directory)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn evaluate(
        &self,
        profile_fingerprint: &str,
        policy_fingerprint: &str,
        constraints_fingerprint: &str,
        project_id: &str,
        worktree_id: &str,
        now: i64,
        deviating_slots: &BTreeSet<String>,
    ) -> RecordEvaluation {
        let mut violations = self.structural_violations.clone();
        let mut active_indices = Vec::new();
        for (index, record) in self.records.iter().enumerate() {
            // Other projects' structurally valid records are ignored.
            if record.project_id != project_id {
                continue;
            }
            let path = record_path(&record.id);
            if self.revocations.contains(&record.id) {
                push_unique(&mut violations, AUTHORIZATION_RECORD_REVOKED, path);
                continue;
            }
            if now < record.not_before.saturating_sub(60) {
                push_unique(&mut violations, AUTHORIZATION_RECORD_NOT_YET_VALID, path);
                continue;
            }
            if now >= record.expires_at.saturating_add(60) {
                push_unique(&mut violations, AUTHORIZATION_RECORD_EXPIRED, path);
                continue;
            }
            let core_match = record.profile_fingerprint == profile_fingerprint
                && record.policy_fingerprint == policy_fingerprint
                && record.constraints_fingerprint == constraints_fingerprint;
            let worktree_match = record
                .worktree_id
                .as_deref()
                .is_none_or(|value| value == worktree_id);
            if !(core_match && worktree_match) {
                push_unique(&mut violations, AUTHORIZATION_RECORD_MISMATCH, path);
                continue;
            }
            active_indices.push(index);
        }
        let active: Vec<&Record> = active_indices
            .into_iter()
            .filter_map(|index| self.records.get(index))
            .collect();
        let mut overlapping = BTreeSet::new();
        for (left_index, left) in active.iter().enumerate() {
            for right in active.iter().skip(left_index + 1) {
                if left
                    .roles
                    .iter()
                    .any(|role| right.roles.iter().any(|other| other == role))
                {
                    overlapping.insert(left.id.clone());
                    overlapping.insert(right.id.clone());
                }
            }
        }
        let contributors: Vec<&Record> = active
            .iter()
            .copied()
            .filter(|record| {
                record
                    .roles
                    .iter()
                    .any(|role| deviating_slots.contains(role))
            })
            .collect();
        let multi_contributor = contributors.len() > 1;
        let mut ambiguous = overlapping;
        if multi_contributor {
            for record in &contributors {
                ambiguous.insert(record.id.clone());
            }
        }
        for id in &ambiguous {
            push_unique(
                &mut violations,
                AUTHORIZATION_RECORD_AMBIGUOUS,
                record_path(id),
            );
        }
        let has_ambiguity = !ambiguous.is_empty();
        let record_gate_ok = self.set_ok && !has_ambiguity;
        let contributor = if record_gate_ok && contributors.len() == 1 {
            contributors.first().map(|record| record.summary())
        } else {
            None
        };
        sort_record_violations(&mut violations);
        RecordEvaluation {
            violations,
            record_gate_ok,
            active: active.iter().map(|record| record.summary()).collect(),
            contributor,
        }
    }
}

fn open_directory(path: &Path) -> Result<OwnedFd, ()> {
    rustix::fs::open(path, DIR_FLAGS, rustix::fs::Mode::empty()).map_err(|_| ())
}

fn open_optional_component(parent: &OwnedFd, name: &str) -> Option<Option<OwnedFd>> {
    match rustix::fs::openat(parent, name, DIR_FLAGS, rustix::fs::Mode::empty()) {
        Ok(fd) => Some(Some(fd)),
        Err(rustix::io::Errno::NOENT) => Some(None),
        Err(_) => None,
    }
}

fn open_pinned_directory(path: &Path) -> Result<Option<OwnedFd>, ()> {
    let components = custom_components(path)?;
    let mut current = open_directory(Path::new("/"))?;
    for name in components {
        match rustix::fs::openat(&current, name, DIR_FLAGS, rustix::fs::Mode::empty()) {
            Ok(next) => current = next,
            Err(rustix::io::Errno::NOENT) => return Ok(None),
            Err(_) => return Err(()),
        }
    }
    Ok(Some(current))
}

fn custom_components(dir: &Path) -> Result<Vec<&OsStr>, ()> {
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
        components.push(OsStr::from_bytes(segment));
    }
    Ok(components)
}

fn lexical_normalize(path: &Path) -> PathBuf {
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

fn enumerate_directory(directory: &OwnedFd) -> RecordSnapshot {
    let mut snapshot = RecordSnapshot::empty();
    let entries = match rustix::fs::Dir::read_from(directory) {
        Ok(entries) => entries,
        Err(_) => return RecordSnapshot::invalid(),
    };
    let mut names = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            return RecordSnapshot::invalid();
        };
        let bytes = entry.file_name().to_bytes();
        if bytes == b"." || bytes == b".." {
            continue;
        }
        if bytes.ends_with(b".toml") {
            names.push(bytes.to_vec());
        }
    }
    names.sort();
    let mut records = Vec::new();
    for name_bytes in names {
        let revoked_name = name_bytes == b"revoked.toml";
        let error_path = if revoked_name {
            "authorization_record.revoked"
        } else {
            "authorization_record"
        };
        let file = match rustix::fs::openat(
            directory,
            OsStr::from_bytes(&name_bytes),
            FILE_FLAGS,
            rustix::fs::Mode::empty(),
        ) {
            Ok(fd) => fs::File::from(fd),
            Err(_) => {
                snapshot.set_ok = false;
                push_unique(
                    &mut snapshot.structural_violations,
                    AUTHORIZATION_RECORD_INVALID,
                    error_path.to_owned(),
                );
                continue;
            }
        };
        let bytes = match read_limited(file) {
            Ok(bytes) => bytes,
            Err(()) => {
                snapshot.set_ok = false;
                push_unique(
                    &mut snapshot.structural_violations,
                    AUTHORIZATION_RECORD_INVALID,
                    error_path.to_owned(),
                );
                continue;
            }
        };
        let Some(text) = decode_text(&bytes) else {
            snapshot.set_ok = false;
            push_unique(
                &mut snapshot.structural_violations,
                AUTHORIZATION_RECORD_INVALID,
                error_path.to_owned(),
            );
            continue;
        };
        if revoked_name {
            match parse_revocations(text) {
                Ok(ids) => snapshot.revocations = ids,
                Err(violations) => {
                    snapshot.set_ok = false;
                    for item in violations {
                        push_unique(&mut snapshot.structural_violations, item.code, item.path);
                    }
                }
            }
            continue;
        }
        let (record, violations) = parse_record(text, &bytes);
        if !violations.is_empty() {
            snapshot.set_ok = false;
            for item in violations {
                push_unique(&mut snapshot.structural_violations, item.code, item.path);
            }
        }
        if let Some(record) = record {
            records.push(record);
        }
    }
    // Directory-wide id uniqueness; duplicated ids are represented only by the
    // DUPLICATE diagnostic and do not enter per-record evaluation.
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for record in &records {
        *counts.entry(record.id.as_str()).or_insert(0) += 1;
    }
    let duplicate_ids: BTreeSet<String> = counts
        .iter()
        .filter(|(_, count)| **count > 1)
        .map(|(id, _)| (*id).to_owned())
        .collect();
    for record in records {
        if duplicate_ids.contains(&record.id) {
            snapshot.set_ok = false;
            push_unique(
                &mut snapshot.structural_violations,
                AUTHORIZATION_RECORD_DUPLICATE,
                record_path(&record.id),
            );
        } else {
            snapshot.records.push(record);
        }
    }
    snapshot
}

fn read_limited(mut file: fs::File) -> Result<Vec<u8>, ()> {
    let metadata = file.metadata().map_err(|_| ())?;
    if !metadata.is_file() || metadata.len() > MAX_RECORD_BYTES {
        return Err(());
    }
    let mut bytes = Vec::new();
    file.by_ref()
        .take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err(());
    }
    Ok(bytes)
}

fn decode_text(bytes: &[u8]) -> Option<&str> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return None;
    }
    std::str::from_utf8(bytes).ok()
}

/// Shared TOML 1.0 dialect guard: reject TOML 1.1-only string escapes
/// (`\xHH`, `\e`) and TOML 1.1 multiline/trailing-comma inline tables so
/// Rust and the Python tomllib oracle accept the same document language.
fn toml_dialect_supported(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut containers: Vec<u8> = Vec::new();
    while index < bytes.len() {
        match bytes[index] {
            b'#' => {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'"' => {
                let triple =
                    bytes.get(index + 1) == Some(&b'"') && bytes.get(index + 2) == Some(&b'"');
                if triple {
                    index += 3;
                    while index < bytes.len() {
                        if bytes[index] == b'\\' {
                            index += 1;
                            if index < bytes.len() {
                                if matches!(bytes[index], b'x' | b'e') {
                                    return false;
                                }
                                index += 1;
                            }
                        } else if bytes[index] == b'"' {
                            let run = bytes[index..]
                                .iter()
                                .take_while(|byte| **byte == b'"')
                                .count();
                            index += run;
                            if run >= 3 {
                                break;
                            }
                        } else {
                            index += 1;
                        }
                    }
                } else {
                    index += 1;
                    while index < bytes.len() && bytes[index] != b'"' && bytes[index] != b'\n' {
                        if bytes[index] == b'\\' {
                            index += 1;
                            if index < bytes.len() {
                                if matches!(bytes[index], b'x' | b'e') {
                                    return false;
                                }
                                index += 1;
                            }
                        } else {
                            index += 1;
                        }
                    }
                    if index < bytes.len() && bytes[index] == b'"' {
                        index += 1;
                    }
                }
            }
            b'\'' => {
                let triple =
                    bytes.get(index + 1) == Some(&b'\'') && bytes.get(index + 2) == Some(&b'\'');
                if triple {
                    index += 3;
                    while index < bytes.len() {
                        if bytes[index] == b'\'' {
                            let run = bytes[index..]
                                .iter()
                                .take_while(|byte| **byte == b'\'')
                                .count();
                            index += run;
                            if run >= 3 {
                                break;
                            }
                        } else {
                            index += 1;
                        }
                    }
                } else {
                    index += 1;
                    while index < bytes.len() && bytes[index] != b'\'' && bytes[index] != b'\n' {
                        index += 1;
                    }
                    if index < bytes.len() && bytes[index] == b'\'' {
                        index += 1;
                    }
                }
            }
            b'0'..=b'9' => {
                if index + 5 <= bytes.len()
                    && bytes[index + 1].is_ascii_digit()
                    && bytes[index + 2] == b':'
                    && bytes[index + 3].is_ascii_digit()
                    && bytes[index + 4].is_ascii_digit()
                {
                    let preceded_by_boundary = index == 0 || {
                        let previous = bytes[index - 1];
                        !previous.is_ascii_digit()
                            && previous != b':'
                            && previous != b'+'
                            && previous != b'-'
                    };
                    if preceded_by_boundary {
                        if bytes.get(index + 5) == Some(&b':') {
                            if let (Some(&tens), Some(&ones)) =
                                (bytes.get(index + 6), bytes.get(index + 7))
                                && tens.is_ascii_digit()
                                && ones.is_ascii_digit()
                                && (tens - b'0') * 10 + (ones - b'0') > 59
                            {
                                return false;
                            }
                        } else {
                            return false;
                        }
                    }
                }
                index += 1;
            }
            b'{' => {
                containers.push(b'{');
                index += 1;
            }
            b'[' => {
                containers.push(b'[');
                index += 1;
            }
            b'}' | b']' => {
                containers.pop();
                index += 1;
            }
            b'\n' | b'\r' if containers.last() == Some(&b'{') => return false,
            b',' if containers.last() == Some(&b'{') => {
                let mut next = index + 1;
                while next < bytes.len() && matches!(bytes[next], b' ' | b'\t') {
                    next += 1;
                }
                if bytes.get(next) == Some(&b'}') {
                    return false;
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn toml_values_supported(table: &toml::Table) -> bool {
    table.values().all(toml_value_supported)
}

fn toml_value_supported(value: &toml::Value) -> bool {
    match value {
        toml::Value::Datetime(datetime) => datetime.date.is_none_or(|date| date.year != 0),
        toml::Value::Array(items) => items.iter().all(toml_value_supported),
        toml::Value::Table(table) => table.values().all(toml_value_supported),
        _ => true,
    }
}

fn parse_record(text: &str, raw: &[u8]) -> (Option<Record>, Vec<Violation>) {
    if !toml_dialect_supported(text) {
        return (
            None,
            vec![violation(
                AUTHORIZATION_RECORD_INVALID,
                "authorization_record.[REDACTED_ID]",
            )],
        );
    }
    let root: toml::Table = match toml::from_str(text) {
        Ok(root) if toml_values_supported(&root) => root,
        _ => {
            return (
                None,
                vec![violation(
                    AUTHORIZATION_RECORD_INVALID,
                    "authorization_record.[REDACTED_ID]",
                )],
            );
        }
    };
    let id_hint = root
        .get("id")
        .and_then(toml::Value::as_str)
        .filter(|value| id_value_ok(value))
        .map(str::to_owned);
    let base = record_base(id_hint.as_deref());
    let mut valid = true;
    for key in root.keys() {
        if !RECORD_KEYS.contains(&key.as_str()) {
            valid = false;
        }
    }
    let schema_ok =
        root.get("schema").and_then(toml::Value::as_str) == Some("agyflow.profile-authorization");
    let version_ok = root.get("version").and_then(toml::Value::as_integer) == Some(1);
    let id = root
        .get("id")
        .and_then(toml::Value::as_str)
        .filter(|value| id_value_ok(value))
        .map(str::to_owned);
    let issuer_ok = root
        .get("issuer")
        .and_then(toml::Value::as_str)
        .is_some_and(issuer_ok);
    let review_ref_ok = root
        .get("review_ref")
        .and_then(toml::Value::as_str)
        .is_some_and(review_ref_ok);
    let issued_at = root
        .get("issued_at")
        .and_then(toml::Value::as_str)
        .and_then(parse_timestamp);
    let not_before = root
        .get("not_before")
        .and_then(toml::Value::as_str)
        .and_then(parse_timestamp);
    let expires_at = root
        .get("expires_at")
        .and_then(toml::Value::as_str)
        .and_then(parse_timestamp);
    let times_ok = match (issued_at, not_before, expires_at) {
        (Some(issued), Some(not_before), Some(expires)) => {
            issued <= not_before
                && expires > not_before
                && expires <= not_before.saturating_add(90 * 86_400)
        }
        _ => false,
    };
    let expires_at_text = root
        .get("expires_at")
        .and_then(toml::Value::as_str)
        .filter(|_| times_ok)
        .map(str::to_owned);
    let project_id_ok = root
        .get("project_id")
        .and_then(toml::Value::as_str)
        .is_some_and(hex64);
    let worktree_id = match root.get("worktree_id") {
        None => Some(None),
        Some(value) => value.as_str().filter(|text| hex64(text)).map(Some),
    };
    let profile_fingerprint_ok = root
        .get("profile_fingerprint")
        .and_then(toml::Value::as_str)
        .is_some_and(hex64);
    let policy_fingerprint_ok = root
        .get("policy_fingerprint")
        .and_then(toml::Value::as_str)
        .is_some_and(hex64);
    let constraints_fingerprint_ok = root
        .get("constraints_fingerprint")
        .and_then(toml::Value::as_str)
        .is_some_and(hex64);
    let reason_ok = root
        .get("reason")
        .and_then(toml::Value::as_str)
        .is_some_and(reason_ok);

    let mut roles = Vec::new();
    let mut companions: Vec<Violation> = Vec::new();
    let roles_ok = match root.get("roles") {
        Some(toml::Value::Array(items)) if !items.is_empty() => {
            let mut seen = BTreeSet::new();
            let mut ok = true;
            for item in items {
                let Some(slot) = item.as_str() else {
                    ok = false;
                    continue;
                };
                if AUTHORIZED_SLOTS.contains(&slot) {
                    if seen.insert(slot.to_owned()) {
                        roles.push(slot.to_owned());
                    } else {
                        ok = false;
                    }
                } else if KNOWN_SLOTS.contains(&slot) {
                    ok = false;
                    push_unique(
                        &mut companions,
                        "ROLE_NOT_AUTHORIZED",
                        format!("{base}.roles.{slot}"),
                    );
                } else {
                    ok = false;
                    push_unique(
                        &mut companions,
                        "ROLE_UNKNOWN",
                        format!("{base}.roles.[REDACTED_ROLE]"),
                    );
                }
            }
            ok
        }
        _ => false,
    };

    if !(schema_ok
        && version_ok
        && id.is_some()
        && issuer_ok
        && review_ref_ok
        && times_ok
        && project_id_ok
        && worktree_id.is_some()
        && profile_fingerprint_ok
        && policy_fingerprint_ok
        && constraints_fingerprint_ok
        && roles_ok
        && reason_ok)
    {
        valid = false;
    }
    if !valid {
        let mut violations = vec![violation(AUTHORIZATION_RECORD_INVALID, base)];
        for item in companions {
            push_unique(&mut violations, item.code, item.path);
        }
        return (None, violations);
    }
    let (Some(id), Some(not_before), Some(expires_at), Some(expires_at_text), Some(worktree_id)) =
        (id, not_before, expires_at, expires_at_text, worktree_id)
    else {
        return (None, vec![violation(AUTHORIZATION_RECORD_INVALID, base)]);
    };
    let Some(project_id) = root.get("project_id").and_then(toml::Value::as_str) else {
        return (None, vec![violation(AUTHORIZATION_RECORD_INVALID, base)]);
    };
    let (Some(profile_fingerprint), Some(policy_fingerprint), Some(constraints_fingerprint)) = (
        root.get("profile_fingerprint")
            .and_then(toml::Value::as_str),
        root.get("policy_fingerprint").and_then(toml::Value::as_str),
        root.get("constraints_fingerprint")
            .and_then(toml::Value::as_str),
    ) else {
        return (None, vec![violation(AUTHORIZATION_RECORD_INVALID, base)]);
    };
    let worktree_id = worktree_id.map(str::to_owned);
    let record = Record {
        id,
        not_before,
        expires_at,
        expires_at_text,
        project_id: project_id.to_owned(),
        worktree_id,
        profile_fingerprint: profile_fingerprint.to_owned(),
        policy_fingerprint: policy_fingerprint.to_owned(),
        constraints_fingerprint: constraints_fingerprint.to_owned(),
        roles,
        sha256: hex(&Sha256::digest(raw)),
    };
    (Some(record), Vec::new())
}

fn parse_revocations(text: &str) -> Result<BTreeSet<String>, Vec<Violation>> {
    let path = "authorization_record.revoked";
    if !toml_dialect_supported(text) {
        return Err(vec![violation(AUTHORIZATION_RECORD_INVALID, path)]);
    }
    let root: toml::Table = match toml::from_str(text) {
        Ok(root) if toml_values_supported(&root) => root,
        _ => return Err(vec![violation(AUTHORIZATION_RECORD_INVALID, path)]),
    };
    let mut ok = true;
    for key in root.keys() {
        if !matches!(key.as_str(), "schema" | "version" | "revoked") {
            ok = false;
        }
    }
    if root.get("schema").and_then(toml::Value::as_str) != Some("agyflow.authorization-revocations")
    {
        ok = false;
    }
    if root.get("version").and_then(toml::Value::as_integer) != Some(1) {
        ok = false;
    }
    let mut ids = BTreeSet::new();
    match root.get("revoked") {
        None => {}
        Some(toml::Value::Array(entries)) => {
            for entry in entries {
                let Some(table) = entry.as_table() else {
                    ok = false;
                    continue;
                };
                if table.len() != 3
                    || table
                        .keys()
                        .any(|key| !matches!(key.as_str(), "id" | "revoked_at" | "reason"))
                {
                    ok = false;
                }
                let Some(id) = table
                    .get("id")
                    .and_then(toml::Value::as_str)
                    .filter(|value| id_value_ok(value))
                    .map(str::to_owned)
                else {
                    ok = false;
                    continue;
                };
                if table
                    .get("revoked_at")
                    .and_then(toml::Value::as_str)
                    .and_then(parse_timestamp)
                    .is_none()
                {
                    ok = false;
                }
                if !table
                    .get("reason")
                    .and_then(toml::Value::as_str)
                    .is_some_and(reason_ok)
                {
                    ok = false;
                }
                if !ids.insert(id) {
                    ok = false;
                }
            }
        }
        Some(_) => ok = false,
    }
    if ok {
        Ok(ids)
    } else {
        Err(vec![violation(AUTHORIZATION_RECORD_INVALID, path)])
    }
}

fn id_pattern_ok(value: &str) -> bool {
    let bytes = value.as_bytes();
    if !(8..=64).contains(&bytes.len()) {
        return false;
    }
    (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes[1..]
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn issuer_ok(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value.bytes().all(|byte| {
            matches!(
                byte,
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b':' | b'@' | b'-'
            )
        })
}

fn review_ref_ok(value: &str) -> bool {
    (7..=64).contains(&value.len())
        && value.bytes().all(|byte| {
            matches!(
                byte,
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'/' | b'-'
            )
        })
}

fn hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn reason_ok(value: &str) -> bool {
    let length = value.chars().count();
    if !(1..=500).contains(&length)
        || value
            .chars()
            .any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}'))
    {
        return false;
    }
    if value.contains("-----BEGIN") {
        return false;
    }
    if value.contains("://") {
        for segment in value.split("://").skip(1) {
            let authority = segment.split(char::is_whitespace).next().unwrap_or("");
            let cut = authority.find(['/', '?', '#']).unwrap_or(authority.len());
            let before_path = &authority[..cut];
            if let Some((userinfo, _host)) = before_path.rsplit_once('@')
                && userinfo.contains(':')
            {
                return false;
            }
        }
    }
    let compact = value
        .chars()
        .filter(|character| !character.is_whitespace() && !matches!(character, '"' | '\''))
        .collect::<String>()
        .to_ascii_lowercase();
    for assignment in [
        "password=",
        "passwd=",
        "pwd=",
        "token=",
        "secret=",
        "api_key=",
        "apikey=",
        "api-key=",
        "access_key=",
        "accesskey=",
        "private_key=",
        "privatekey=",
        "credential=",
        "credentials=",
        "password:",
        "passwd:",
        "pwd:",
        "token:",
        "secret:",
        "api_key:",
        "apikey:",
        "api-key:",
        "access_key:",
        "accesskey:",
        "private_key:",
        "privatekey:",
        "credential:",
        "credentials:",
        "authorization:",
        "authorization=",
        "cookie=",
        "cookie:",
        "set-cookie=",
        "set-cookie:",
        "session=",
        "sessionid=",
        "sessionid:",
        "session_id=",
        "session_id:",
        "session_cookie=",
        "session_cookie:",
    ] {
        if compact.contains(assignment) {
            return false;
        }
    }
    if contains_basic_credential(value) {
        return false;
    }
    for token in value.split(|character: char| {
        !(character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
    }) {
        if credential_token_like(token) {
            return false;
        }
    }
    true
}

const CREDENTIAL_PREFIXES: [&str; 16] = [
    "sk-",
    "sk_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "aiza",
    "ya29.",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "xoxr-",
    "akia",
    "bearer",
];

fn credential_token_like(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    CREDENTIAL_PREFIXES.iter().any(|prefix| {
        lower.match_indices(prefix).any(|(index, _)| {
            index == 0
                || lower
                    .get(..index)
                    .and_then(|head| head.chars().next_back())
                    .is_none_or(|character| !character.is_ascii_alphanumeric())
        })
    }) || contains_jwt_like(token)
}

fn is_base64url(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}

fn contains_jwt_like(token: &str) -> bool {
    let bytes = token.as_bytes();
    for start in 0..bytes.len() {
        if bytes[start..].starts_with(b"eyJ") && (start == 0 || !is_base64url(bytes[start - 1])) {
            let mut index = start;
            while index < bytes.len() && is_base64url(bytes[index]) {
                index += 1;
            }
            if index == start || bytes.get(index) != Some(&b'.') {
                continue;
            }
            index += 1;
            let payload_start = index;
            while index < bytes.len() && is_base64url(bytes[index]) {
                index += 1;
            }
            if index == payload_start || bytes.get(index) != Some(&b'.') {
                continue;
            }
            index += 1;
            let signature_start = index;
            while index < bytes.len() && is_base64url(bytes[index]) {
                index += 1;
            }
            if index > signature_start {
                return true;
            }
        }
    }
    false
}

fn contains_basic_credential(value: &str) -> bool {
    let bytes = value.as_bytes();
    let lower = value.to_ascii_lowercase();
    let lower_bytes = lower.as_bytes();
    let mut search = 0;
    while let Some(offset) = lower[search..].find("basic") {
        let start = search + offset;
        let boundary_before = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let after_scheme = start + 5;
        let boundary_after =
            after_scheme == bytes.len() || !bytes[after_scheme].is_ascii_alphanumeric();
        if boundary_before && boundary_after && lower_bytes.get(start..start + 5) == Some(b"basic")
        {
            let mut index = after_scheme;
            while index < bytes.len() && matches!(bytes[index], b' ' | b'\t') {
                index += 1;
            }
            if index > after_scheme {
                let token_start = index;
                while index < bytes.len()
                    && (bytes[index].is_ascii_alphanumeric()
                        || matches!(bytes[index], b'+' | b'/' | b'=' | b'-' | b'_'))
                {
                    index += 1;
                }
                let token = &value[token_start..index];
                let looks_like_blob = token.len() >= 8
                    && (token
                        .bytes()
                        .any(|byte| matches!(byte, b'=' | b'+' | b'/') || byte.is_ascii_digit())
                        || (token.bytes().any(|byte| byte.is_ascii_uppercase())
                            && token.bytes().any(|byte| byte.is_ascii_lowercase())));
                if looks_like_blob {
                    return true;
                }
            }
        }
        search = start + 5;
    }
    false
}

fn id_value_ok(value: &str) -> bool {
    id_pattern_ok(value) && !credential_token_like(value)
}

/// Strict RFC3339 UTC second precision `YYYY-MM-DDTHH:MM:SSZ` to Unix seconds.
pub(crate) fn parse_timestamp(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    if bytes.len() != 20 {
        return None;
    }
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[19] != b'Z'
    {
        return None;
    }
    let field = |start: usize, end: usize| -> Option<i64> {
        let mut result = 0i64;
        for byte in bytes.get(start..end)? {
            if !byte.is_ascii_digit() {
                return None;
            }
            result = result * 10 + i64::from(*byte - b'0');
        }
        Some(result)
    };
    let year = field(0, 4)?;
    if year == 0 {
        return None;
    }
    let month = field(5, 7)?;
    let day = field(8, 10)?;
    let hour = field(11, 13)?;
    let minute = field(14, 16)?;
    let second = field(17, 19)?;
    if !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=59).contains(&second)
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    days.checked_mul(86_400)?
        .checked_add(hour * 3_600 + minute * 60 + second)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant).
fn days_from_civil(mut year: i64, month: i64, day: i64) -> i64 {
    if month <= 2 {
        year -= 1;
    }
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use tempfile::TempDir;

    use super::*;

    const PROJECT_ID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OTHER_PROJECT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const PROFILE_FP: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const POLICY_FP: &str = "2222222222222222222222222222222222222222222222222222222222222222";
    const CONSTRAINTS_FP: &str = "3333333333333333333333333333333333333333333333333333333333333333";
    const NOT_BEFORE: &str = "2026-12-01T00:00:00Z";
    const EXPIRES: &str = "2027-02-01T00:00:00Z";
    const NOW: &str = "2026-12-15T12:00:00Z";

    fn fixture() -> (TempDir, PathBuf, PathBuf, Project) {
        let temp = tempfile::tempdir().expect("tempdir");
        let project_root = temp.path().join("project");
        let records = temp.path().join("records");
        fs::create_dir_all(&project_root).expect("project");
        fs::create_dir_all(&records).expect("records");
        let project_root = fs::canonicalize(&project_root).expect("canonical project");
        let project = Project {
            id: PROJECT_ID.to_owned(),
            worktree_id: Project::derive_worktree_id(&project_root),
            root: project_root,
            git_common_dir: None,
            revision: None,
        };
        let unused = temp.path().join("unused");
        (temp, records, unused, project)
    }

    fn now() -> i64 {
        parse_timestamp(NOW).expect("fixed now")
    }

    fn record_text(
        id: &str,
        project_id: &str,
        worktree_id: Option<&str>,
        roles: &[&str],
        not_before: &str,
        expires_at: &str,
        extra: &str,
    ) -> String {
        let worktree = worktree_id
            .map(|value| format!("worktree_id = \"{value}\"\n"))
            .unwrap_or_default();
        let roles = roles
            .iter()
            .map(|role| format!("\"{role}\""))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "schema = \"agyflow.profile-authorization\"\nversion = 1\nid = \"{id}\"\nissuer = \"maintainer:test\"\nreview_ref = \"review-123\"\nissued_at = \"2026-11-01T00:00:00Z\"\nnot_before = \"{not_before}\"\nexpires_at = \"{expires_at}\"\nproject_id = \"{project_id}\"\n{worktree}profile_fingerprint = \"{PROFILE_FP}\"\npolicy_fingerprint = \"{POLICY_FP}\"\nconstraints_fingerprint = \"{CONSTRAINTS_FP}\"\nroles = [{roles}]\nreason = \"golden fixture reason\"\n{extra}"
        )
    }

    fn write(dir: &Path, name: &str, text: &str) {
        fs::write(dir.join(name), text).expect("write record fixture");
    }

    fn load(dir: &Path, project: &Project) -> RecordSnapshot {
        RecordSnapshot::load(
            &AuthorizationSettings {
                dir: dir.to_path_buf(),
                xdg: None,
                xdg_missing: false,
            },
            project,
        )
    }

    fn evaluate(
        snapshot: &RecordSnapshot,
        project: &Project,
        deviating: &[&str],
    ) -> RecordEvaluation {
        let slots = deviating
            .iter()
            .map(|slot| (*slot).to_owned())
            .collect::<BTreeSet<_>>();
        snapshot.evaluate(
            PROFILE_FP,
            POLICY_FP,
            CONSTRAINTS_FP,
            &project.id,
            &project.worktree_id,
            now(),
            &slots,
        )
    }

    fn codes(evaluation: &RecordEvaluation) -> Vec<&'static str> {
        evaluation.violations.iter().map(|item| item.code).collect()
    }

    #[test]
    fn credential_shaped_ids_are_rejected_and_redacted() {
        let base = record_text(
            "auth-valid-record",
            PROJECT_ID,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            NOT_BEFORE,
            EXPIRES,
            "",
        );
        let text = base.replace("id = \"auth-valid-record\"", "id = \"sk-live-record-id\"");
        assert_ne!(text, base);
        let (record, violations) = parse_record(&text, text.as_bytes());
        assert!(record.is_none());
        assert_eq!(violations[0].code, AUTHORIZATION_RECORD_INVALID);
        assert!(
            violations
                .iter()
                .all(|item| !item.path.contains("sk-live-record-id")),
            "{violations:?}"
        );
        assert_eq!(violations[0].path, "authorization_record.[REDACTED_ID]");

        // An ordinary ID containing "basic" is not a credential.
        let ordinary = base.replace("id = \"auth-valid-record\"", "id = \"auth-basic-routing\"");
        let (record, violations) = parse_record(&ordinary, ordinary.as_bytes());
        assert!(violations.is_empty(), "{violations:?}");
        assert!(record.is_some());
    }

    #[test]
    fn unicode_punctuation_does_not_hide_credential_tokens() {
        for value in [
            "see \u{ff08}sk-live-secret\u{ff09}",
            "see \u{3010}github_pat_11ABCDEF0123456789\u{3011}",
            "see \u{00ab}Bearer token\u{00bb}",
            "see ...github_pat_SYNTHETICMARKER",
            "see ...sk-live-secret",
            "Basic Zm9vOmJhcg==",
            "Cookie: session=fixture-cookie",
            "Set-Cookie: sessionid=fixture-cookie",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
        ] {
            assert!(!reason_ok(value), "{value}");
        }
    }

    #[test]
    fn dialect_rejects_multiline_and_trailing_comma_inline_tables() {
        for name in [
            "dialect_multiline_inline_revoked.toml",
            "dialect_trailing_comma_revoked.toml",
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/authorization_golden")
                .join(name);
            let text = fs::read_to_string(path).expect("dialect revoked fixture");
            let result = parse_revocations(&text);
            assert!(result.is_err(), "{name}");
            let valid = "schema = \"agyflow.authorization-revocations\"\nversion = 1\n\n[[revoked]]\nid = \"auth-golden-gv1\"\nrevoked_at = \"2026-12-10T00:00:00Z\"\nreason = \"golden fixture\"\n";
            assert!(parse_revocations(valid).is_ok(), "{name}");
        }
    }

    #[test]
    fn revocation_reasons_reject_session_cookies_and_jwts() {
        let base = "schema = \"agyflow.authorization-revocations\"\nversion = 1\n\n[[revoked]]\nid = \"auth-golden-gv1\"\nrevoked_at = \"2026-12-10T00:00:00Z\"\n";
        for reason in [
            "Cookie: session=fixture-cookie",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
        ] {
            let text = format!("{base}reason = \"{reason}\"\n");
            assert!(parse_revocations(&text).is_err(), "{reason}");
        }
        let valid = format!("{base}reason = \"Basic smoke test completed\"\n");
        assert!(parse_revocations(&valid).is_ok());
    }

    #[test]
    fn dialect_rejects_seconds_free_time_before_field_diagnostics() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/authorization_golden/dialect_seconds_free_time.toml");
        let text = fs::read_to_string(path).expect("seconds-free time fixture");
        let (record, violations) = parse_record(&text, text.as_bytes());
        assert!(record.is_none());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert_eq!(violations[0].code, AUTHORIZATION_RECORD_INVALID);
    }

    #[test]
    fn dialect_rejects_seconds_sixty_time_before_field_diagnostics() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/authorization_golden/dialect_seconds_60_time.toml");
        let text = fs::read_to_string(path).expect("seconds-60 time fixture");
        let (record, violations) = parse_record(&text, text.as_bytes());
        assert!(record.is_none());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert_eq!(violations[0].code, AUTHORIZATION_RECORD_INVALID);
    }

    #[test]
    fn dialect_rejects_out_of_range_toml_values_before_field_diagnostics() {
        for name in ["dialect_year_zero_date.toml", "dialect_big_integer.toml"] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/authorization_golden")
                .join(name);
            let text = fs::read_to_string(path).expect("value-range fixture");
            let (record, violations) = parse_record(&text, text.as_bytes());
            assert!(record.is_none(), "{name}");
            assert_eq!(violations.len(), 1, "{name}: {violations:?}");
            assert_eq!(violations[0].code, AUTHORIZATION_RECORD_INVALID, "{name}");
        }
    }

    #[test]
    fn dialect_allows_multiline_array_inside_inline_table() {
        assert!(toml_dialect_supported("x = { a = [\n  1,\n  2,\n] }\n"));
        assert!(!toml_dialect_supported("x = { a = 1\n}\n"));
    }

    #[test]
    fn multiple_unknown_roles_emit_one_companion() {
        let base = record_text(
            "auth-valid-record",
            PROJECT_ID,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            NOT_BEFORE,
            EXPIRES,
            "",
        );
        let text = base.replace(
            "roles = [\"R3_PRIMARY_DEVELOPER\"]",
            "roles = [\"R3_PRIMARY_DEVELOPER\", \"unknown-one\", \"unknown-two\"]",
        );
        assert_ne!(text, base);
        let (record, violations) = parse_record(&text, text.as_bytes());
        assert!(record.is_none());
        let unknown: Vec<_> = violations
            .iter()
            .filter(|item| item.code == "ROLE_UNKNOWN")
            .collect();
        assert_eq!(unknown.len(), 1, "{violations:?}");
    }

    #[test]
    fn credential_free_audit_url_userinfo_is_accepted() {
        assert!(reason_ok("Basic smoke test completed"));
        assert!(reason_ok(
            "audit https://example.com:443?email=user@example.com"
        ));
        assert!(reason_ok(
            "audit https://example.com:443#user:pass@example.com"
        ));
    }

    #[test]
    fn timestamp_year_zero_is_rejected() {
        assert!(parse_timestamp("0000-01-01T00:00:00Z").is_none());
        assert!(parse_timestamp("0001-01-01T00:00:00Z").is_some());
    }

    #[test]
    fn shared_toml_dialect_rejects_short_hex_escapes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/authorization_golden/dialect_short_hex_escape.toml");
        let text = fs::read_to_string(path).expect("dialect fixture");
        let (record, violations) = parse_record(&text, text.as_bytes());
        assert!(record.is_none());
        assert_eq!(violations[0].code, AUTHORIZATION_RECORD_INVALID);
    }

    #[test]
    fn record_fields_are_strict_and_self_reference_is_rejected() {
        let (_temp, records, _unused, project) = fixture();
        write(
            &records,
            "valid.toml",
            &record_text(
                "auth-valid-record",
                PROJECT_ID,
                None,
                &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
                NOT_BEFORE,
                EXPIRES,
                "",
            ),
        );
        let snapshot = load(&records, &project);
        assert!(snapshot.set_ok);
        let evaluation = evaluate(
            &snapshot,
            &project,
            &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
        );
        assert!(evaluation.record_gate_ok);
        assert!(evaluation.violations.is_empty());
        let contributor = evaluation.contributor.expect("unique contributor");
        assert_eq!(contributor.id, "auth-valid-record");
        assert_eq!(contributor.expires_at, EXPIRES);
        assert_eq!(
            contributor.roles,
            ["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"]
        );

        let base = record_text(
            "auth-base-record",
            PROJECT_ID,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            NOT_BEFORE,
            EXPIRES,
            "",
        );
        for (label, bad) in [
            (
                "schema",
                base.replace("agyflow.profile-authorization", "other"),
            ),
            ("version", base.replace("version = 1", "version = 2")),
            ("id", base.replace("auth-base-record", "UPPER")),
            ("issuer", base.replace("maintainer:test", "bad issuer")),
            ("review_ref", base.replace("review-123", "short")),
            (
                "issued",
                base.replace(
                    "issued_at = \"2026-11-01T00:00:00Z\"",
                    "issued_at = \"2026-12-02T00:00:00Z\"",
                ),
            ),
            (
                "expiry_order",
                base.replace(
                    "expires_at = \"2027-02-01T00:00:00Z\"",
                    "expires_at = \"2026-12-01T00:00:00Z\"",
                ),
            ),
            (
                "expiry_limit",
                base.replace(
                    "expires_at = \"2027-02-01T00:00:00Z\"",
                    "expires_at = \"2027-03-02T00:00:00Z\"",
                ),
            ),
            ("project", base.replace(PROJECT_ID, &"*".repeat(64))),
            (
                "worktree",
                format!("{}\n", base).replace(
                    "reason = \"golden fixture reason\"",
                    "worktree_id = \"not-hex\"\nreason = \"golden fixture reason\"",
                ),
            ),
            (
                "reason_control",
                base.replace("golden fixture reason", "line\\nbreak"),
            ),
            (
                "reason_credential",
                base.replace("golden fixture reason", "sk-live-secret"),
            ),
            (
                "reason_credential_github_fine_grained",
                base.replace("golden fixture reason", "github_pat_11ABCDEF0123456789"),
            ),
            (
                "reason_credential_fullwidth_parens",
                base.replace(
                    "golden fixture reason",
                    "see \u{ff08}sk-live-secret\u{ff09}",
                ),
            ),
            (
                "reason_credential_leading_periods",
                base.replace("golden fixture reason", "see ...github_pat_SYNTHETICMARKER"),
            ),
            (
                "reason_credential_basic_auth_assignment",
                base.replace(
                    "golden fixture reason",
                    "Authorization = Basic Zm9vOmJhcg==",
                ),
            ),
            (
                "reason_credential_basic_scheme",
                base.replace("golden fixture reason", "Basic Zm9vOmJhcg=="),
            ),
            (
                "reason_credential_session_cookie",
                base.replace(
                    "golden fixture reason",
                    "Cookie: session=fixture-cookie",
                ),
            ),
            (
                "reason_credential_jwt",
                base.replace(
                    "golden fixture reason",
                    "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
                ),
            ),
            (
                "reason_credential_assignment",
                base.replace("golden fixture reason", "password = secret"),
            ),
            (
                "reason_credential_assignment_tight",
                base.replace("golden fixture reason", "api_key=abc123"),
            ),
            (
                "reason_credential_colon",
                base.replace("golden fixture reason", "password: fixture-value"),
            ),
            (
                "reason_credential_quoted",
                base.replace(
                    "golden fixture reason",
                    r#"{\"password\":\"fixture-value\"}"#,
                ),
            ),
            (
                "reason_credential_url",
                base.replace(
                    "golden fixture reason",
                    "see https://user:fixture-value@example.com/path",
                ),
            ),
            (
                "reason_credential_url_comma",
                base.replace(
                    "golden fixture reason",
                    "see https://user:fixture,value@example.com/path",
                ),
            ),
            (
                "reason_credential_url_parens",
                base.replace(
                    "golden fixture reason",
                    "see https://user:fixture(value)@example.com/path",
                ),
            ),
            (
                "reason_credential_url_apostrophe",
                base.replace(
                    "golden fixture reason",
                    "see https://user:fixture'value@example.com/path",
                ),
            ),
            (
                "reason_unicode_line_separator",
                base.replace("golden fixture reason", "line\u{2028}break"),
            ),
            (
                "reason_paragraph_separator",
                base.replace("golden fixture reason", "line\u{2029}break"),
            ),
            (
                "unknown_key",
                base.replace(
                    "reason = \"golden fixture reason\"",
                    "secret_unknown_key = \"x\"\nreason = \"golden fixture reason\"",
                ),
            ),
            ("table", format!("{base}\n[roles]\n")),
            (
                "self_digest",
                base.replace(
                    "reason = \"golden fixture reason\"",
                    "digest = \"abc\"\nreason = \"golden fixture reason\"",
                ),
            ),
            (
                "self_signature",
                base.replace(
                    "reason = \"golden fixture reason\"",
                    "signature = \"abc\"\nreason = \"golden fixture reason\"",
                ),
            ),
            (
                "self_sha256",
                base.replace(
                    "reason = \"golden fixture reason\"",
                    "sha256 = \"abc\"\nreason = \"golden fixture reason\"",
                ),
            ),
        ] {
            let dir = tempfile::tempdir().expect("tempdir");
            write(dir.path(), "bad.toml", &bad);
            let snapshot = load(dir.path(), &project);
            assert!(!snapshot.set_ok, "{label}");
            assert!(
                snapshot
                    .structural_violations
                    .iter()
                    .any(|item| item.code == AUTHORIZATION_RECORD_INVALID),
                "{label}"
            );
            assert!(
                snapshot
                    .structural_violations
                    .iter()
                    .all(|item| !item.path.contains("secret_unknown_key")),
                "{label} must not echo raw keys"
            );
        }
    }

    #[test]
    fn roles_are_closed_unique_and_companion_coded() {
        let (_temp, records, _unused, project) = fixture();

        write(
            &records,
            "r9.toml",
            &record_text(
                "auth-role-r9",
                PROJECT_ID,
                None,
                &["R9_FINAL_AUDITOR"],
                NOT_BEFORE,
                EXPIRES,
                "",
            ),
        );
        let snapshot = load(&records, &project);
        let codes = snapshot
            .structural_violations
            .iter()
            .map(|item| item.code)
            .collect::<Vec<_>>();
        assert!(codes.contains(&AUTHORIZATION_RECORD_INVALID));
        assert!(codes.contains(&"ROLE_NOT_AUTHORIZED"));
        assert!(!snapshot.set_ok);

        fs::remove_file(records.join("r9.toml")).expect("remove");
        write(
            &records,
            "unknown.toml",
            &record_text(
                "auth-role-unknown",
                PROJECT_ID,
                None,
                &["secret_role_name"],
                NOT_BEFORE,
                EXPIRES,
                "",
            ),
        );
        let snapshot = load(&records, &project);
        let codes = snapshot
            .structural_violations
            .iter()
            .map(|item| item.code)
            .collect::<Vec<_>>();
        assert!(codes.contains(&AUTHORIZATION_RECORD_INVALID));
        assert!(codes.contains(&"ROLE_UNKNOWN"));
        assert!(
            snapshot
                .structural_violations
                .iter()
                .all(|item| !item.path.contains("secret_role_name"))
        );

        fs::remove_file(records.join("unknown.toml")).expect("remove");
        for (name, roles) in [
            (
                "duplicate.toml",
                vec!["R3_PRIMARY_DEVELOPER", "R3_PRIMARY_DEVELOPER"],
            ),
            ("empty.toml", Vec::new()),
        ] {
            write(
                &records,
                name,
                &record_text(
                    "auth-role-shape",
                    PROJECT_ID,
                    None,
                    &roles,
                    NOT_BEFORE,
                    EXPIRES,
                    "",
                ),
            );
            let snapshot = load(&records, &project);
            assert!(!snapshot.set_ok, "{name}");
            assert_eq!(
                snapshot.structural_violations[0].code,
                AUTHORIZATION_RECORD_INVALID
            );
            fs::remove_file(records.join(name)).expect("remove");
        }
    }

    #[test]
    fn project_worktree_and_fingerprint_binding() {
        let (_temp, records, _unused, project) = fixture();
        let worktree = project.worktree_id.clone();
        let other_worktree = "f".repeat(64);

        // Cross-project records are structurally validated, then ignored.
        write(
            &records,
            "other.toml",
            &record_text(
                "auth-other-project",
                OTHER_PROJECT,
                None,
                &["R3_PRIMARY_DEVELOPER"],
                NOT_BEFORE,
                EXPIRES,
                "",
            ),
        );
        let snapshot = load(&records, &project);
        assert!(snapshot.set_ok);
        let evaluation = evaluate(&snapshot, &project, &["R3_PRIMARY_DEVELOPER"]);
        assert!(evaluation.violations.is_empty());
        assert!(evaluation.contributor.is_none());
        assert!(evaluation.active.is_empty());

        fs::remove_file(records.join("other.toml")).expect("remove");
        write(
            &records,
            "mismatch.toml",
            &record_text(
                "auth-worktree-mismatch",
                PROJECT_ID,
                Some(&other_worktree),
                &["R3_PRIMARY_DEVELOPER"],
                NOT_BEFORE,
                EXPIRES,
                "",
            ),
        );
        let snapshot = load(&records, &project);
        let evaluation = evaluate(&snapshot, &project, &["R3_PRIMARY_DEVELOPER"]);
        assert_eq!(codes(&evaluation), vec![AUTHORIZATION_RECORD_MISMATCH]);
        assert!(evaluation.record_gate_ok);
        assert!(evaluation.active.is_empty());
        assert!(evaluation.contributor.is_none());

        for (label, replace_from, replace_to) in [
            (
                "profile",
                PROFILE_FP,
                "4444444444444444444444444444444444444444444444444444444444444444",
            ),
            (
                "policy",
                POLICY_FP,
                "5555555555555555555555555555555555555555555555555555555555555555",
            ),
            (
                "constraints",
                CONSTRAINTS_FP,
                "6666666666666666666666666666666666666666666666666666666666666666",
            ),
        ] {
            fs::remove_file(records.join("mismatch.toml")).expect("remove");
            let text = record_text(
                "auth-fingerprint-mismatch",
                PROJECT_ID,
                None,
                &["R3_PRIMARY_DEVELOPER"],
                NOT_BEFORE,
                EXPIRES,
                "",
            )
            .replace(replace_from, replace_to);
            write(&records, "mismatch.toml", &text);
            let snapshot = load(&records, &project);
            let evaluation = evaluate(&snapshot, &project, &["R3_PRIMARY_DEVELOPER"]);
            assert_eq!(
                codes(&evaluation),
                vec![AUTHORIZATION_RECORD_MISMATCH],
                "{label}"
            );
            assert!(evaluation.contributor.is_none(), "{label}");
        }

        fs::remove_file(records.join("mismatch.toml")).expect("remove");
        write(
            &records,
            "match.toml",
            &record_text(
                "auth-worktree-match",
                PROJECT_ID,
                Some(&worktree),
                &["R3_PRIMARY_DEVELOPER"],
                NOT_BEFORE,
                EXPIRES,
                "",
            ),
        );
        let snapshot = load(&records, &project);
        let evaluation = evaluate(&snapshot, &project, &["R3_PRIMARY_DEVELOPER"]);
        assert!(evaluation.violations.is_empty());
        assert!(evaluation.contributor.is_some());

        // Shared §4.2 derivation: `/` is preserved and path bytes are raw.
        let root = "/".to_owned();
        let mut digest = Sha256::new();
        digest.update(b"agy-collab/worktree/v1\0");
        digest.update(root.as_bytes());
        assert_eq!(
            Project::derive_worktree_id(Path::new("/")),
            hex(&digest.finalize())
        );
        assert_ne!(
            Project::derive_worktree_id(Path::new("/a/worktree")),
            Project::derive_worktree_id(Path::new("/b/worktree"))
        );
    }

    #[test]
    fn lifecycle_windows_revocation_and_removal() {
        let (_temp, records, _unused, project) = fixture();
        let base = record_text(
            "auth-lifecycle-record",
            PROJECT_ID,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            NOT_BEFORE,
            EXPIRES,
            "",
        );
        write(&records, "lifecycle.toml", &base);

        let snapshot = load(&records, &project);
        let not_before = parse_timestamp(NOT_BEFORE).expect("not_before");
        let expires = parse_timestamp(EXPIRES).expect("expires");
        let evaluate_at = |time: i64| {
            snapshot.evaluate(
                PROFILE_FP,
                POLICY_FP,
                CONSTRAINTS_FP,
                &project.id,
                &project.worktree_id,
                time,
                &BTreeSet::from(["R3_PRIMARY_DEVELOPER".to_owned()]),
            )
        };
        assert!(evaluate_at(not_before - 60).violations.is_empty());
        assert_eq!(
            codes(&evaluate_at(not_before - 61)),
            vec![AUTHORIZATION_RECORD_NOT_YET_VALID]
        );
        assert!(evaluate_at(expires + 59).violations.is_empty());
        assert_eq!(
            codes(&evaluate_at(expires + 60)),
            vec![AUTHORIZATION_RECORD_EXPIRED]
        );
        // Revocation outranks expiry and mismatch.
        write(
            &records,
            "revoked.toml",
            "schema = \"agyflow.authorization-revocations\"\nversion = 1\n[[revoked]]\nid = \"auth-lifecycle-record\"\nrevoked_at = \"2026-12-10T00:00:00Z\"\nreason = \"revoked for test\"\n",
        );
        let snapshot = load(&records, &project);
        let evaluation = snapshot.evaluate(
            "0".repeat(64).as_str(),
            POLICY_FP,
            CONSTRAINTS_FP,
            &project.id,
            &project.worktree_id,
            expires + 60,
            &BTreeSet::from(["R3_PRIMARY_DEVELOPER".to_owned()]),
        );
        assert_eq!(codes(&evaluation), vec![AUTHORIZATION_RECORD_REVOKED]);
        assert!(evaluation.contributor.is_none());

        // Deleting the record leaves no REVOKED diagnostic; the tombstone stays inert.
        fs::remove_file(records.join("lifecycle.toml")).expect("remove record");
        let snapshot = load(&records, &project);
        let evaluation = evaluate(&snapshot, &project, &["R3_PRIMARY_DEVELOPER"]);
        assert!(evaluation.violations.is_empty());
        assert!(evaluation.contributor.is_none());

        // Duplicate revocation ids are a global INVALID.
        write(
            &records,
            "revoked.toml",
            "schema = \"agyflow.authorization-revocations\"\nversion = 1\n[[revoked]]\nid = \"auth-lifecycle-record\"\nrevoked_at = \"2026-12-10T00:00:00Z\"\nreason = \"first\"\n[[revoked]]\nid = \"auth-lifecycle-record\"\nrevoked_at = \"2026-12-11T00:00:00Z\"\nreason = \"second\"\n",
        );
        let snapshot = load(&records, &project);
        assert_eq!(
            snapshot
                .structural_violations
                .iter()
                .map(|item| item.code)
                .collect::<Vec<_>>(),
            vec![AUTHORIZATION_RECORD_INVALID]
        );

        // Malformed revocation document also fails closed.
        write(
            &records,
            "revoked.toml",
            "schema = \"wrong\"\nversion = 1\n",
        );
        let snapshot = load(&records, &project);
        assert!(!snapshot.set_ok);
        assert_eq!(
            snapshot.structural_violations[0].code,
            AUTHORIZATION_RECORD_INVALID
        );
    }

    #[test]
    fn duplicates_and_global_priority_order_are_deterministic() {
        let (_temp, records, _unused, project) = fixture();
        write(
            &records,
            "invalid.toml",
            &record_text(
                "auth-order-invalid",
                PROJECT_ID,
                None,
                &["R9_FINAL_AUDITOR"],
                NOT_BEFORE,
                EXPIRES,
                "",
            ),
        );
        let duplicate = record_text(
            "auth-order-duplicate",
            PROJECT_ID,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            NOT_BEFORE,
            EXPIRES,
            "",
        );
        write(&records, "dup-a.toml", &duplicate);
        write(&records, "dup-b.toml", &duplicate);
        write(
            &records,
            "revoked.toml",
            "schema = \"agyflow.authorization-revocations\"\nversion = 1\n[[revoked]]\nid = \"auth-order-revoked\"\nrevoked_at = \"2026-12-10T00:00:00Z\"\nreason = \"revoked\"\n",
        );
        write(
            &records,
            "revoked-record.toml",
            &record_text(
                "auth-order-revoked",
                PROJECT_ID,
                None,
                &["R3_PRIMARY_DEVELOPER"],
                NOT_BEFORE,
                EXPIRES,
                "",
            ),
        );
        let not_yet = record_text(
            "auth-order-notyet",
            PROJECT_ID,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            "2027-01-01T00:00:00Z",
            "2027-02-01T00:00:00Z",
            "",
        );
        write(&records, "notyet.toml", &not_yet);
        let expired = record_text(
            "auth-order-expired",
            PROJECT_ID,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            NOT_BEFORE,
            "2026-12-05T00:00:00Z",
            "",
        );
        write(&records, "expired.toml", &expired);
        let mismatch = record_text(
            "auth-order-mismatch",
            PROJECT_ID,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            NOT_BEFORE,
            EXPIRES,
            "",
        )
        .replace(PROFILE_FP, &"0".repeat(64));
        write(&records, "mismatch.toml", &mismatch);

        let snapshot = load(&records, &project);
        assert!(!snapshot.set_ok);
        let evaluation = evaluate(&snapshot, &project, &["R3_PRIMARY_DEVELOPER"]);
        let codes = codes(&evaluation);
        assert_eq!(
            codes,
            vec![
                AUTHORIZATION_RECORD_INVALID,
                "ROLE_NOT_AUTHORIZED",
                AUTHORIZATION_RECORD_DUPLICATE,
                AUTHORIZATION_RECORD_REVOKED,
                AUTHORIZATION_RECORD_NOT_YET_VALID,
                AUTHORIZATION_RECORD_EXPIRED,
                AUTHORIZATION_RECORD_MISMATCH,
            ]
        );
        assert!(!evaluation.record_gate_ok);
        assert!(evaluation.contributor.is_none());
    }

    #[test]
    fn directory_and_file_open_rules_fail_closed() {
        let (temp, records, _unused, project) = fixture();
        let valid = record_text(
            "auth-open-valid",
            PROJECT_ID,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            NOT_BEFORE,
            EXPIRES,
            "",
        );

        // Missing directory is an empty record set, not a violation.
        let missing = temp.path().join("absent");
        let snapshot = load(&missing, &project);
        assert!(snapshot.set_ok && snapshot.records.is_empty());

        // Custom relative and dot/.. paths reject before I/O.
        for bad in [
            PathBuf::from("relative/records"),
            PathBuf::from("/tmp/./records"),
            PathBuf::from("/tmp/../records"),
        ] {
            let snapshot = RecordSnapshot::load(
                &AuthorizationSettings {
                    dir: bad,
                    xdg: None,
                    xdg_missing: false,
                },
                &project,
            );
            assert!(!snapshot.set_ok);
            assert_eq!(
                snapshot.structural_violations[0].code,
                AUTHORIZATION_RECORD_INVALID
            );
        }

        // A NUL byte in an earlier-missing custom path is rejected by the
        // initial raw scan, not treated as an empty record set.
        use std::os::unix::ffi::OsStringExt;
        let nul_path = PathBuf::from(std::ffi::OsString::from_vec(
            b"/tmp/absent-parent/evil\0path".to_vec(),
        ));
        let snapshot = RecordSnapshot::load(
            &AuthorizationSettings {
                dir: nul_path,
                xdg: None,
                xdg_missing: false,
            },
            &project,
        );
        assert!(!snapshot.set_ok);
        assert_eq!(
            snapshot.structural_violations[0].code,
            AUTHORIZATION_RECORD_INVALID
        );

        // Symlinked intermediate and leaf directory components fail closed.
        let linked_parent = temp.path().join("linked-parent");
        symlink(temp.path(), &linked_parent).expect("symlink parent");
        let snapshot = load(&linked_parent.join("records"), &project);
        assert!(!snapshot.set_ok);
        let linked_leaf = temp.path().join("linked-records");
        symlink(&records, &linked_leaf).expect("symlink leaf");
        let snapshot = load(&linked_leaf, &project);
        assert!(!snapshot.set_ok);

        // Record directory inside the project worktree is invalid.
        let inside = project.root.join("authorizations");
        fs::create_dir_all(&inside).expect("inside");
        fs::write(inside.join("valid.toml"), &valid).expect("inside record");
        let snapshot = load(&inside, &project);
        assert!(!snapshot.set_ok);
        assert_eq!(
            snapshot.structural_violations[0].code,
            AUTHORIZATION_RECORD_INVALID
        );

        // Symlinked record file.
        let real = temp.path().join("real.toml");
        fs::write(&real, &valid).expect("real");
        symlink(&real, records.join("link.toml")).expect("symlink record");
        let snapshot = load(&records, &project);
        assert!(!snapshot.set_ok);
        fs::remove_file(records.join("link.toml")).expect("remove link");

        // FIFO record file.
        rustix::fs::mkfifoat(
            rustix::fs::CWD,
            records.join("fifo.toml"),
            rustix::fs::Mode::from_bits_truncate(0o600),
        )
        .expect("fifo");
        let snapshot = load(&records, &project);
        assert!(!snapshot.set_ok);
        fs::remove_file(records.join("fifo.toml")).expect("remove fifo");

        // Oversize, BOM, and non-UTF-8 files.
        for (name, bytes) in [
            ("large.toml", vec![b'a'; (MAX_RECORD_BYTES + 1) as usize]),
            (
                "bom.toml",
                [&[0xEF, 0xBB, 0xBF][..], valid.as_bytes()].concat(),
            ),
            ("utf8.toml", vec![0xFF, 0xFE, 0x00]),
        ] {
            fs::write(records.join(name), &bytes).expect("write bad file");
            let snapshot = load(&records, &project);
            assert!(!snapshot.set_ok, "{name}");
            assert_eq!(
                snapshot.structural_violations[0].code,
                AUTHORIZATION_RECORD_INVALID
            );
            fs::remove_file(records.join(name)).expect("remove bad file");
        }

        // Non-toml files are ignored; valid record loads.
        fs::write(records.join("notes.txt"), "ignored").expect("notes");
        write(&records, "valid.toml", &valid);
        let snapshot = load(&records, &project);
        assert!(snapshot.set_ok);

        // Default XDG root: symlinked root accepted; symlinked agyflow rejected.
        let xdg_root = temp.path().join("real-xdg");
        fs::create_dir_all(xdg_root.join("agyflow/authorizations")).expect("xdg dirs");
        fs::write(xdg_root.join("agyflow/authorizations/valid.toml"), &valid)
            .expect("default record");
        let alias_root = temp.path().join("alias-xdg");
        symlink(&xdg_root, &alias_root).expect("xdg symlink");
        let pinned_root = fs::canonicalize(&alias_root).expect("pinned root");
        let snapshot = RecordSnapshot::load(
            &AuthorizationSettings {
                dir: pinned_root.join("agyflow/authorizations"),
                xdg: Some(pinned_root.clone()),
                xdg_missing: false,
            },
            &project,
        );
        assert!(snapshot.set_ok);
        assert_eq!(snapshot.records.len(), 1);

        // A pinned-missing root stays empty even if the alias appears later.
        let snapshot = RecordSnapshot::load(
            &AuthorizationSettings {
                dir: alias_root.join("agyflow/authorizations"),
                xdg: Some(pinned_root.clone()),
                xdg_missing: true,
            },
            &project,
        );
        assert!(snapshot.set_ok);
        assert!(snapshot.records.is_empty());

        // Replacing the pinned canonical target itself with a symlink fails
        // closed instead of re-resolving through the new link.
        let moved_root = temp.path().join("moved-real-xdg");
        fs::rename(&xdg_root, &moved_root).expect("move root");
        let other_root = temp.path().join("other-xdg");
        fs::create_dir_all(other_root.join("agyflow/authorizations")).expect("other root");
        fs::write(other_root.join("agyflow/authorizations/valid.toml"), &valid)
            .expect("other record");
        symlink(&other_root, &xdg_root).expect("replace pinned root with symlink");
        let snapshot = RecordSnapshot::load(
            &AuthorizationSettings {
                dir: pinned_root.join("agyflow/authorizations"),
                xdg: Some(pinned_root),
                xdg_missing: false,
            },
            &project,
        );
        assert!(!snapshot.set_ok);

        let linked_xdg = temp.path().join("linked-xdg");
        fs::create_dir_all(&linked_xdg).expect("linked xdg");
        symlink(xdg_root.join("agyflow"), linked_xdg.join("agyflow")).expect("agyflow symlink");
        let snapshot = RecordSnapshot::load(
            &AuthorizationSettings {
                dir: linked_xdg.join("agyflow/authorizations"),
                xdg: Some(linked_xdg),
                xdg_missing: false,
            },
            &project,
        );
        assert!(!snapshot.set_ok);
    }
}
