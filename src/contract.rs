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
    pub required_request_fields: Vec<&'static str>,
    pub required_response_fields: Vec<&'static str>,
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
                "session_binding",
                Capability {
                    state: "MISSING",
                    read_only: true,
                    atomic: true,
                    mutates_runtime: false,
                    purpose: "Bind an Antigravity native session reference to project, worktree, Git revision, policy fingerprint and Controller lease.",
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
        required_request_fields: vec![
            "schema",
            "version",
            "project_id",
            "root",
            "worktree",
            "revision",
            "policy_fingerprint",
        ],
        required_response_fields: vec![
            "state",
            "reason_code",
            "project_id",
            "observed_revision",
            "policy_fingerprint",
            "fencing_token",
            "heartbeat_at",
        ],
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
            "ownership handoff is atomic and fenced by token",
            "stale holders are rejected rather than fenced implicitly",
            "every response is project-scoped and bound to a policy fingerprint",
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
            "oma-runtime contract project-status --project-id <id> --root <path> --json",
            "oma-runtime contract ownership-acquire --project-id <id> --revision <rev> --policy-fingerprint <fp> --json",
            "oma-runtime contract ownership-release --fencing-token <token> --json",
            "oma-runtime contract session-bind --project-id <id> --revision <rev> --policy-fingerprint <fp> --json",
            "oma-runtime contract conformance --policy-fingerprint <fp> --json",
        ],
    }
}
