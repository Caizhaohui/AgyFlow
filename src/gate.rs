use std::path::PathBuf;

use serde::Serialize;

use crate::{
    contract,
    policy::Policy,
    project::Project,
    runtime_adapter::{
        CompatibilityStatus, ConformanceStatus, ContractStatus, OwnershipStatus, ProjectStatus,
        RuntimeAdapter, SessionStatus,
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
    pub compatibility: CompatibilityStatus,
    pub contract: ContractStatus,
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
    pub negotiated_version: Option<u32>,
    pub missing_capabilities: Vec<&'static str>,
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

fn revision_valid(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn redact(value: Option<String>) -> Option<String> {
    value.map(|_| "[REDACTED]".to_owned())
}

const MAX_CONFORMANCE_ISSUES: usize = 8;
const MAX_CONFORMANCE_ISSUE_LEN: usize = 160;

/// Adapter reports are untrusted input. Keep stable codes usable while
/// bounding what can be echoed into gate JSON.
fn sanitize_issues(issues: &[String]) -> Vec<String> {
    let mut output: Vec<String> = issues
        .iter()
        .take(MAX_CONFORMANCE_ISSUES)
        .map(|issue| {
            let cleaned: String = issue
                .chars()
                .map(|character| {
                    if character.is_control() {
                        ' '
                    } else {
                        character
                    }
                })
                .take(MAX_CONFORMANCE_ISSUE_LEN)
                .collect();
            let cleaned = cleaned.trim();
            if cleaned.is_empty() {
                "UNSPECIFIED_ISSUE".to_owned()
            } else {
                cleaned.to_owned()
            }
        })
        .collect();
    if issues.len() > MAX_CONFORMANCE_ISSUES {
        output.push("TRUNCATED".to_owned());
    }
    output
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
    if revision.is_empty() || project.revision.is_none() {
        add(&mut blockers, "PROJECT_REVISION_UNAVAILABLE");
    }
    let mut revision_out = revision.to_owned();
    if !revision.is_empty() && !revision_valid(revision) {
        add(&mut blockers, "REVISION_INVALID");
        revision_out = "INVALID".to_owned();
    }
    if let Some(local) = project.revision.as_deref()
        && !revision.is_empty()
        && revision != local
    {
        add(&mut blockers, "REVISION_NOT_CURRENT");
    }
    if policy.runtime.binding != "PASS" {
        add(&mut blockers, "RUNTIME_BINDING_FAILED");
    }

    let role = normalize_role(requested_role);
    if role.is_none() {
        add(&mut blockers, "ROLE_UNKNOWN");
    }
    let role_name = role.unwrap_or("UNKNOWN");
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
            if project_status.root.as_ref() != Some(&project.root) {
                add(&mut blockers, "RUNTIME_PROJECT_ROOT_MISMATCH");
            }
            if project_status.observed_revision.as_deref() != Some(revision) {
                add(&mut blockers, "RUNTIME_PROJECT_REVISION_MISMATCH");
            }
        }
        "NOT_REGISTERED" => add(&mut blockers, "RUNTIME_PROJECT_NOT_REGISTERED"),
        "MISMATCH" => add(&mut blockers, "RUNTIME_PROJECT_MISMATCH"),
        _ => add(&mut blockers, "RUNTIME_PROJECT_UNVERIFIED"),
    }

    let ownership = adapter.ownership_status(project, policy.fingerprint.as_deref());
    match ownership.state {
        "HELD" => {
            if ownership.project_id.as_deref() != Some(project.id.as_str()) {
                add(&mut blockers, "RUNTIME_OWNERSHIP_MISMATCH");
            }
            if ownership.controller_cli.as_deref() != Some("agy") {
                add(&mut blockers, "CONTROLLER_NOT_ANTIGRAVITY");
            }
            if !ownership.fencing_token_present {
                add(&mut blockers, "RUNTIME_OWNERSHIP_FENCE_MISSING");
            }
            if ownership.session_ref.as_deref().is_none_or(str::is_empty) {
                add(&mut blockers, "RUNTIME_OWNERSHIP_SESSION_REFERENCE_MISSING");
            }
            if ownership.revision.as_deref() != Some(revision) {
                add(&mut blockers, "RUNTIME_OWNERSHIP_REVISION_MISMATCH");
            }
            if ownership.policy_fingerprint.as_deref() != policy.fingerprint.as_deref() {
                add(&mut blockers, "RUNTIME_OWNERSHIP_POLICY_MISMATCH");
            }
            if ownership.worktree.as_ref() != Some(&project.root) {
                add(&mut blockers, "RUNTIME_OWNERSHIP_WORKTREE_MISMATCH");
            }
            if ownership.lease_id.as_deref().is_none_or(str::is_empty) {
                add(&mut blockers, "RUNTIME_OWNERSHIP_LEASE_MISSING");
            }
            match ownership.heartbeat_age_s {
                Some(age) if age <= 180 => {}
                _ => add(&mut blockers, "RUNTIME_OWNERSHIP_HEARTBEAT_STALE"),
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
            if session.session_ref.as_deref().is_none_or(str::is_empty) {
                add(&mut blockers, "RUNTIME_SESSION_REFERENCE_MISSING");
            }
            if session.worktree.as_ref() != Some(&project.root) {
                add(&mut blockers, "RUNTIME_SESSION_WORKTREE_MISMATCH");
            }
            if session.lease_id.as_deref().is_none_or(str::is_empty) {
                add(&mut blockers, "RUNTIME_SESSION_LEASE_MISSING");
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
    match (&ownership.session_ref, &session.session_ref) {
        (Some(left), Some(right)) if left == right => {}
        (Some(_), Some(_)) => add(&mut blockers, "RUNTIME_OWNERSHIP_SESSION_MISMATCH"),
        _ => {}
    }
    match (&ownership.lease_id, &session.lease_id) {
        (Some(left), Some(right)) if left == right => {}
        (Some(_), Some(_)) => add(&mut blockers, "RUNTIME_OWNERSHIP_LEASE_MISMATCH"),
        _ => {}
    }

    let conformance = adapter.conformance_status(project, policy.fingerprint.as_deref());
    match conformance.state {
        "CONFORMANT" => {
            if conformance.policy_fingerprint.as_deref() != policy.fingerprint.as_deref() {
                add(&mut blockers, "RUNTIME_CONFORMANCE_POLICY_MISMATCH");
            }
            if conformance.project_id.as_deref() != Some(project.id.as_str()) {
                add(&mut blockers, "RUNTIME_CONFORMANCE_PROJECT_MISMATCH");
            }
            if conformance.deployed_runtime_path.as_ref() != policy.runtime.root.as_ref() {
                add(&mut blockers, "RUNTIME_CONFORMANCE_ROOT_MISMATCH");
            }
            if !conformance.issues.is_empty() {
                add(&mut blockers, "RUNTIME_CONFORMANCE_ISSUES_REPORTED");
            }
            let reported_release = conformance
                .runtime_revision
                .as_deref()
                .filter(|value| revision_valid(value));
            let expected_release = policy
                .runtime
                .release_revision
                .as_deref()
                .filter(|value| revision_valid(value));
            match (reported_release, expected_release) {
                (Some(reported), Some(expected)) if reported == expected => {}
                (Some(_), Some(_)) => add(&mut blockers, "RUNTIME_CONFORMANCE_REVISION_MISMATCH"),
                _ => add(&mut blockers, "RUNTIME_CONFORMANCE_REVISION_UNAVAILABLE"),
            }
            let reported_audit = conformance
                .audited_code_revision
                .as_deref()
                .filter(|value| revision_valid(value));
            let expected_audit = policy
                .runtime
                .audited_code_revision
                .as_deref()
                .filter(|value| revision_valid(value));
            match (reported_audit, expected_audit) {
                (Some(reported), Some(expected)) if reported == expected => {}
                (Some(_), Some(_)) => {
                    add(&mut blockers, "RUNTIME_CONFORMANCE_AUDIT_REVISION_MISMATCH")
                }
                _ => add(
                    &mut blockers,
                    "RUNTIME_CONFORMANCE_AUDIT_REVISION_UNAVAILABLE",
                ),
            }
        }
        "DRIFT" => add(&mut blockers, "RUNTIME_CONFORMANCE_DRIFT"),
        _ => add(&mut blockers, "RUNTIME_CONFORMANCE_UNVERIFIED"),
    }

    let compatibility = adapter.compatibility_status();
    match compatibility.state {
        "PASS" => {
            if compatibility.controller_cli.as_deref() != Some("agy") {
                add(&mut blockers, "CONTROLLER_NOT_ANTIGRAVITY");
            }
        }
        "FAIL" => add(&mut blockers, "RUNTIME_COMPATIBILITY_FAILED"),
        _ => add(&mut blockers, "RUNTIME_COMPATIBILITY_UNVERIFIED"),
    }

    let runtime_contract = adapter.contract_status();
    match runtime_contract.state {
        "IMPLEMENTED" => {
            if runtime_contract.negotiated_version != Some(contract::VERSION) {
                add(&mut blockers, "RUNTIME_CONTRACT_VERSION_MISMATCH");
            }
            for capability in &runtime_contract.missing_capabilities {
                add(
                    &mut blockers,
                    match *capability {
                        "project_status" => "RUNTIME_CONTRACT_PROJECT_STATUS_MISSING",
                        "ownership_status" => "RUNTIME_CONTRACT_OWNERSHIP_STATUS_MISSING",
                        "ownership_acquire" => "RUNTIME_CONTRACT_OWNERSHIP_ACQUIRE_MISSING",
                        "ownership_release" => "RUNTIME_CONTRACT_OWNERSHIP_RELEASE_MISSING",
                        "session_verify" => "RUNTIME_CONTRACT_SESSION_VERIFY_MISSING",
                        "session_bind" => "RUNTIME_CONTRACT_SESSION_BIND_MISSING",
                        "conformance_report" => "RUNTIME_CONTRACT_CONFORMANCE_MISSING",
                        _ => "RUNTIME_CONTRACT_CAPABILITY_MISSING",
                    },
                );
            }
        }
        "UNSUPPORTED" => add(&mut blockers, "RUNTIME_CONTRACT_UNSUPPORTED"),
        _ => add(&mut blockers, "RUNTIME_CONTRACT_UNIMPLEMENTED"),
    }

    let mut ownership_out = ownership.clone();
    ownership_out.session_ref = redact(ownership_out.session_ref);
    let mut session_out = session.clone();
    session_out.session_ref = redact(session_out.session_ref);
    let mut conformance_out = conformance.clone();
    conformance_out.issues = sanitize_issues(&conformance.issues);

    let document = contract::document();
    GateDecision {
        schema: "agy-collab.gate",
        version: VERSION,
        decision: if blockers.is_empty() { "ALLOW" } else { "DENY" },
        role: role_name.to_owned(),
        revision: revision_out,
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
            compatibility,
            contract: runtime_contract.clone(),
            project: project_status,
            ownership: ownership_out,
            session: session_out,
            conformance: conformance_out,
        },
        contract: ContractSummary {
            schema: document.schema,
            version: document.version,
            status: runtime_contract.state,
            negotiated_version: runtime_contract.negotiated_version,
            missing_capabilities: runtime_contract.missing_capabilities,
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
            source: "AUTHORITATIVE",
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
                root: Some(PathBuf::from("/tmp/runtime")),
                release_revision: Some("b".repeat(40)),
                audited_code_revision: Some("c".repeat(40)),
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
        assert!(decision.runtime.ownership.fencing_token_present);
        assert_eq!(
            decision.runtime.ownership.session_ref.as_deref(),
            Some("[REDACTED]")
        );
        assert_eq!(
            decision.runtime.session.session_ref.as_deref(),
            Some("[REDACTED]")
        );
        assert_eq!(decision.runtime.contract.state, "IMPLEMENTED");
        assert_eq!(decision.runtime.contract.negotiated_version, Some(1));
        assert_eq!(decision.runtime.compatibility.state, "PASS");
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
            "RUNTIME_COMPATIBILITY_UNVERIFIED",
            "RUNTIME_CONTRACT_UNIMPLEMENTED",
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
        assert_eq!(unknown.role, "UNKNOWN");
        Ok(())
    }

    #[test]
    fn runtime_inconsistencies_are_blocked() -> Result<(), Box<dyn std::error::Error>> {
        let policy = policy();
        let project = project();
        let revision = project.revision.clone().ok_or("revision")?;
        for (mock, expected) in [
            (
                MockRuntime::not_registered(),
                "RUNTIME_PROJECT_NOT_REGISTERED",
            ),
            (MockRuntime::not_held(), "RUNTIME_OWNERSHIP_NOT_HELD"),
            (
                MockRuntime::stale_heartbeat(),
                "RUNTIME_OWNERSHIP_HEARTBEAT_STALE",
            ),
            (
                MockRuntime::missing_fence(),
                "RUNTIME_OWNERSHIP_FENCE_MISSING",
            ),
            (
                MockRuntime::session_mismatch(),
                "RUNTIME_OWNERSHIP_SESSION_MISMATCH",
            ),
            (
                MockRuntime::lease_mismatch(),
                "RUNTIME_OWNERSHIP_LEASE_MISMATCH",
            ),
            (
                MockRuntime::worktree_mismatch(),
                "RUNTIME_OWNERSHIP_WORKTREE_MISMATCH",
            ),
            (
                MockRuntime::session_worktree_mismatch(),
                "RUNTIME_SESSION_WORKTREE_MISMATCH",
            ),
            (
                MockRuntime::missing_ownership_session_ref(),
                "RUNTIME_OWNERSHIP_SESSION_REFERENCE_MISSING",
            ),
            (
                MockRuntime::ownership_revision_mismatch(),
                "RUNTIME_OWNERSHIP_REVISION_MISMATCH",
            ),
            (
                MockRuntime::ownership_policy_mismatch(),
                "RUNTIME_OWNERSHIP_POLICY_MISMATCH",
            ),
            (
                MockRuntime::conformance_fingerprint_mismatch(),
                "RUNTIME_CONFORMANCE_POLICY_MISMATCH",
            ),
            (
                MockRuntime::conformance_revision_mismatch(),
                "RUNTIME_CONFORMANCE_REVISION_MISMATCH",
            ),
            (
                MockRuntime::conformance_audit_revision_mismatch(),
                "RUNTIME_CONFORMANCE_AUDIT_REVISION_MISMATCH",
            ),
            (
                MockRuntime::conformance_audit_revision_missing(),
                "RUNTIME_CONFORMANCE_AUDIT_REVISION_UNAVAILABLE",
            ),
            (
                MockRuntime::conformance_issues_reported(),
                "RUNTIME_CONFORMANCE_ISSUES_REPORTED",
            ),
            (
                MockRuntime::conformance_root_mismatch(),
                "RUNTIME_CONFORMANCE_ROOT_MISMATCH",
            ),
            (
                MockRuntime::compatibility_unverified(),
                "RUNTIME_COMPATIBILITY_UNVERIFIED",
            ),
            (
                MockRuntime::contract_unimplemented(),
                "RUNTIME_CONTRACT_UNIMPLEMENTED",
            ),
        ] {
            let decision = evaluate(&policy, &project, true, "developer", &revision, &mock);
            assert_eq!(decision.decision, "DENY");
            assert!(
                decision.blockers.iter().any(|blocker| blocker == expected),
                "missing {expected}: {:?}",
                decision.blockers
            );
        }
        Ok(())
    }

    #[test]
    fn conformant_issue_reports_are_the_only_issue_blocker()
    -> Result<(), Box<dyn std::error::Error>> {
        let policy = policy();
        let project = project();
        let revision = project.revision.clone().ok_or("revision")?;

        let issues = evaluate(
            &policy,
            &project,
            true,
            "developer",
            &revision,
            &MockRuntime::conformance_issues_reported(),
        );
        assert_eq!(issues.decision, "DENY");
        assert_eq!(issues.blockers, ["RUNTIME_CONFORMANCE_ISSUES_REPORTED"]);
        assert_eq!(issues.runtime.conformance.issues, ["MOCK_ROUTE_DRIFT"]);

        let drift = evaluate(
            &policy,
            &project,
            true,
            "developer",
            &revision,
            &MockRuntime::drift(),
        );
        assert_eq!(drift.decision, "DENY");
        assert_eq!(drift.blockers, ["RUNTIME_CONFORMANCE_DRIFT"]);
        Ok(())
    }

    #[test]
    fn conformance_issues_are_bounded_and_sanitized() {
        let long = "x".repeat(MAX_CONFORMANCE_ISSUE_LEN + 40);
        let mut reported = vec!["bad\nissue\u{7f}".to_owned(), "  ".to_owned(), long];
        reported.extend((0..MAX_CONFORMANCE_ISSUES).map(|index| format!("ISSUE_{index}")));

        let sanitized = sanitize_issues(&reported);
        assert_eq!(sanitized.len(), MAX_CONFORMANCE_ISSUES + 1);
        assert_eq!(sanitized[0], "bad issue");
        assert_eq!(sanitized[1], "UNSPECIFIED_ISSUE");
        assert_eq!(sanitized[2].chars().count(), MAX_CONFORMANCE_ISSUE_LEN);
        assert_eq!(sanitized.last().map(String::as_str), Some("TRUNCATED"));
        assert!(sanitized.iter().all(|issue| !issue.contains('\n')));
    }

    #[test]
    fn invalid_or_foreign_revisions_are_blocked() -> Result<(), Box<dyn std::error::Error>> {
        let policy = policy();
        let project = project();
        let invalid = evaluate(
            &policy,
            &project,
            true,
            "developer",
            "not-a-revision",
            &MockRuntime::available(),
        );
        assert_eq!(invalid.decision, "DENY");
        assert!(invalid.blockers.iter().any(|b| b == "REVISION_INVALID"));
        assert_eq!(invalid.revision, "INVALID");

        let other = "0".repeat(40);
        let not_current = evaluate(
            &policy,
            &project,
            true,
            "developer",
            &other,
            &MockRuntime::available(),
        );
        assert_eq!(not_current.decision, "DENY");
        assert!(
            not_current
                .blockers
                .iter()
                .any(|b| b == "REVISION_NOT_CURRENT")
        );
        Ok(())
    }
}
