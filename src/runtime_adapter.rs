use std::path::PathBuf;

use serde::Serialize;

use crate::project::Project;

#[derive(Serialize, Clone, Debug)]
pub struct ProjectStatus {
    pub state: &'static str,
    pub project_id: Option<String>,
    #[serde(serialize_with = "crate::project::serialize_optional_path")]
    pub root: Option<PathBuf>,
    pub observed_revision: Option<String>,
    pub tasks_total: u64,
    pub tasks_active: u64,
    pub reason: &'static str,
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
    pub reason: &'static str,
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
    pub reason: &'static str,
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
    pub reason: &'static str,
}

#[derive(Serialize, Clone, Debug)]
pub struct CompatibilityStatus {
    pub state: &'static str,
    pub controller_cli: Option<String>,
    pub reason: &'static str,
}

#[derive(Serialize, Clone, Debug)]
pub struct ContractStatus {
    pub state: &'static str,
    pub negotiated_version: Option<u32>,
    pub missing_capabilities: Vec<&'static str>,
    pub reason: &'static str,
}

pub trait RuntimeAdapter {
    fn project_status(&self, project: &Project) -> ProjectStatus;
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

/// Default adapter for the deployed Runtime. The required project-scoped,
/// side-effect-free interface does not exist yet, so every capability fails
/// closed instead of opening the Runtime database or guessing state.
pub struct UnavailableRuntime;

impl RuntimeAdapter for UnavailableRuntime {
    fn project_status(&self, _project: &Project) -> ProjectStatus {
        ProjectStatus {
            state: "UNVERIFIED",
            project_id: None,
            root: None,
            observed_revision: None,
            tasks_total: 0,
            tasks_active: 0,
            reason: "PROJECT_SCOPED_READ_ONLY_CONTRACT_MISSING",
        }
    }

    fn ownership_status(
        &self,
        _project: &Project,
        _policy_fingerprint: Option<&str>,
    ) -> OwnershipStatus {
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
            reason: "PROJECT_SCOPED_OWNERSHIP_CONTRACT_MISSING",
        }
    }

    fn session_status(
        &self,
        _project: &Project,
        _policy_fingerprint: Option<&str>,
    ) -> SessionStatus {
        SessionStatus {
            state: "UNVERIFIED",
            project_id: None,
            worktree: None,
            session_ref: None,
            lease_id: None,
            revision: None,
            policy_fingerprint: None,
            reason: "SESSION_BINDING_CONTRACT_MISSING",
        }
    }

    fn conformance_status(
        &self,
        _project: &Project,
        _policy_fingerprint: Option<&str>,
    ) -> ConformanceStatus {
        ConformanceStatus {
            state: "UNVERIFIED",
            project_id: None,
            deployed_runtime_path: None,
            runtime_revision: None,
            audited_code_revision: None,
            policy_fingerprint: None,
            issues: Vec::new(),
            reason: "RUNTIME_CONFORMANCE_CONTRACT_MISSING",
        }
    }

    fn compatibility_status(&self) -> CompatibilityStatus {
        CompatibilityStatus {
            state: "UNVERIFIED",
            controller_cli: None,
            reason: "CONTROLLER_COMPATIBILITY_UNNEGOTIATED",
        }
    }

    fn contract_status(&self) -> ContractStatus {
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
            reason: "RUNTIME_CONTRACT_ENDPOINT_UNAVAILABLE",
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
    fn project_status(&self, project: &Project) -> ProjectStatus {
        if self.project_registered {
            ProjectStatus {
                state: "AVAILABLE",
                project_id: Some(project.id.clone()),
                root: Some(project.root.clone()),
                observed_revision: project.revision.clone(),
                tasks_total: 1,
                tasks_active: 0,
                reason: "MOCK_REGISTERED",
            }
        } else {
            ProjectStatus {
                state: "NOT_REGISTERED",
                project_id: None,
                root: None,
                observed_revision: None,
                tasks_total: 0,
                tasks_active: 0,
                reason: "MOCK_NOT_REGISTERED",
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
                reason: "MOCK_HELD",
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
                reason: "MOCK_NOT_HELD",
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
                "MOCK_BOUND"
            } else {
                "MOCK_REVISION_MISMATCH"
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
            reason: "MOCK_CONFORMANCE",
        }
    }

    fn compatibility_status(&self) -> CompatibilityStatus {
        CompatibilityStatus {
            state: self.compatibility,
            controller_cli: Some(self.controller_cli.to_owned()),
            reason: if self.compatibility == "PASS" {
                "MOCK_COMPATIBILITY_NEGOTIATED"
            } else {
                "MOCK_COMPATIBILITY_UNNEGOTIATED"
            },
        }
    }

    fn contract_status(&self) -> ContractStatus {
        if self.contract_implemented {
            ContractStatus {
                state: "IMPLEMENTED",
                negotiated_version: Some(crate::contract::VERSION),
                missing_capabilities: Vec::new(),
                reason: "MOCK_CONTRACT_NEGOTIATED",
            }
        } else {
            ContractStatus {
                state: "UNIMPLEMENTED",
                negotiated_version: None,
                missing_capabilities: vec!["conformance_report"],
                reason: "MOCK_CONTRACT_UNNEGOTIATED",
            }
        }
    }
}
