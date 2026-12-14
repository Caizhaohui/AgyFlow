//! Embedded V4.2 constraint set: the machine-readable form of M1–M10.
//!
//! The document is compiled in and cannot be overridden by any user file.
//! `FROZEN_FINGERPRINT` binds the exact bytes: editing the document requires
//! updating the digest in the same reviewed change.

use serde::Deserialize;
use sha2::{Digest, Sha256};

const DOC: &str = include_str!("../constraints/v4.2-constraints.toml");

/// `sha256("agyflow/constraints/v1\0" || u64be(len(DOC)) || DOC)`.
///
/// The length frame keeps concatenated-document ambiguity out of the digest;
/// the domain prefix keeps it separate from policy and profile fingerprints.
const FROZEN_FINGERPRINT: &str = "948fcf23937a1dfd0bc006e9c7d087076be06b38f4d8ffa572c6ce3976d5ea13";

const SCHEMA: &str = "agyflow.constraints";
const VERSION: u32 = 1;
const POLICY_DOCUMENT_VERSION: &str = "4.2";
const FRAMING_DOMAIN: &[u8] = b"agyflow/constraints/v1\0";
const EXCLUDED_PROVIDER_SOURCE: &str = "MODEL_REGISTRY.excluded_providers";
const CONTROLLER_SLOT: &str = "R0_CONTROLLER";
const ARCHITECT_SLOT: &str = "R2_ARCHITECT";
const DEVELOPER_SLOTS: [&str; 2] = ["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"];
const REVIEWER_SLOT: &str = "R8_INDEPENDENT_REVIEWER";
const SCIENTIST_SLOT: &str = "R7_SCIENTIFIC_ANALYST";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConstraintError {
    #[error("bundled V4.2 constraint set is not valid TOML")]
    Parse,
    #[error("unsupported constraint set schema or version")]
    Schema,
    #[error("bundled V4.2 constraint set is internally inconsistent")]
    Invalid,
    #[error("bundled V4.2 constraint set digest differs from the reviewed value")]
    DigestMismatch,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Constraints {
    schema: String,
    version: u32,
    policy_document_version: String,
    controller: Controller,
    architect: Architect,
    developer: Developer,
    reviewer: Reviewer,
    scientist: Scientist,
    limits: Limits,
    excluded_providers: ExcludedProviders,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Controller {
    role: String,
    agent: String,
    fallbacks: usize,
    effort: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Architect {
    role: String,
    effort: String,
    fallbacks: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Developer {
    roles: Vec<String>,
    fallbacks: usize,
    fallback_models: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reviewer {
    role: String,
    agent: String,
    fallback_agent: String,
    effort: String,
    fallbacks: usize,
    fallback_model: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scientist {
    role: String,
    effort: String,
    fallbacks: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Limits {
    timeout_s: [u32; 2],
    max_attempts: [u32; 2],
    max_repair_rounds: [u32; 2],
    concurrency: [u32; 2],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExcludedProviders {
    source: String,
    require_non_empty: bool,
    forbid_additional: bool,
}

impl Constraints {
    /// Effort mandated for an authorized role slot, if the slot has one.
    pub(crate) fn role_effort(&self, slot: &str) -> Option<&str> {
        match slot {
            "R0_CONTROLLER" => Some(self.controller.effort.as_str()),
            "R2_ARCHITECT" => Some(self.architect.effort.as_str()),
            "R7_SCIENTIFIC_ANALYST" => Some(self.scientist.effort.as_str()),
            "R8_INDEPENDENT_REVIEWER" => Some(self.reviewer.effort.as_str()),
            _ => None,
        }
    }

    /// CLI that the exclusive controller must use.
    pub(crate) fn controller_agent(&self) -> &str {
        &self.controller.agent
    }

    /// Registry keys of the ordered developer fallback chain.
    pub(crate) fn developer_fallback_models(&self) -> &[String] {
        &self.developer.fallback_models
    }

    /// Registry key of the independent reviewer fallback.
    pub(crate) fn reviewer_fallback_model(&self) -> &str {
        &self.reviewer.fallback_model
    }

    /// Agent the independent reviewer must use.
    pub(crate) fn reviewer_agent(&self) -> &str {
        &self.reviewer.agent
    }

    /// Agent the independent reviewer fallback must use; M3 requires non-codex.
    pub(crate) fn reviewer_fallback_agent(&self) -> &str {
        &self.reviewer.fallback_agent
    }

    /// Whether the authoritative registry must declare a non-empty exclusion list.
    /// `check` requires this flag to be `true`, so it is a declared invariant
    /// rather than a switch: the gate still reads it so the requirement lives in
    /// one place.
    pub(crate) fn exclusions_must_be_non_empty(&self) -> bool {
        self.excluded_providers.require_non_empty
    }

    /// Authorized slots in the Profile document order (R0, R2, R3, R4, R7, R8).
    /// `None` means the developer slots are not the expected pair; the parser
    /// treats that as a divergence and fails closed instead of indexing.
    pub(crate) fn slot_names(&self) -> Option<[&str; 6]> {
        Some([
            self.controller.role.as_str(),
            self.architect.role.as_str(),
            self.developer.roles.first()?.as_str(),
            self.developer.roles.get(1)?.as_str(),
            self.scientist.role.as_str(),
            self.reviewer.role.as_str(),
        ])
    }

    /// Declared ranges for execution parameters, in `[limits]` order:
    /// `timeout_s`, `max_attempts`, `max_repair_rounds`, `concurrency`.
    pub(crate) fn limit_bounds(&self) -> [[u32; 2]; 4] {
        [
            self.limits.timeout_s,
            self.limits.max_attempts,
            self.limits.max_repair_rounds,
            self.limits.concurrency,
        ]
    }

    /// Declared execution-parameter defaults: the upper bound of each range,
    /// except concurrency, whose single legal value is also its default.
    /// Deriving them here keeps the numbers out of the resolver.
    pub(crate) fn limit_defaults(&self) -> [u32; 4] {
        [
            self.limits.timeout_s[1],
            self.limits.max_attempts[1],
            self.limits.max_repair_rounds[1],
            self.limits.concurrency[0],
        ]
    }

    /// Exact number of fallback entries required for an authorized role slot.
    pub(crate) fn fallback_count(&self, slot: &str) -> Option<usize> {
        match slot {
            "R0_CONTROLLER" => Some(self.controller.fallbacks),
            "R2_ARCHITECT" => Some(self.architect.fallbacks),
            "R3_PRIMARY_DEVELOPER" | "R4_SECONDARY_DEVELOPER" => Some(self.developer.fallbacks),
            "R7_SCIENTIFIC_ANALYST" => Some(self.scientist.fallbacks),
            "R8_INDEPENDENT_REVIEWER" => Some(self.reviewer.fallbacks),
            _ => None,
        }
    }

    fn check(&self) -> Result<(), ConstraintError> {
        let developer_slots: Vec<&str> = self.developer.roles.iter().map(String::as_str).collect();
        if self.controller.role != CONTROLLER_SLOT
            || self.architect.role != ARCHITECT_SLOT
            || self.reviewer.role != REVIEWER_SLOT
            || self.scientist.role != SCIENTIST_SLOT
            || developer_slots != DEVELOPER_SLOTS
        {
            return Err(ConstraintError::Invalid);
        }
        if self.controller.agent.is_empty() || self.controller.agent.len() > 32 {
            return Err(ConstraintError::Invalid);
        }
        for effort in [
            self.controller.effort.as_str(),
            self.architect.effort.as_str(),
            self.reviewer.effort.as_str(),
            self.scientist.effort.as_str(),
        ] {
            if effort.is_empty() || effort.len() > 16 {
                return Err(ConstraintError::Invalid);
            }
        }
        if self.controller.fallbacks != 0
            || self.architect.fallbacks != 0
            || self.scientist.fallbacks != 0
        {
            return Err(ConstraintError::Invalid);
        }
        if self.developer.fallbacks != self.developer.fallback_models.len() {
            return Err(ConstraintError::Invalid);
        }
        let mut fallback_keys = std::collections::BTreeSet::new();
        if self
            .developer
            .fallback_models
            .iter()
            .any(|key| !key_ok(key) || !fallback_keys.insert(key))
        {
            return Err(ConstraintError::Invalid);
        }
        if self.reviewer.fallbacks != 1 || !key_ok(&self.reviewer.fallback_model) {
            return Err(ConstraintError::Invalid);
        }
        if !agent_ok(&self.reviewer.agent)
            || !agent_ok(&self.reviewer.fallback_agent)
            || self.reviewer.agent == self.reviewer.fallback_agent
        {
            return Err(ConstraintError::Invalid);
        }
        if !range_ok(self.limits.timeout_s, 1)
            || !range_ok(self.limits.max_attempts, 1)
            || !range_ok(self.limits.max_repair_rounds, 0)
            || !range_ok(self.limits.concurrency, 1)
        {
            return Err(ConstraintError::Invalid);
        }
        if self.excluded_providers.source != EXCLUDED_PROVIDER_SOURCE
            || !self.excluded_providers.require_non_empty
            || !self.excluded_providers.forbid_additional
        {
            return Err(ConstraintError::Invalid);
        }
        Ok(())
    }
}

/// Loads and verifies the embedded constraint set.
/// Frozen digest of the embedded document, for `effective.constraints.fingerprint`.
pub(crate) const fn fingerprint() -> &'static str {
    FROZEN_FINGERPRINT
}

/// Frozen schema version of the embedded document.
pub(crate) const fn version() -> u32 {
    VERSION
}

pub(crate) fn load() -> Result<Constraints, ConstraintError> {
    parse(DOC)
}

/// A verified constraint set with a truncated developer slot pair, so the
/// parser's divergence guard can be exercised without touching the frozen
/// document or its digest.
#[cfg(test)]
pub(crate) fn divergent_for_test() -> Constraints {
    let mut constraints = load().expect("embedded constraints must load");
    constraints.developer.roles.truncate(1);
    constraints
}

fn parse(doc: &str) -> Result<Constraints, ConstraintError> {
    let parsed: Constraints = toml::from_str(doc).map_err(|_| ConstraintError::Parse)?;
    verify(&parsed)?;
    if fingerprint_of(doc) != FROZEN_FINGERPRINT {
        return Err(ConstraintError::DigestMismatch);
    }
    Ok(parsed)
}

fn verify(parsed: &Constraints) -> Result<(), ConstraintError> {
    if parsed.schema != SCHEMA
        || parsed.version != VERSION
        || parsed.policy_document_version != POLICY_DOCUMENT_VERSION
    {
        return Err(ConstraintError::Schema);
    }
    parsed.check()
}

fn fingerprint_of(doc: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(FRAMING_DOMAIN);
    digest.update((doc.len() as u64).to_be_bytes());
    digest.update(doc.as_bytes());
    format!("{:x}", digest.finalize())
}

fn agent_ok(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn key_ok(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn range_ok(range: [u32; 2], minimum: u32) -> bool {
    range[0] >= minimum && range[0] <= range[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(doc: &str) -> Result<Constraints, ConstraintError> {
        parse(doc)
    }

    fn loaded() -> Constraints {
        match load() {
            Ok(constraints) => constraints,
            Err(error) => panic!("embedded constraint set must load: {error}"),
        }
    }

    #[test]
    fn embedded_constraints_pin_m1_m2_m4_m6_m8() {
        let constraints = loaded();
        assert_eq!(constraints.controller.agent, "agy");
        assert_eq!(constraints.controller.role, "R0_CONTROLLER");
        assert_eq!(constraints.architect.role, "R2_ARCHITECT");
        assert_eq!(
            constraints.developer.roles,
            [
                "R3_PRIMARY_DEVELOPER".to_string(),
                "R4_SECONDARY_DEVELOPER".to_string()
            ]
        );
        assert_eq!(constraints.reviewer.role, "R8_INDEPENDENT_REVIEWER");
        assert_eq!(constraints.scientist.role, "R7_SCIENTIFIC_ANALYST");
        assert_eq!(constraints.role_effort("R0_CONTROLLER"), Some("medium"));
        assert_eq!(constraints.role_effort("R2_ARCHITECT"), Some("high"));
        assert_eq!(
            constraints.role_effort("R7_SCIENTIFIC_ANALYST"),
            Some("high")
        );
        assert_eq!(
            constraints.role_effort("R8_INDEPENDENT_REVIEWER"),
            Some("high")
        );
        assert_eq!(constraints.role_effort("R3_PRIMARY_DEVELOPER"), None);
        assert_eq!(constraints.fallback_count("R0_CONTROLLER"), Some(0));
        assert_eq!(constraints.fallback_count("R2_ARCHITECT"), Some(0));
        assert_eq!(constraints.fallback_count("R3_PRIMARY_DEVELOPER"), Some(2));
        assert_eq!(
            constraints.fallback_count("R4_SECONDARY_DEVELOPER"),
            Some(2)
        );
        assert_eq!(
            constraints.fallback_count("R8_INDEPENDENT_REVIEWER"),
            Some(1)
        );
        assert_eq!(
            constraints.developer.fallback_models,
            [
                "opencode_gemini_4_hydrogen".to_string(),
                "opencode_deepseek_flash".to_string()
            ]
        );
        assert_eq!(constraints.reviewer.fallback_model, "agy_gemini_neon_high");
        assert_eq!(constraints.reviewer_agent(), "codex");
        assert_eq!(constraints.reviewer_fallback_agent(), "agy");
        // Both hold by construction in `check`; the assertions pin the literals.
        assert_ne!(
            constraints.reviewer_agent(),
            constraints.reviewer_fallback_agent()
        );
        assert!(constraints.exclusions_must_be_non_empty());
        assert_eq!(constraints.limits.timeout_s, [60, 1800]);
        assert_eq!(constraints.limits.max_attempts, [1, 4]);
        assert_eq!(constraints.limits.max_repair_rounds, [0, 3]);
        assert_eq!(constraints.limits.concurrency, [1, 1]);
        assert_eq!(
            constraints.excluded_providers.source,
            "MODEL_REGISTRY.excluded_providers"
        );
        assert!(constraints.excluded_providers.require_non_empty);
        assert!(constraints.excluded_providers.forbid_additional);
    }

    #[test]
    fn fingerprint_is_domain_framed_and_pinned() {
        let framed = fingerprint_of(DOC);
        assert_eq!(framed, FROZEN_FINGERPRINT);
        assert_eq!(framed.len(), 64);
        let unframed = format!("{:x}", Sha256::digest(DOC.as_bytes()));
        assert_ne!(framed, unframed);
    }

    #[test]
    fn unknown_fields_are_rejected_in_every_table() {
        let doc = format!("unexpected = 1\n{DOC}");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Parse)));
        for header in [
            "[controller]",
            "[architect]",
            "[developer]",
            "[reviewer]",
            "[scientist]",
            "[limits]",
            "[excluded_providers]",
        ] {
            let doc = DOC.replace(header, &format!("{header}\nunexpected = 1"));
            assert!(
                matches!(parsed(&doc), Err(ConstraintError::Parse)),
                "unknown field under {header} must be rejected"
            );
        }
    }

    #[test]
    fn role_labels_are_pinned_not_only_shape_checked() {
        for (from, to) in [
            ("role = \"R0_CONTROLLER\"", "role = \"R9_CONTROLLER\""),
            ("role = \"R2_ARCHITECT\"", "role = \"R2_ARCHITECTURE\""),
            (
                "role = \"R8_INDEPENDENT_REVIEWER\"",
                "role = \"R8_INDEPENDENT_AUDITOR\"",
            ),
            (
                "role = \"R7_SCIENTIFIC_ANALYST\"",
                "role = \"R7_SCIENTIFIC_REVIEWER\"",
            ),
            (
                "[\"R3_PRIMARY_DEVELOPER\", \"R4_SECONDARY_DEVELOPER\"]",
                "[\"R4_SECONDARY_DEVELOPER\", \"R3_PRIMARY_DEVELOPER\"]",
            ),
        ] {
            let doc = DOC.replace(from, to);
            assert_ne!(doc, DOC, "fixture must change {from}");
            assert!(
                matches!(parsed(&doc), Err(ConstraintError::Invalid)),
                "role label {to} must be rejected"
            );
        }
    }

    #[test]
    fn unsupported_schema_version_is_rejected() {
        let doc = DOC.replace(
            "schema = \"agyflow.constraints\"",
            "schema = \"agyflow.constraint\"",
        );
        assert_ne!(doc, DOC, "fixture must change the schema string");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Schema)));
        let doc = DOC.replace("version = 1", "version = 2");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Schema)));
        let doc = DOC.replace(
            "policy_document_version = \"4.2\"",
            "policy_document_version = \"4.1\"",
        );
        assert!(matches!(parsed(&doc), Err(ConstraintError::Schema)));
    }

    #[test]
    fn reviewer_agents_are_pinned_and_separated() {
        let doc = DOC.replace("agent = \"codex\"", "agent = \"agy\"");
        assert_ne!(doc, DOC, "fixture must change the reviewer agent");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Invalid)));
        let doc = DOC.replace("fallback_agent = \"agy\"", "fallback_agent = \"codex\"");
        assert_ne!(doc, DOC, "fixture must change the reviewer fallback agent");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Invalid)));
        let doc = DOC.replace("agent = \"codex\"", "agent = \"\"");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Invalid)));
    }

    #[test]
    fn exclusion_requirements_are_not_decorative() {
        let doc = DOC.replace("require_non_empty = true", "require_non_empty = false");
        assert_ne!(doc, DOC, "fixture must change the requirement flag");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Invalid)));
    }

    #[test]
    fn fallback_count_and_models_must_agree() {
        let doc = DOC.replace("fallbacks = 2", "fallbacks = 3");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Invalid)));
        let duplicate = DOC.replace(
            "  \"opencode_deepseek_flash\",",
            "  \"opencode_gemini_4_hydrogen\",",
        );
        assert!(matches!(parsed(&duplicate), Err(ConstraintError::Invalid)));
    }

    #[test]
    fn limits_must_be_ordered() {
        let doc = DOC.replace("[60, 1800]", "[1800, 60]");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Invalid)));
        let doc = DOC.replace("[1, 4]", "[0, 4]");
        assert!(matches!(parsed(&doc), Err(ConstraintError::Invalid)));
    }

    #[test]
    fn limits_can_only_tighten_after_the_digest_changes() {
        // M8 ceilings live in the versioned document: raising one is rejected
        // by the frozen digest until the reviewed digest is updated as well.
        for (from, to) in [
            ("[60, 1800]", "[60, 3600]"),
            ("[1, 4]", "[1, 8]"),
            ("[0, 3]", "[0, 6]"),
            ("[1, 1]", "[1, 4]"),
        ] {
            let doc = DOC.replace(from, to);
            assert_ne!(doc, DOC, "fixture must change {from}");
            assert!(matches!(parsed(&doc), Err(ConstraintError::DigestMismatch)));
        }
    }

    #[test]
    fn excluded_provider_source_is_frozen() {
        let doc = DOC.replace(
            "source = \"MODEL_REGISTRY.excluded_providers\"",
            "source = \"POLICY_V4.md\"",
        );
        assert!(matches!(parsed(&doc), Err(ConstraintError::Invalid)));
    }

    #[test]
    fn digest_mismatch_is_rejected() {
        let doc = format!("{DOC}\n");
        assert!(matches!(parsed(&doc), Err(ConstraintError::DigestMismatch)));
    }
}
