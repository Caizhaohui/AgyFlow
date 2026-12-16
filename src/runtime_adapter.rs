use std::cell::RefCell;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::{platform, project::Project};

#[derive(Serialize, Clone, Debug)]
pub struct ProjectStatus {
    pub state: &'static str,
    pub project_id: Option<String>,
    #[serde(serialize_with = "crate::project::serialize_optional_path")]
    pub root: Option<PathBuf>,
    pub observed_revision: Option<String>,
    pub tasks_total: u64,
    pub tasks_active: u64,
    pub reason: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct OwnershipStatus {
    pub state: &'static str,
    pub project_id: Option<String>,
    #[serde(serialize_with = "crate::project::serialize_optional_path")]
    pub worktree: Option<PathBuf>,
    pub controller_cli: Option<String>,
    pub session_ref: Option<String>,
    pub lease_id: Option<String>,
    pub fencing_token_present: bool,
    pub heartbeat_age_s: Option<u64>,
    pub revision: Option<String>,
    pub policy_fingerprint: Option<String>,
    pub reason: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct SessionStatus {
    pub state: &'static str,
    pub project_id: Option<String>,
    #[serde(serialize_with = "crate::project::serialize_optional_path")]
    pub worktree: Option<PathBuf>,
    pub session_ref: Option<String>,
    pub lease_id: Option<String>,
    pub revision: Option<String>,
    pub policy_fingerprint: Option<String>,
    pub reason: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct ConformanceStatus {
    pub state: &'static str,
    pub project_id: Option<String>,
    #[serde(serialize_with = "crate::project::serialize_optional_path")]
    pub deployed_runtime_path: Option<PathBuf>,
    pub runtime_revision: Option<String>,
    pub audited_code_revision: Option<String>,
    pub policy_fingerprint: Option<String>,
    pub issues: Vec<String>,
    pub reason: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct CompatibilityStatus {
    pub state: &'static str,
    pub controller_cli: Option<String>,
    pub reason: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct ContractStatus {
    pub state: &'static str,
    pub negotiated_version: Option<u32>,
    pub missing_capabilities: Vec<&'static str>,
    pub reason: String,
}

pub trait RuntimeAdapter {
    fn project_status(&self, project: &Project, policy_fingerprint: Option<&str>) -> ProjectStatus;
    fn ownership_status(
        &self,
        project: &Project,
        policy_fingerprint: Option<&str>,
    ) -> OwnershipStatus;
    fn session_status(&self, project: &Project, policy_fingerprint: Option<&str>) -> SessionStatus;
    fn conformance_status(
        &self,
        project: &Project,
        policy_fingerprint: Option<&str>,
    ) -> ConformanceStatus;
    fn compatibility_status(&self) -> CompatibilityStatus;
    fn contract_status(&self) -> ContractStatus;
}

/// Legacy fail-closed results. Their exact serialized bytes are pinned by the
/// predecessor-gate byte-compatibility fixture, so the real adapter reuses
/// them verbatim whenever the contract endpoint is absent or misbehaves.
fn unverified_project_status() -> ProjectStatus {
    ProjectStatus {
        state: "UNVERIFIED",
        project_id: None,
        root: None,
        observed_revision: None,
        tasks_total: 0,
        tasks_active: 0,
        reason: "PROJECT_SCOPED_READ_ONLY_CONTRACT_MISSING".into(),
    }
}

fn unverified_ownership_status() -> OwnershipStatus {
    OwnershipStatus {
        state: "UNVERIFIED",
        project_id: None,
        worktree: None,
        controller_cli: None,
        session_ref: None,
        lease_id: None,
        fencing_token_present: false,
        heartbeat_age_s: None,
        revision: None,
        policy_fingerprint: None,
        reason: "PROJECT_SCOPED_OWNERSHIP_CONTRACT_MISSING".into(),
    }
}

fn unverified_session_status() -> SessionStatus {
    SessionStatus {
        state: "UNVERIFIED",
        project_id: None,
        worktree: None,
        session_ref: None,
        lease_id: None,
        revision: None,
        policy_fingerprint: None,
        reason: "SESSION_BINDING_CONTRACT_MISSING".into(),
    }
}

fn unverified_conformance_status() -> ConformanceStatus {
    ConformanceStatus {
        state: "UNVERIFIED",
        project_id: None,
        deployed_runtime_path: None,
        runtime_revision: None,
        audited_code_revision: None,
        policy_fingerprint: None,
        issues: Vec::new(),
        reason: "RUNTIME_CONFORMANCE_CONTRACT_MISSING".into(),
    }
}

fn unverified_compatibility_status() -> CompatibilityStatus {
    CompatibilityStatus {
        state: "UNVERIFIED",
        controller_cli: None,
        reason: "CONTROLLER_COMPATIBILITY_UNNEGOTIATED".into(),
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn missing_contract_status() -> ContractStatus {
    ContractStatus {
        state: "UNIMPLEMENTED",
        negotiated_version: None,
        missing_capabilities: vec![
            "project_status",
            "ownership_status",
            "ownership_acquire",
            "ownership_release",
            "session_verify",
            "session_bind",
            "conformance_report",
        ],
        reason: "RUNTIME_CONTRACT_ENDPOINT_UNAVAILABLE".into(),
    }
}

/// Default adapter used when no deployed Runtime root is known. Every
/// capability fails closed instead of opening the Runtime database or
/// guessing state. Kept for the gate fail-closed unit test and as the
/// documented no-root fallback.
#[cfg_attr(not(test), allow(dead_code))]
pub struct UnavailableRuntime;

impl RuntimeAdapter for UnavailableRuntime {
    fn project_status(
        &self,
        _project: &Project,
        _policy_fingerprint: Option<&str>,
    ) -> ProjectStatus {
        unverified_project_status()
    }

    fn ownership_status(
        &self,
        _project: &Project,
        _policy_fingerprint: Option<&str>,
    ) -> OwnershipStatus {
        unverified_ownership_status()
    }

    fn session_status(
        &self,
        _project: &Project,
        _policy_fingerprint: Option<&str>,
    ) -> SessionStatus {
        unverified_session_status()
    }

    fn conformance_status(
        &self,
        _project: &Project,
        _policy_fingerprint: Option<&str>,
    ) -> ConformanceStatus {
        unverified_conformance_status()
    }

    fn compatibility_status(&self) -> CompatibilityStatus {
        unverified_compatibility_status()
    }

    fn contract_status(&self) -> ContractStatus {
        missing_contract_status()
    }
}

/// The seven R2 contract capabilities. The adapter only ever invokes the four
/// read-only ones; `ownership_acquire`, `ownership_release` and `session_bind`
/// are write capabilities that stay permanently reported missing, so the gate
/// can never reach `ALLOW` through this adapter.
const CONTRACT_CAPABILITIES: [&str; 7] = [
    "project_status",
    "ownership_status",
    "ownership_acquire",
    "ownership_release",
    "session_verify",
    "session_bind",
    "conformance_report",
];

const CONTRACT_TIMEOUT_MS: u64 = 5000;
const CONTRACT_MAX_OUTPUT: usize = 1 << 20;
/// Real adapter for the deployed Runtime. It invokes the pinned
/// `deployed_runtime_path` entry with the frozen R2 contract command shape
/// (`oma_cli.py contract <capability> --json ...`, read-only capabilities
/// only) under a cleared environment, strictly validates the JSON response
/// (exact key set, vocabulary states, identifier grammar, no control bytes)
/// and falls back to the legacy byte-stable fail-closed results whenever the
/// endpoint is absent, misbehaving, slow or malformed. It never calls the
/// writable `status`/`tick` commands, never opens the Runtime database and
/// never invokes a write capability, so a V4.0 deployment can only reject the
/// unknown `contract` subcommand without touching any state.
pub struct DeployedRuntime {
    root: Option<PathBuf>,
    observed: RefCell<[bool; CONTRACT_CAPABILITIES.len()]>,
}

impl DeployedRuntime {
    pub fn from_root(root: Option<PathBuf>) -> Self {
        Self {
            root,
            observed: RefCell::new([false; CONTRACT_CAPABILITIES.len()]),
        }
    }

    fn entry(&self) -> Option<PathBuf> {
        let entry = self.root.as_ref()?.join("scripts").join("oma_cli.py");
        let handle = platform::open_file_path(&entry).ok()?;
        if !handle.is_regular() {
            return None;
        }
        Some(entry)
    }

    fn python_excluding(&self, project_root: Option<&Path>) -> Option<PathBuf> {
        platform::python_candidates(self.root.as_deref())
            .into_iter()
            .find(|candidate| {
                project_root.is_none_or(|root| !platform::path_within(candidate, root))
            })
    }

    fn mark_observed(&self, capability: &str) {
        if let Some(index) = CONTRACT_CAPABILITIES
            .iter()
            .position(|item| *item == capability)
        {
            self.observed.borrow_mut()[index] = true;
        }
    }

    /// Spawns one read-only contract capability and returns the raw JSON
    /// object, or `None` on any failure (missing root/entry/interpreter,
    /// spawn error, timeout, non-zero exit, oversized or malformed output).
    /// The child is always reaped; a hung child is killed at the fixed
    /// deadline and then waited on.
    fn contract_object(
        &self,
        capability: &str,
        arguments: &[(String, String)],
        project_root: Option<&Path>,
    ) -> Option<Value> {
        let entry = self.entry()?;
        let python = self.python_excluding(project_root)?;
        let mut command = Command::new(&python);
        command
            .arg("-I")
            .arg(&entry)
            .arg("contract")
            .arg(capability)
            .arg("--json");
        for (flag, value) in arguments {
            command.arg(flag).arg(value);
        }
        command
            .env_clear()
            .env("PATH", platform::adapter_env_path())
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        let temp = tempfile::tempfile().ok()?;
        let child_file = temp.try_clone().ok()?;
        command.stdout(Stdio::from(child_file));
        let mut child = platform::spawn_probe(&mut command).ok()?;
        let pid = child.id();
        let started = Instant::now();
        let finished = platform::probe_wait_finished(
            &mut child,
            pid,
            started,
            Duration::from_millis(CONTRACT_TIMEOUT_MS),
        );
        let status = platform::kill_probe_tree(&mut child, pid)?;
        if !finished || !status.success() {
            return None;
        }
        let mut output = temp;
        output.seek(SeekFrom::Start(0)).ok()?;
        let mut data = Vec::new();
        output
            .take((CONTRACT_MAX_OUTPUT as u64) + 1)
            .read_to_end(&mut data)
            .ok()?;
        if data.len() > CONTRACT_MAX_OUTPUT {
            return None;
        }
        let value: Value = serde_json::from_slice(&data).ok()?;
        if !value.is_object() {
            return None;
        }
        Some(value)
    }
}

fn exact_keys(value: &Value, keys: &[&str]) -> Result<(), ()> {
    let object = value.as_object().ok_or(())?;
    if object.len() != keys.len() {
        return Err(());
    }
    for key in keys {
        if !object.contains_key(*key) {
            return Err(());
        }
    }
    Ok(())
}

fn state_of(value: &Value, allowed: &[&'static str]) -> Result<&'static str, ()> {
    let state = value.get("state").and_then(Value::as_str).ok_or(())?;
    allowed
        .iter()
        .copied()
        .find(|candidate| *candidate == state)
        .ok_or(())
}

fn reason_code_of(value: &Value) -> Result<String, ()> {
    let text = value.get("reason_code").and_then(Value::as_str).ok_or(())?;
    if (1..=128).contains(&text.len()) && !text.chars().any(char::is_control) {
        Ok(text.to_owned())
    } else {
        Err(())
    }
}

fn optional_text(value: &Value, key: &str) -> Result<Option<String>, ()> {
    match value.get(key) {
        None => Err(()),
        Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => {
            if text.len() > 4096 || text.chars().any(char::is_control) {
                Err(())
            } else {
                Ok(Some(text.clone()))
            }
        }
        Some(_) => Err(()),
    }
}

fn optional_path(value: &Value, key: &str) -> Result<Option<PathBuf>, ()> {
    match optional_text(value, key)? {
        None => Ok(None),
        Some(text) => {
            let path = Path::new(&text);
            let traverses = path.components().any(|component| {
                matches!(
                    component,
                    std::path::Component::ParentDir | std::path::Component::CurDir
                )
            });
            if !path.is_absolute()
                || traverses
                || text.contains('\0')
                || !platform::external_absolute_path_ok(path)
            {
                Err(())
            } else {
                Ok(Some(PathBuf::from(text)))
            }
        }
    }
}

fn optional_hex(value: &Value, key: &str, length: usize) -> Result<Option<String>, ()> {
    match optional_text(value, key)? {
        None => Ok(None),
        Some(text) => {
            if text.len() == length && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                Ok(Some(text))
            } else {
                Err(())
            }
        }
    }
}

fn hex_identity(value: &Value, key: &str) -> Option<String> {
    let text = value.get(key)?.as_str()?;
    if (text.len() == 40 || text.len() == 64) && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Some(text.to_owned())
    } else {
        None
    }
}

fn required_u64(value: &Value, key: &str) -> Result<u64, ()> {
    value.get(key).and_then(Value::as_u64).ok_or(())
}

fn required_bool(value: &Value, key: &str) -> Result<bool, ()> {
    value.get(key).and_then(Value::as_bool).ok_or(())
}

fn optional_issue_list(value: &Value, key: &str) -> Result<Vec<String>, ()> {
    let items = value.get(key).and_then(Value::as_array).ok_or(())?;
    if items.len() > 64 {
        return Err(());
    }
    items
        .iter()
        .map(|item| match item.as_str() {
            Some(text)
                if !text.is_empty() && text.len() <= 128 && !text.chars().any(char::is_control) =>
            {
                Ok(text.to_owned())
            }
            _ => Err(()),
        })
        .collect()
}

const PROJECT_STATUS_KEYS: [&str; 8] = [
    "state",
    "reason_code",
    "project_id",
    "root",
    "observed_revision",
    "policy_fingerprint",
    "tasks_total",
    "tasks_active",
];

const OWNERSHIP_KEYS: [&str; 11] = [
    "state",
    "reason_code",
    "project_id",
    "worktree",
    "controller_cli",
    "session_ref",
    "lease_id",
    "fencing_token_present",
    "heartbeat_age_s",
    "observed_revision",
    "policy_fingerprint",
];

const SESSION_KEYS: [&str; 8] = [
    "state",
    "reason_code",
    "project_id",
    "worktree",
    "session_ref",
    "lease_id",
    "observed_revision",
    "policy_fingerprint",
];

const CONFORMANCE_KEYS: [&str; 8] = [
    "state",
    "reason_code",
    "project_id",
    "deployed_runtime_path",
    "runtime_revision",
    "audited_code_revision",
    "policy_fingerprint",
    "issues",
];

impl DeployedRuntime {
    fn map_project_status(&self, project: &Project, value: &Value) -> Option<ProjectStatus> {
        let parsed = (|| -> Result<ProjectStatus, ()> {
            exact_keys(value, &PROJECT_STATUS_KEYS)?;
            let state = state_of(
                value,
                &["AVAILABLE", "NOT_REGISTERED", "MISMATCH", "UNVERIFIED"],
            )?;
            let reason = reason_code_of(value)?;
            let project_id = hex_identity(value, "project_id");
            let root = optional_path(value, "root")?;
            let observed_revision = optional_hex(value, "observed_revision", 40)
                .or_else(|_| optional_hex(value, "observed_revision", 64))?;
            let policy_fingerprint = optional_hex(value, "policy_fingerprint", 64)?;
            let tasks_total = required_u64(value, "tasks_total")?;
            let tasks_active = required_u64(value, "tasks_active")?;
            if state == "AVAILABLE"
                && (project_id.is_none()
                    || root.is_none()
                    || observed_revision.is_none()
                    || policy_fingerprint.is_none())
            {
                return Err(());
            }
            if state == "AVAILABLE"
                && (project_id.as_deref() != Some(project.id.as_str())
                    || root.as_deref() != Some(project.root.as_path()))
            {
                return Err(());
            }
            Ok(ProjectStatus {
                state,
                reason,
                project_id,
                root,
                observed_revision,
                tasks_total,
                tasks_active,
            })
        })();
        match parsed.ok() {
            Some(output) => {
                self.mark_observed("project_status");
                Some(output)
            }
            None => None,
        }
    }

    fn map_ownership_status(&self, value: &Value) -> Option<OwnershipStatus> {
        let parsed = (|| -> Result<OwnershipStatus, ()> {
            exact_keys(value, &OWNERSHIP_KEYS)?;
            let state = state_of(
                value,
                &["HELD", "NOT_HELD", "STALE", "MISMATCH", "UNVERIFIED"],
            )?;
            let reason = reason_code_of(value)?;
            let project_id = hex_identity(value, "project_id");
            let worktree = optional_path(value, "worktree")?;
            let controller_cli = optional_text(value, "controller_cli")?;
            let session_ref = optional_text(value, "session_ref")?;
            let lease_id = optional_text(value, "lease_id")?;
            let fencing_token_present = required_bool(value, "fencing_token_present")?;
            let heartbeat_age_s = match value.get("heartbeat_age_s") {
                None => Err(()),
                Some(Value::Null) => Ok(None),
                Some(Value::Number(number)) => number.as_u64().map(Some).ok_or(()),
                Some(Value::String(text)) => {
                    if text.len() <= 20 && text.bytes().all(|byte| byte.is_ascii_digit()) {
                        text.parse::<u64>().map(Some).map_err(|_| ())
                    } else {
                        Err(())
                    }
                }
                Some(_) => Err(()),
            };
            let revision = optional_hex(value, "observed_revision", 40)
                .or_else(|_| optional_hex(value, "observed_revision", 64))?;
            let policy_fingerprint = optional_hex(value, "policy_fingerprint", 64)?;
            Ok(OwnershipStatus {
                state,
                reason,
                project_id,
                worktree,
                controller_cli,
                session_ref,
                lease_id,
                fencing_token_present,
                heartbeat_age_s: heartbeat_age_s?,
                revision,
                policy_fingerprint,
            })
        })();
        match parsed.ok() {
            Some(output) => {
                self.mark_observed("ownership_status");
                Some(output)
            }
            None => None,
        }
    }

    fn map_session_status(&self, value: &Value) -> Option<SessionStatus> {
        let parsed = (|| -> Result<SessionStatus, ()> {
            exact_keys(value, &SESSION_KEYS)?;
            let state = state_of(
                value,
                &["BOUND", "NOT_BOUND", "REVISION_MISMATCH", "UNVERIFIED"],
            )?;
            let reason = reason_code_of(value)?;
            let project_id = hex_identity(value, "project_id");
            let worktree = optional_path(value, "worktree")?;
            let session_ref = optional_text(value, "session_ref")?;
            let lease_id = optional_text(value, "lease_id")?;
            let revision = optional_hex(value, "observed_revision", 40)
                .or_else(|_| optional_hex(value, "observed_revision", 64))?;
            let policy_fingerprint = optional_hex(value, "policy_fingerprint", 64)?;
            Ok(SessionStatus {
                state,
                reason,
                project_id,
                worktree,
                session_ref,
                lease_id,
                revision,
                policy_fingerprint,
            })
        })();
        match parsed.ok() {
            Some(output) => {
                self.mark_observed("session_verify");
                Some(output)
            }
            None => None,
        }
    }

    fn map_conformance_status(&self, value: &Value) -> Option<ConformanceStatus> {
        let parsed = (|| -> Result<ConformanceStatus, ()> {
            exact_keys(value, &CONFORMANCE_KEYS)?;
            let state = state_of(value, &["CONFORMANT", "DRIFT", "UNVERIFIED"])?;
            let reason = reason_code_of(value)?;
            let project_id = hex_identity(value, "project_id");
            let deployed_runtime_path = optional_path(value, "deployed_runtime_path")?;
            let runtime_revision = optional_hex(value, "runtime_revision", 40)
                .or_else(|_| optional_hex(value, "runtime_revision", 64))?;
            let audited_code_revision = optional_hex(value, "audited_code_revision", 40)
                .or_else(|_| optional_hex(value, "audited_code_revision", 64))?;
            let policy_fingerprint = optional_hex(value, "policy_fingerprint", 64)?;
            let issues = optional_issue_list(value, "issues")?;
            if state == "CONFORMANT"
                && (project_id.is_none()
                    || deployed_runtime_path.is_none()
                    || runtime_revision.is_none()
                    || policy_fingerprint.is_none())
            {
                return Err(());
            }
            Ok(ConformanceStatus {
                state,
                reason,
                project_id,
                deployed_runtime_path,
                runtime_revision,
                audited_code_revision,
                policy_fingerprint,
                issues,
            })
        })();
        match parsed.ok() {
            Some(output) => {
                self.mark_observed("conformance_report");
                Some(output)
            }
            None => None,
        }
    }
}

impl RuntimeAdapter for DeployedRuntime {
    fn project_status(&self, project: &Project, policy_fingerprint: Option<&str>) -> ProjectStatus {
        let (Some(revision), Some(fingerprint)) = (project.revision.as_deref(), policy_fingerprint)
        else {
            return unverified_project_status();
        };
        let Some(value) = self.contract_object(
            "project-status",
            &[
                ("--project-id".into(), project.id.clone()),
                ("--root".into(), project.root.to_string_lossy().into_owned()),
                (
                    "--worktree".into(),
                    project.root.to_string_lossy().into_owned(),
                ),
                ("--revision".into(), revision.to_owned()),
                ("--policy-fingerprint".into(), fingerprint.to_owned()),
            ],
            Some(&project.root),
        ) else {
            return unverified_project_status();
        };
        self.map_project_status(project, &value)
            .unwrap_or_else(unverified_project_status)
    }

    fn ownership_status(
        &self,
        project: &Project,
        policy_fingerprint: Option<&str>,
    ) -> OwnershipStatus {
        let (Some(revision), Some(fingerprint)) = (project.revision.as_deref(), policy_fingerprint)
        else {
            return unverified_ownership_status();
        };
        let Some(value) = self.contract_object(
            "ownership-status",
            &[
                ("--project-id".into(), project.id.clone()),
                (
                    "--worktree".into(),
                    project.root.to_string_lossy().into_owned(),
                ),
                ("--revision".into(), revision.to_owned()),
                ("--policy-fingerprint".into(), fingerprint.to_owned()),
            ],
            Some(&project.root),
        ) else {
            return unverified_ownership_status();
        };
        self.map_ownership_status(&value)
            .unwrap_or_else(unverified_ownership_status)
    }

    fn session_status(&self, project: &Project, policy_fingerprint: Option<&str>) -> SessionStatus {
        let (Some(revision), Some(fingerprint)) = (project.revision.as_deref(), policy_fingerprint)
        else {
            return unverified_session_status();
        };
        let Some(value) = self.contract_object(
            "session-verify",
            &[
                ("--project-id".into(), project.id.clone()),
                (
                    "--worktree".into(),
                    project.root.to_string_lossy().into_owned(),
                ),
                ("--revision".into(), revision.to_owned()),
                ("--policy-fingerprint".into(), fingerprint.to_owned()),
            ],
            Some(&project.root),
        ) else {
            return unverified_session_status();
        };
        self.map_session_status(&value)
            .unwrap_or_else(unverified_session_status)
    }

    fn conformance_status(
        &self,
        project: &Project,
        policy_fingerprint: Option<&str>,
    ) -> ConformanceStatus {
        let Some(fingerprint) = policy_fingerprint else {
            return unverified_conformance_status();
        };
        let Some(value) = self.contract_object(
            "conformance",
            &[
                ("--project-id".into(), project.id.clone()),
                ("--policy-fingerprint".into(), fingerprint.to_owned()),
            ],
            Some(&project.root),
        ) else {
            return unverified_conformance_status();
        };
        self.map_conformance_status(&value)
            .unwrap_or_else(unverified_conformance_status)
    }

    fn compatibility_status(&self) -> CompatibilityStatus {
        // The R2 contract v1 vocabulary has no compatibility capability, so
        // controller compatibility stays honestly unverified.
        unverified_compatibility_status()
    }

    fn contract_status(&self) -> ContractStatus {
        let observed = self.observed.borrow();
        let write_capabilities_implemented = false;
        let missing: Vec<&'static str> = CONTRACT_CAPABILITIES
            .iter()
            .enumerate()
            .filter(|(index, capability)| {
                **capability == "ownership_acquire"
                    || **capability == "ownership_release"
                    || **capability == "session_bind"
                    || !observed[*index]
            })
            .map(|(_, capability)| *capability)
            .collect();
        let all_read_only_observed =
            CONTRACT_CAPABILITIES
                .iter()
                .enumerate()
                .all(|(index, capability)| {
                    matches!(
                        *capability,
                        "ownership_acquire" | "ownership_release" | "session_bind"
                    ) || observed[index]
                });
        ContractStatus {
            state: "UNIMPLEMENTED",
            negotiated_version: if all_read_only_observed && !write_capabilities_implemented {
                Some(crate::contract::VERSION)
            } else {
                None
            },
            missing_capabilities: missing,
            reason: if all_read_only_observed {
                "RUNTIME_CONTRACT_WRITE_CAPABILITIES_MISSING".into()
            } else {
                "RUNTIME_CONTRACT_ENDPOINT_UNAVAILABLE".into()
            },
        }
    }
}

#[cfg(test)]
pub struct MockRuntime {
    project_registered: bool,
    ownership_held: bool,
    controller_cli: &'static str,
    session_ref: &'static str,
    ownership_session_ref: &'static str,
    ownership_lease_id: &'static str,
    session_lease_id: &'static str,
    worktree_mismatch: bool,
    session_worktree_mismatch: bool,
    ownership_revision_mismatch: bool,
    ownership_policy_mismatch: bool,
    session_revision: Option<String>,
    heartbeat_age_s: Option<u64>,
    fencing_token_present: bool,
    conformance: &'static str,
    conformance_policy_mismatch: bool,
    conformance_revision_mismatch: bool,
    conformance_audit_revision_mismatch: bool,
    conformance_audit_revision_missing: bool,
    conformance_issues: bool,
    conformance_root_mismatch: bool,
    compatibility: &'static str,
    contract_implemented: bool,
}

#[cfg(test)]
impl MockRuntime {
    pub fn available() -> Self {
        Self {
            project_registered: true,
            ownership_held: true,
            controller_cli: "agy",
            session_ref: "mock-session",
            ownership_session_ref: "mock-session",
            ownership_lease_id: "mock-lease",
            session_lease_id: "mock-lease",
            worktree_mismatch: false,
            session_worktree_mismatch: false,
            ownership_revision_mismatch: false,
            ownership_policy_mismatch: false,
            session_revision: None,
            heartbeat_age_s: Some(5),
            fencing_token_present: true,
            conformance: "CONFORMANT",
            conformance_policy_mismatch: false,
            conformance_revision_mismatch: false,
            conformance_audit_revision_mismatch: false,
            conformance_audit_revision_missing: false,
            conformance_issues: false,
            conformance_root_mismatch: false,
            compatibility: "PASS",
            contract_implemented: true,
        }
    }

    pub fn drift() -> Self {
        Self {
            conformance: "DRIFT",
            ..Self::available()
        }
    }

    pub fn conformance_revision_mismatch() -> Self {
        Self {
            conformance_revision_mismatch: true,
            ..Self::available()
        }
    }

    pub fn conformance_audit_revision_mismatch() -> Self {
        Self {
            conformance_audit_revision_mismatch: true,
            ..Self::available()
        }
    }

    pub fn conformance_audit_revision_missing() -> Self {
        Self {
            conformance_audit_revision_missing: true,
            ..Self::available()
        }
    }

    pub fn conformance_issues_reported() -> Self {
        Self {
            conformance_issues: true,
            ..Self::available()
        }
    }

    pub fn conformance_root_mismatch() -> Self {
        Self {
            conformance_root_mismatch: true,
            ..Self::available()
        }
    }

    pub fn compatibility_unverified() -> Self {
        Self {
            compatibility: "UNVERIFIED",
            ..Self::available()
        }
    }

    pub fn contract_unimplemented() -> Self {
        Self {
            contract_implemented: false,
            ..Self::available()
        }
    }

    pub fn not_registered() -> Self {
        Self {
            project_registered: false,
            ..Self::available()
        }
    }

    pub fn not_held() -> Self {
        Self {
            ownership_held: false,
            ..Self::available()
        }
    }

    pub fn revision_mismatch() -> Self {
        Self {
            session_revision: Some("0".repeat(40)),
            ..Self::available()
        }
    }

    pub fn foreign_controller() -> Self {
        Self {
            controller_cli: "codex",
            ..Self::available()
        }
    }

    pub fn stale_heartbeat() -> Self {
        Self {
            heartbeat_age_s: Some(3600),
            ..Self::available()
        }
    }

    pub fn missing_fence() -> Self {
        Self {
            fencing_token_present: false,
            ..Self::available()
        }
    }

    pub fn session_mismatch() -> Self {
        Self {
            ownership_session_ref: "other-session",
            ..Self::available()
        }
    }

    pub fn lease_mismatch() -> Self {
        Self {
            ownership_lease_id: "other-lease",
            ..Self::available()
        }
    }

    pub fn worktree_mismatch() -> Self {
        Self {
            worktree_mismatch: true,
            ..Self::available()
        }
    }

    pub fn session_worktree_mismatch() -> Self {
        Self {
            session_worktree_mismatch: true,
            ..Self::available()
        }
    }

    pub fn missing_ownership_session_ref() -> Self {
        Self {
            ownership_session_ref: "",
            ..Self::available()
        }
    }

    pub fn ownership_revision_mismatch() -> Self {
        Self {
            ownership_revision_mismatch: true,
            ..Self::available()
        }
    }

    pub fn ownership_policy_mismatch() -> Self {
        Self {
            ownership_policy_mismatch: true,
            ..Self::available()
        }
    }

    pub fn conformance_fingerprint_mismatch() -> Self {
        Self {
            conformance_policy_mismatch: true,
            ..Self::available()
        }
    }
}

#[cfg(test)]
impl RuntimeAdapter for MockRuntime {
    fn project_status(
        &self,
        project: &Project,
        _policy_fingerprint: Option<&str>,
    ) -> ProjectStatus {
        if self.project_registered {
            ProjectStatus {
                state: "AVAILABLE",
                project_id: Some(project.id.clone()),
                root: Some(project.root.clone()),
                observed_revision: project.revision.clone(),
                tasks_total: 1,
                tasks_active: 0,
                reason: "MOCK_REGISTERED".into(),
            }
        } else {
            ProjectStatus {
                state: "NOT_REGISTERED",
                project_id: None,
                root: None,
                observed_revision: None,
                tasks_total: 0,
                tasks_active: 0,
                reason: "MOCK_NOT_REGISTERED".into(),
            }
        }
    }

    fn ownership_status(
        &self,
        project: &Project,
        policy_fingerprint: Option<&str>,
    ) -> OwnershipStatus {
        if self.ownership_held {
            OwnershipStatus {
                state: "HELD",
                project_id: Some(project.id.clone()),
                worktree: Some(if self.worktree_mismatch {
                    PathBuf::from("/other-worktree")
                } else {
                    project.root.clone()
                }),
                controller_cli: Some(self.controller_cli.to_owned()),
                session_ref: Some(self.ownership_session_ref.to_owned()),
                lease_id: Some(self.ownership_lease_id.to_owned()),
                fencing_token_present: self.fencing_token_present,
                heartbeat_age_s: self.heartbeat_age_s,
                revision: if self.ownership_revision_mismatch {
                    Some("0".repeat(40))
                } else {
                    project.revision.clone()
                },
                policy_fingerprint: if self.ownership_policy_mismatch {
                    Some("0".repeat(64))
                } else {
                    policy_fingerprint.map(str::to_owned)
                },
                reason: "MOCK_HELD".into(),
            }
        } else {
            OwnershipStatus {
                state: "NOT_HELD",
                project_id: None,
                worktree: None,
                controller_cli: None,
                session_ref: None,
                lease_id: None,
                fencing_token_present: false,
                heartbeat_age_s: None,
                revision: None,
                policy_fingerprint: None,
                reason: "MOCK_NOT_HELD".into(),
            }
        }
    }

    fn session_status(&self, project: &Project, policy_fingerprint: Option<&str>) -> SessionStatus {
        let revision = self
            .session_revision
            .clone()
            .or_else(|| project.revision.clone());
        let bound = revision.is_some() && revision == project.revision;
        SessionStatus {
            state: if bound { "BOUND" } else { "REVISION_MISMATCH" },
            project_id: Some(project.id.clone()),
            worktree: Some(if self.session_worktree_mismatch {
                PathBuf::from("/other-worktree")
            } else {
                project.root.clone()
            }),
            session_ref: Some(self.session_ref.to_owned()),
            lease_id: Some(self.session_lease_id.to_owned()),
            revision,
            policy_fingerprint: policy_fingerprint.map(str::to_owned),
            reason: if bound {
                "MOCK_BOUND".into()
            } else {
                "MOCK_REVISION_MISMATCH".into()
            },
        }
    }

    fn conformance_status(
        &self,
        project: &Project,
        policy_fingerprint: Option<&str>,
    ) -> ConformanceStatus {
        let fingerprint = if self.conformance_policy_mismatch {
            Some("0".repeat(64))
        } else {
            policy_fingerprint.map(str::to_owned)
        };
        ConformanceStatus {
            state: self.conformance,
            project_id: Some(project.id.clone()),
            deployed_runtime_path: Some(if self.conformance_root_mismatch {
                PathBuf::from("/other-runtime")
            } else {
                PathBuf::from("/tmp/runtime")
            }),
            runtime_revision: Some(if self.conformance_revision_mismatch {
                "0".repeat(40)
            } else {
                "b".repeat(40)
            }),
            audited_code_revision: if self.conformance_audit_revision_missing {
                None
            } else {
                Some(if self.conformance_audit_revision_mismatch {
                    "0".repeat(40)
                } else {
                    "c".repeat(40)
                })
            },
            policy_fingerprint: fingerprint,
            issues: if self.conformance == "DRIFT" || self.conformance_issues {
                vec!["MOCK_ROUTE_DRIFT".to_owned()]
            } else {
                Vec::new()
            },
            reason: "MOCK_CONFORMANCE".into(),
        }
    }

    fn compatibility_status(&self) -> CompatibilityStatus {
        CompatibilityStatus {
            state: self.compatibility,
            controller_cli: Some(self.controller_cli.to_owned()),
            reason: if self.compatibility == "PASS" {
                "MOCK_COMPATIBILITY_NEGOTIATED".into()
            } else {
                "MOCK_COMPATIBILITY_UNNEGOTIATED".into()
            },
        }
    }

    fn contract_status(&self) -> ContractStatus {
        if self.contract_implemented {
            ContractStatus {
                state: "IMPLEMENTED",
                negotiated_version: Some(crate::contract::VERSION),
                missing_capabilities: Vec::new(),
                reason: "MOCK_CONTRACT_NEGOTIATED".into(),
            }
        } else {
            ContractStatus {
                state: "UNIMPLEMENTED",
                negotiated_version: None,
                missing_capabilities: vec!["conformance_report"],
                reason: "MOCK_CONTRACT_UNNEGOTIATED".into(),
            }
        }
    }
}

#[cfg(test)]
mod deployed_runtime_tests {
    use super::*;
    use serde_json::json;

    fn adapter() -> DeployedRuntime {
        DeployedRuntime::from_root(None)
    }

    fn project() -> Project {
        Project {
            id: "a".repeat(64),
            worktree_id: "b".repeat(64),
            root: PathBuf::from("/tmp/worktree"),
            git_common_dir: None,
            revision: Some("c".repeat(40)),
        }
    }

    fn valid_project_response() -> Value {
        json!({
            "state": "AVAILABLE",
            "reason_code": "REGISTERED",
            "project_id": "a".repeat(64),
            "root": "/tmp/worktree",
            "observed_revision": "c".repeat(40),
            "policy_fingerprint": "d".repeat(64),
            "tasks_total": 1,
            "tasks_active": 0,
        })
    }

    #[test]
    fn valid_contract_responses_map_onto_statuses() {
        let adapter = adapter();
        let project = project();
        let status = adapter
            .map_project_status(&project, &valid_project_response())
            .expect("valid project response");
        assert_eq!(status.state, "AVAILABLE");
        assert_eq!(status.project_id.as_deref(), Some(project.id.as_str()));
        assert_eq!(status.tasks_total, 1);

        let ownership = adapter
            .map_ownership_status(&json!({
                "state": "HELD",
                "reason_code": "HELD",
                "project_id": "a".repeat(64),
                "worktree": "/tmp/worktree",
                "controller_cli": "agy",
                "session_ref": "session-1",
                "lease_id": "lease-1",
                "fencing_token_present": true,
                "heartbeat_age_s": 5,
                "observed_revision": "c".repeat(40),
                "policy_fingerprint": "d".repeat(64),
            }))
            .expect("valid ownership response");
        assert_eq!(ownership.state, "HELD");
        assert!(ownership.fencing_token_present);

        let session = adapter
            .map_session_status(&json!({
                "state": "BOUND",
                "reason_code": "BOUND",
                "project_id": "a".repeat(64),
                "worktree": "/tmp/worktree",
                "session_ref": "session-1",
                "lease_id": "lease-1",
                "observed_revision": "c".repeat(40),
                "policy_fingerprint": "d".repeat(64),
            }))
            .expect("valid session response");
        assert_eq!(session.state, "BOUND");

        let conformance = adapter
            .map_conformance_status(&json!({
                "state": "CONFORMANT",
                "reason_code": "CONFORMANT",
                "project_id": "a".repeat(64),
                "deployed_runtime_path": "/tmp/runtime",
                "runtime_revision": "b".repeat(40),
                "audited_code_revision": "c".repeat(40),
                "policy_fingerprint": "d".repeat(64),
                "issues": [],
            }))
            .expect("valid conformance response");
        assert_eq!(conformance.state, "CONFORMANT");
        assert!(conformance.issues.is_empty());
    }

    #[test]
    fn malformed_contract_responses_fail_closed() {
        let adapter = adapter();
        let project = project();

        // Unknown extra field.
        let mut extra = valid_project_response();
        extra["unexpected"] = json!(1);
        assert!(adapter.map_project_status(&project, &extra).is_none());
        // Missing key.
        let mut missing = valid_project_response();
        missing
            .as_object_mut()
            .expect("valid response object")
            .remove("tasks_total");
        assert!(adapter.map_project_status(&project, &missing).is_none());
        // Wrong type.
        let mut wrong = valid_project_response();
        wrong["tasks_total"] = json!("one");
        assert!(adapter.map_project_status(&project, &wrong).is_none());
        // Out-of-vocabulary state.
        let mut state = valid_project_response();
        state["state"] = json!("REGISTERED");
        assert!(adapter.map_project_status(&project, &state).is_none());
        // AVAILABLE must carry the full identity binding.
        let mut identity = valid_project_response();
        identity["project_id"] = Value::Null;
        assert!(adapter.map_project_status(&project, &identity).is_none());
        // Project identity mismatch fails closed.
        let mut foreign = valid_project_response();
        foreign["project_id"] = json!("f".repeat(64));
        assert!(adapter.map_project_status(&project, &foreign).is_none());
        // Root mismatch fails closed.
        let mut moved = valid_project_response();
        moved["root"] = json!("/other/worktree");
        assert!(adapter.map_project_status(&project, &moved).is_none());
        // Control character in reason_code fails closed.
        let mut reason = valid_project_response();
        reason["reason_code"] = json!("bad\nreason");
        assert!(adapter.map_project_status(&project, &reason).is_none());
        // Non-object output fails closed.
        assert!(
            adapter
                .map_project_status(&project, &json!([1, 2]))
                .is_none()
        );
        // Traversal in a path field fails closed.
        let mut traversing = valid_project_response();
        traversing["root"] = json!("/tmp/../worktree");
        assert!(adapter.map_project_status(&project, &traversing).is_none());
        // Wrong issue element type fails closed.
        let mut issues = json!({
            "state": "CONFORMANT",
            "reason_code": "CONFORMANT",
            "project_id": "a".repeat(64),
            "deployed_runtime_path": "/tmp/runtime",
            "runtime_revision": "b".repeat(40),
            "audited_code_revision": "c".repeat(40),
            "policy_fingerprint": "d".repeat(64),
            "issues": [1],
        });
        assert!(adapter.map_conformance_status(&issues).is_none());
        issues["issues"] = json!([]);
        assert!(adapter.map_conformance_status(&issues).is_some());
    }

    #[test]
    fn write_capabilities_stay_missing_and_gate_stays_denied_by_contract() {
        let adapter = adapter();
        let status = adapter.contract_status();
        assert_eq!(status.state, "UNIMPLEMENTED");
        assert!(status.missing_capabilities.contains(&"ownership_acquire"));
        assert!(status.missing_capabilities.contains(&"session_bind"));
        // Compatibility stays honestly unverified: contract v1 has no such
        // capability.
        assert_eq!(adapter.compatibility_status().state, "UNVERIFIED");
    }
}

#[cfg(test)]
mod deployed_probe_tmp {
    use super::*;

    #[test]
    fn probe_debug_prints() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("runtime");
        std::fs::create_dir_all(root.join("scripts")).expect("dirs");
        std::fs::write(
            root.join("scripts/oma_cli.py"),
            "#!/usr/bin/python3\nimport json, sys\nargs = sys.argv[1:]\nflags = {}\ni = 2\nwhile i + 1 < len(args):\n    if args[i] == \"--json\":\n        i += 1\n        continue\n    flags[args[i]] = args[i + 1]\n    i += 2\ncap = args[1]\nbody = {\"reason_code\": \"CONTRACT_OK\", \"state\": \"AVAILABLE\", \"project_id\": flags[\"--project-id\"], \"root\": flags[\"--root\"], \"observed_revision\": flags[\"--revision\"], \"policy_fingerprint\": flags[\"--policy-fingerprint\"], \"tasks_total\": 1, \"tasks_active\": 0}\nsys.stdout.write(json.dumps(body))\n",
        )
        .expect("write");
        let adapter = DeployedRuntime::from_root(Some(root.clone()));
        let project = Project {
            id: "a".repeat(64),
            worktree_id: "b".repeat(64),
            root: PathBuf::from("/tmp/worktree"),
            git_common_dir: None,
            revision: Some("c".repeat(40)),
        };
        let entry = adapter.entry();
        let python = adapter.python_excluding(None);
        println!("entry={entry:?} python={python:?}");
        let status = adapter.project_status(&project, Some(&"d".repeat(64)));
        println!("status={status:?}");
        let object = adapter.contract_object(
            "project-status",
            &[
                ("--project-id".into(), "a".repeat(64)),
                ("--root".into(), "/tmp/worktree".into()),
                ("--worktree".into(), "/tmp/worktree".into()),
                ("--revision".into(), "c".repeat(40)),
                ("--policy-fingerprint".into(), "d".repeat(64)),
            ],
            None,
        );
        println!("object={object:?}");
    }
}
