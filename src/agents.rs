//! Built-in Coding Agent capability registry (Schema §3.8).
//!
//! Only capabilities that existing routing already depends on are modelled.
//! Statuses are declarations, not probe results: `UNVERIFIED` never satisfies
//! a requirement, and `DECLARED` only permits the model default effort.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Capability {
    Verified,
    Declared,
    Unverified,
}

#[derive(Debug)]
pub(crate) struct Agent {
    pub(crate) cli: &'static str,
    pub(crate) effort_control: Capability,
}

const AGENTS: [Agent; 3] = [
    Agent {
        cli: "agy",
        effort_control: Capability::Declared,
    },
    Agent {
        cli: "opencode",
        effort_control: Capability::Unverified,
    },
    Agent {
        cli: "codex",
        effort_control: Capability::Verified,
    },
];

/// The frozen built-in table, in Schema §3.8 order.
pub(crate) fn all() -> &'static [Agent] {
    &AGENTS
}

/// Looks up an agent by its CLI name.
pub(crate) fn lookup(cli: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|agent| agent.cli == cli)
}

impl Agent {
    /// Explicit non-default effort may only be requested by a `VERIFIED` agent.
    pub(crate) fn allows_explicit_effort(&self) -> bool {
        self.effort_control == Capability::Verified
    }

    /// Capability state for the Schema §3.8 table. `None` means the capability
    /// name is not in the closed vocabulary; an unlisted name can never satisfy
    /// a role minimum.
    pub(crate) fn capability(&self, name: &str) -> Option<Capability> {
        let state = match (self.cli, name) {
            // `worktree_write` is historical routing evidence for the native
            // Agents; the state stays VERIFIED exactly as Schema §3.8 records.
            (_, "model_call" | "read_only" | "worktree_write") => Capability::Verified,
            ("codex", "effort_control") => Capability::Verified,
            ("agy", "effort_control") => Capability::Declared,
            ("opencode", "effort_control") => Capability::Unverified,
            (_, "session_ref" | "tool_permissions") => Capability::Unverified,
            _ => return None,
        };
        Some(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effort_control_statuses_are_frozen() {
        assert_eq!(
            lookup("agy").map(|agent| agent.effort_control),
            Some(Capability::Declared)
        );
        assert_eq!(
            lookup("opencode").map(|agent| agent.effort_control),
            Some(Capability::Unverified)
        );
        assert_eq!(
            lookup("codex").map(|agent| agent.effort_control),
            Some(Capability::Verified)
        );
        assert!(lookup("unknown").is_none());
    }

    #[test]
    fn capability_states_match_the_frozen_table() {
        assert_eq!(
            lookup("codex").and_then(|agent| agent.capability("effort_control")),
            Some(Capability::Verified)
        );
        assert_eq!(
            lookup("agy").and_then(|agent| agent.capability("effort_control")),
            Some(Capability::Declared)
        );
        assert_eq!(
            lookup("opencode").and_then(|agent| agent.capability("effort_control")),
            Some(Capability::Unverified)
        );
        for cli in ["agy", "opencode", "codex"] {
            assert_eq!(
                lookup(cli).and_then(|agent| agent.capability("session_ref")),
                Some(Capability::Unverified)
            );
            assert_eq!(
                lookup(cli).and_then(|agent| agent.capability("tool_permissions")),
                Some(Capability::Unverified)
            );
        }
        assert_eq!(
            lookup("agy").and_then(|agent| agent.capability("telepathy")),
            None
        );
    }

    #[test]
    fn only_verified_agents_allow_explicit_effort() {
        assert!(lookup("codex").is_some_and(Agent::allows_explicit_effort));
        assert!(!lookup("agy").is_some_and(Agent::allows_explicit_effort));
        assert!(!lookup("opencode").is_some_and(Agent::allows_explicit_effort));
    }
}
