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

/// Looks up an agent by its CLI name.
pub(crate) fn lookup(cli: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|agent| agent.cli == cli)
}

impl Agent {
    /// Explicit non-default effort may only be requested by a `VERIFIED` agent.
    pub(crate) fn allows_explicit_effort(&self) -> bool {
        self.effort_control == Capability::Verified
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
    fn only_verified_agents_allow_explicit_effort() {
        assert!(lookup("codex").is_some_and(Agent::allows_explicit_effort));
        assert!(!lookup("agy").is_some_and(Agent::allows_explicit_effort));
        assert!(!lookup("opencode").is_some_and(Agent::allows_explicit_effort));
    }
}
