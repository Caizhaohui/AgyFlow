use std::collections::BTreeMap;

use serde::Serialize;

pub const VERSION: u32 = 1;

#[derive(Serialize)]
pub struct Capability {
    pub state: &'static str,
    pub read_only: bool,
    pub atomic: bool,
    pub mutates_runtime: bool,
    pub purpose: &'static str,
}

#[derive(Serialize)]
pub struct Contract {
    pub schema: &'static str,
    pub version: u32,
    pub status: &'static str,
    pub policy_document_version: &'static str,
    pub capabilities: BTreeMap<&'static str, Capability>,
    pub common_request_fields: Vec<&'static str>,
    pub capability_request_fields: BTreeMap<&'static str, Vec<&'static str>>,
    pub capability_response_fields: BTreeMap<&'static str, Vec<&'static str>>,
    pub response_states: BTreeMap<&'static str, Vec<&'static str>>,
    pub guarantees: Vec<&'static str>,
    pub error_codes: Vec<&'static str>,
    pub proposed_commands: Vec<&'static str>,
}

pub fn document() -> Contract {
    Contract {
        schema: "agy-collab.runtime-contract",
        version: VERSION,
        status: "UNIMPLEMENTED",
        policy_document_version: "4.2",
        capabilities: BTreeMap::from([
            (
                "project_status",
                Capability {
                    state: "MISSING",
                    read_only: true,
                    atomic: false,
                    mutates_runtime: false,
                    purpose: "Project-scoped task, dispatch, quota and worker summary with no migration, log write, lock ownership change, or WAL mutation.",
                },
            ),
            (
                "ownership_status",
                Capability {
                    state: "MISSING",
                    read_only: true,
                    atomic: false,
                    mutates_runtime: false,
                    purpose: "Read-only project-scoped Controller lease summary: holder, revision, policy fingerprint, fencing token presence, and heartbeat age.",
                },
            ),
            (
                "ownership_acquire",
                Capability {
                    state: "MISSING",
                    read_only: false,
                    atomic: true,
                    mutates_runtime: true,
                    purpose: "Atomically grant a project-scoped Controller lease with a fencing token and an explicit policy fingerprint.",
                },
            ),
            (
                "ownership_release",
                Capability {
                    state: "MISSING",
                    read_only: false,
                    atomic: true,
                    mutates_runtime: true,
                    purpose: "Release only the lease identified by its fencing token; reject stale or foreign holders.",
                },
            ),
            (
                "session_verify",
                Capability {
                    state: "MISSING",
                    read_only: true,
                    atomic: false,
                    mutates_runtime: false,
                    purpose: "Verify that an existing Antigravity native session reference is bound to project, worktree, Git revision, policy fingerprint and the active Controller lease.",
                },
            ),
            (
                "session_bind",
                Capability {
                    state: "MISSING",
                    read_only: false,
                    atomic: true,
                    mutates_runtime: true,
                    purpose: "Create or replace a binding between an Antigravity native session reference and project, worktree, revision, policy fingerprint and Controller lease.",
                },
            ),
            (
                "conformance_report",
                Capability {
                    state: "MISSING",
                    read_only: true,
                    atomic: false,
                    mutates_runtime: false,
                    purpose: "Report whether the deployed Runtime routes, model registry and lease labels match the active policy fingerprint.",
                },
            ),
        ]),
        common_request_fields: vec!["schema", "version", "project_id"],
        capability_request_fields: BTreeMap::from([
            (
                "project_status",
                vec!["root", "worktree", "revision", "policy_fingerprint"],
            ),
            (
                "ownership_status",
                vec!["worktree", "revision", "policy_fingerprint"],
            ),
            (
                "ownership_acquire",
                vec!["root", "worktree", "revision", "policy_fingerprint"],
            ),
            ("ownership_release", vec!["fencing_token"]),
            (
                "session_verify",
                vec!["worktree", "revision", "policy_fingerprint"],
            ),
            (
                "session_bind",
                vec![
                    "worktree",
                    "revision",
                    "policy_fingerprint",
                    "session_ref",
                    "fencing_token",
                ],
            ),
            ("conformance_report", vec!["policy_fingerprint"]),
        ]),
        capability_response_fields: BTreeMap::from([
            (
                "project_status",
                vec![
                    "state",
                    "reason_code",
                    "project_id",
                    "root",
                    "observed_revision",
                    "policy_fingerprint",
                    "tasks_total",
                    "tasks_active",
                ],
            ),
            (
                "ownership_status",
                vec![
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
                ],
            ),
            (
                "ownership_acquire",
                vec![
                    "state",
                    "reason_code",
                    "project_id",
                    "policy_fingerprint",
                    "fencing_token",
                    "lease_id",
                    "expires_at",
                    "session_ref_present",
                ],
            ),
            (
                "ownership_release",
                vec![
                    "state",
                    "reason_code",
                    "project_id",
                    "policy_fingerprint",
                    "released",
                ],
            ),
            (
                "session_verify",
                vec![
                    "state",
                    "reason_code",
                    "project_id",
                    "worktree",
                    "session_ref",
                    "lease_id",
                    "observed_revision",
                    "policy_fingerprint",
                ],
            ),
            (
                "session_bind",
                vec![
                    "state",
                    "reason_code",
                    "project_id",
                    "worktree",
                    "session_ref",
                    "lease_id",
                    "observed_revision",
                    "policy_fingerprint",
                ],
            ),
            (
                "conformance_report",
                vec![
                    "state",
                    "reason_code",
                    "project_id",
                    "deployed_runtime_path",
                    "runtime_revision",
                    "audited_code_revision",
                    "policy_fingerprint",
                    "issues",
                ],
            ),
        ]),
        response_states: BTreeMap::from([
            (
                "project_status",
                vec!["AVAILABLE", "NOT_REGISTERED", "MISMATCH", "UNVERIFIED"],
            ),
            (
                "ownership",
                vec!["HELD", "NOT_HELD", "STALE", "MISMATCH", "UNVERIFIED"],
            ),
            (
                "session",
                vec!["BOUND", "NOT_BOUND", "REVISION_MISMATCH", "UNVERIFIED"],
            ),
            ("conformance", vec!["CONFORMANT", "DRIFT", "UNVERIFIED"]),
        ]),
        guarantees: vec![
            "project_status performs no schema migration",
            "project_status performs no log or event write",
            "project_status acquires no Controller lock and changes no lease ownership",
            "project_status never starts a Worker or a model call",
            "ownership_status is read-only and never mutates the lease",
            "session_verify is read-only and never creates a binding",
            "ownership handoff is atomic and fenced by token",
            "stale holders are rejected rather than fenced implicitly",
            "every response is project-scoped and bound to a policy fingerprint",
            "conformance_report reports CONFORMANT only when issues is empty",
            "unknown or unverified state fails closed",
        ],
        error_codes: vec![
            "PROJECT_NOT_REGISTERED",
            "PROJECT_MISMATCH",
            "OWNERSHIP_NOT_HELD",
            "OWNERSHIP_STALE",
            "OWNERSHIP_MISMATCH",
            "SESSION_NOT_BOUND",
            "REVISION_MISMATCH",
            "POLICY_FINGERPRINT_MISMATCH",
            "CONFORMANCE_UNVERIFIED",
            "CONFORMANCE_DRIFT",
            "UNSUPPORTED",
        ],
        proposed_commands: vec![
            "oma-runtime contract project-status --project-id <id> --root <path> --worktree <path> --revision <rev> --policy-fingerprint <fp> --json",
            "oma-runtime contract ownership-status --project-id <id> --worktree <path> --revision <rev> --policy-fingerprint <fp> --json",
            "oma-runtime contract ownership-acquire --project-id <id> --root <path> --worktree <path> --revision <rev> --policy-fingerprint <fp> --json",
            "oma-runtime contract ownership-release --project-id <id> --fencing-token <token> --policy-fingerprint <fp> --json",
            "oma-runtime contract session-verify --project-id <id> --worktree <path> --revision <rev> --policy-fingerprint <fp> --json",
            "oma-runtime contract session-bind --project-id <id> --worktree <path> --revision <rev> --policy-fingerprint <fp> --session-ref <ref> --fencing-token <token> --json",
            "oma-runtime contract conformance --project-id <id> --policy-fingerprint <fp> --json",
        ],
    }
}
