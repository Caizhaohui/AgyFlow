use std::path::PathBuf;

use serde::Serialize;

use crate::{
    contract,
    policy::Policy,
    project::Project,
    runtime_adapter::{
        ConformanceStatus, OwnershipStatus, ProjectStatus, RuntimeAdapter, SessionStatus,
    },
};

pub const VERSION: u32 = 1;

#[derive(Serialize)]
pub struct PolicySummary {
    pub version: Option<&'static str>,
    pub validation: &'static str,
    pub fingerprint: Option<String>,
    pub roles: Vec<String>,
}

#[derive(Serialize)]
pub struct ProjectSummary {
    pub id: String,
    pub root: PathBuf,
    pub initialized: bool,
    pub revision: Option<String>,
}

#[derive(Serialize)]
pub struct RuntimeSummary {
    pub binding: &'static str,
    pub compatibility: &'static str,
    pub project: ProjectStatus,
    pub ownership: OwnershipStatus,
    pub session: SessionStatus,
    pub conformance: ConformanceStatus,
}

#[derive(Serialize)]
pub struct ContractSummary {
    pub schema: &'static str,
    pub version: u32,
    pub status: &'static str,
}

#[derive(Serialize)]
pub struct GateDecision {
    pub schema: &'static str,
    pub version: u32,
    pub decision: &'static str,
    pub role: String,
    pub revision: String,
    pub blockers: Vec<String>,
    pub policy: PolicySummary,
    pub project: ProjectSummary,
    pub runtime: RuntimeSummary,
    pub contract: ContractSummary,
}

pub fn normalize_role(input: &str) -> Option<&'static str> {
    match input {
        "controller" | "R0_CONTROLLER" => Some("R0_CONTROLLER"),
        "architect" | "R2_ARCHITECT" => Some("R2_ARCHITECT"),
        "developer" | "complex_developer" | "R3_PRIMARY_DEVELOPER" => Some("R3_PRIMARY_DEVELOPER"),
        "routine_developer" | "R4_SECONDARY_DEVELOPER" => Some("R4_SECONDARY_DEVELOPER"),
        "reviewer" | "independent_reviewer" | "R8_INDEPENDENT_REVIEWER" => {
            Some("R8_INDEPENDENT_REVIEWER")
        }
        "scientist" | "scientific_analyst" | "R7_SCIENTIFIC_ANALYST" => {
            Some("R7_SCIENTIFIC_ANALYST")
        }
        _ => None,
    }
}

fn add(blockers: &mut Vec<String>, code: &str) {
    if !blockers.iter().any(|blocker| blocker == code) {
        blockers.push(code.to_owned());
    }
}

pub fn evaluate(
    policy: &Policy,
    project: &Project,
    initialized: bool,
    requested_role: &str,
    revision: &str,
    adapter: &dyn RuntimeAdapter,
) -> GateDecision {
    let mut blockers = Vec::new();

    if policy.validation != "PASS" {
        add(&mut blockers, "POLICY_VALIDATION_FAILED");
    }
    if policy.version != Some("4.2") {
        add(&mut blockers, "POLICY_VERSION_NOT_V4_2");
    }
    if policy.fingerprint.is_none() {
        add(&mut blockers, "POLICY_FINGERPRINT_UNAVAILABLE");
    }
    if !initialized {
        add(&mut blockers, "PROJECT_NOT_INITIALIZED");
    }
    if revision.is_empty() {
        add(&mut blockers, "PROJECT_REVISION_UNAVAILABLE");
    }

    let role = normalize_role(requested_role);
    if role.is_none() {
        add(&mut blockers, "ROLE_UNKNOWN");
    }
    let role_name = role.unwrap_or(requested_role);
    if !policy
        .roles
        .iter()
        .any(|authorized| authorized == role_name)
    {
        add(&mut blockers, "ROLE_NOT_AUTHORIZED");
    }

    let project_status = adapter.project_status(project);
    match project_status.state {
        "AVAILABLE" => {
            if project_status.project_id.as_deref() != Some(project.id.as_str()) {
                add(&mut blockers, "RUNTIME_PROJECT_MISMATCH");
            }
        }
        "NOT_REGISTERED" => add(&mut blockers, "RUNTIME_PROJECT_NOT_REGISTERED"),
        "MISMATCH" => add(&mut blockers, "RUNTIME_PROJECT_MISMATCH"),
        _ => add(&mut blockers, "RUNTIME_PROJECT_UNVERIFIED"),
    }

    let ownership = adapter.ownership_status(project);
    match ownership.state {
        "HELD" => {
            if ownership.project_id.as_deref() != Some(project.id.as_str()) {
                add(&mut blockers, "RUNTIME_OWNERSHIP_MISMATCH");
            }
            if ownership.controller_cli.as_deref() != Some("agy") {
                add(&mut blockers, "CONTROLLER_NOT_ANTIGRAVITY");
            }
        }
        "NOT_HELD" => add(&mut blockers, "RUNTIME_OWNERSHIP_NOT_HELD"),
        "STALE" => add(&mut blockers, "RUNTIME_OWNERSHIP_STALE"),
        "MISMATCH" => add(&mut blockers, "RUNTIME_OWNERSHIP_MISMATCH"),
        _ => add(&mut blockers, "RUNTIME_OWNERSHIP_UNVERIFIED"),
    }

    let session = adapter.session_status(project, policy.fingerprint.as_deref());
    match session.state {
        "BOUND" => {
            if session.project_id.as_deref() != Some(project.id.as_str()) {
                add(&mut blockers, "RUNTIME_SESSION_PROJECT_MISMATCH");
            }
            if !revision.is_empty() && session.revision.as_deref() != Some(revision) {
                add(&mut blockers, "RUNTIME_SESSION_REVISION_MISMATCH");
            }
            if session.policy_fingerprint.as_deref() != policy.fingerprint.as_deref() {
                add(&mut blockers, "RUNTIME_SESSION_POLICY_MISMATCH");
            }
        }
        "NOT_BOUND" => add(&mut blockers, "RUNTIME_SESSION_NOT_BOUND"),
        "REVISION_MISMATCH" => add(&mut blockers, "RUNTIME_SESSION_REVISION_MISMATCH"),
        _ => add(&mut blockers, "RUNTIME_SESSION_UNVERIFIED"),
    }

    let conformance = adapter.conformance_status(policy.fingerprint.as_deref());
    match conformance.state {
        "CONFORMANT" => {}
        "DRIFT" => add(&mut blockers, "RUNTIME_CONFORMANCE_DRIFT"),
        _ => add(&mut blockers, "RUNTIME_CONFORMANCE_UNVERIFIED"),
    }

    let document = contract::document();
    GateDecision {
        schema: "agy-collab.gate",
        version: VERSION,
        decision: if blockers.is_empty() { "ALLOW" } else { "DENY" },
        role: role_name.to_owned(),
        revision: revision.to_owned(),
        blockers,
        policy: PolicySummary {
            version: policy.version,
            validation: policy.validation,
            fingerprint: policy.fingerprint.clone(),
            roles: policy.roles.clone(),
        },
        project: ProjectSummary {
            id: project.id.clone(),
            root: project.root.clone(),
            initialized,
            revision: project.revision.clone(),
        },
        runtime: RuntimeSummary {
            binding: policy.runtime.binding,
            compatibility: policy.runtime.compatibility,
            project: project_status,
            ownership,
            session,
            conformance,
        },
        contract: ContractSummary {
            schema: document.schema,
            version: document.version,
            status: document.status,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::Runtime;
    use crate::runtime_adapter::{MockRuntime, UnavailableRuntime};

    fn policy() -> Policy {
        Policy {
            version: Some("4.2"),
            fingerprint: Some("f".repeat(64)),
            registry: "PASS",
            validation: "PASS",
            reasons: Vec::new(),
            roles: [
                "R0_CONTROLLER",
                "R2_ARCHITECT",
                "R3_PRIMARY_DEVELOPER",
                "R4_SECONDARY_DEVELOPER",
                "R7_SCIENTIFIC_ANALYST",
                "R8_INDEPENDENT_REVIEWER",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
            controller_model: Some("gemini-4-hydrogen-medium".to_owned()),
            controller_reasoning: Some("medium".to_owned()),
            runtime: Runtime {
                root: None,
                binding: "PASS",
                compatibility: "UNVERIFIED",
                ownership: "UNVERIFIED",
                session: "UNVERIFIED",
                active_task: "UNVERIFIED",
                worker: "UNVERIFIED",
                blocked_reason: "test",
            },
        }
    }

    fn project() -> Project {
        Project {
            id: "project".to_owned(),
            root: PathBuf::from("/tmp/project"),
            git_common_dir: None,
            revision: Some("a".repeat(40)),
        }
    }

    #[test]
    fn mock_available_reaches_allow() -> Result<(), Box<dyn std::error::Error>> {
        let policy = policy();
        let project = project();
        let revision = project.revision.clone().ok_or("revision")?;
        let decision = evaluate(
            &policy,
            &project,
            true,
            "developer",
            &revision,
            &MockRuntime::available(),
        );
        assert_eq!(decision.decision, "ALLOW");
        assert!(decision.blockers.is_empty());
        assert_eq!(decision.role, "R3_PRIMARY_DEVELOPER");
        Ok(())
    }

    #[test]
    fn unavailable_runtime_fails_closed() -> Result<(), Box<dyn std::error::Error>> {
        let policy = policy();
        let project = project();
        let revision = project.revision.clone().ok_or("revision")?;
        let decision = evaluate(
            &policy,
            &project,
            true,
            "developer",
            &revision,
            &UnavailableRuntime,
        );
        assert_eq!(decision.decision, "DENY");
        for expected in [
            "RUNTIME_PROJECT_UNVERIFIED",
            "RUNTIME_OWNERSHIP_UNVERIFIED",
            "RUNTIME_SESSION_UNVERIFIED",
            "RUNTIME_CONFORMANCE_UNVERIFIED",
        ] {
            assert!(decision.blockers.iter().any(|b| b == expected));
        }
        Ok(())
    }

    #[test]
    fn drift_and_revision_mismatch_are_blocked() -> Result<(), Box<dyn std::error::Error>> {
        let policy = policy();
        let project = project();
        let revision = project.revision.clone().ok_or("revision")?;
        let drift = evaluate(
            &policy,
            &project,
            true,
            "developer",
            &revision,
            &MockRuntime::drift(),
        );
        assert!(
            drift
                .blockers
                .iter()
                .any(|b| b == "RUNTIME_CONFORMANCE_DRIFT")
        );

        let mismatch = evaluate(
            &policy,
            &project,
            true,
            "developer",
            &revision,
            &MockRuntime::revision_mismatch(),
        );
        assert!(
            mismatch
                .blockers
                .iter()
                .any(|b| b == "RUNTIME_SESSION_REVISION_MISMATCH")
        );
        Ok(())
    }

    #[test]
    fn foreign_controller_and_unknown_role_are_blocked() -> Result<(), Box<dyn std::error::Error>> {
        let policy = policy();
        let project = project();
        let revision = project.revision.clone().ok_or("revision")?;
        let foreign = evaluate(
            &policy,
            &project,
            true,
            "developer",
            &revision,
            &MockRuntime::foreign_controller(),
        );
        assert!(
            foreign
                .blockers
                .iter()
                .any(|b| b == "CONTROLLER_NOT_ANTIGRAVITY")
        );

        let unknown = evaluate(
            &policy,
            &project,
            true,
            "R9_FINAL_AUDITOR",
            &revision,
            &MockRuntime::available(),
        );
        assert_eq!(unknown.decision, "DENY");
        assert!(unknown.blockers.iter().any(|b| b == "ROLE_UNKNOWN"));
        assert!(unknown.blockers.iter().any(|b| b == "ROLE_NOT_AUTHORIZED"));
        Ok(())
    }
}
