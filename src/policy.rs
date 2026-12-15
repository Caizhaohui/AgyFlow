use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    agents,
    config::{Config, read_text},
    constraints::{self, Constraints},
    registry::{self, Registry, is_authorized_for, safe_model_id},
    runtime::Runtime,
};

const CONTRACT: &str = include_str!("../config/v4.2-contract.toml");

#[derive(Deserialize)]
struct Contract {
    controller: Role,
    complex_developer: Role,
    routine_developer: Role,
    developer_fallbacks: [Role; 2],
    architect: Role,
    reviewer: Role,
    reviewer_fallback: Role,
    scientific_analyst: Role,
}

#[derive(Deserialize)]
struct Role {
    registry_key: String,
    cli: String,
    effort: Option<String>,
}

/// Authorized role shape normalized from the embedded contract. `Policy::inspect`
/// requires this shape to equal `ROUTING.yaml` before `validation = PASS`, so the
/// resolver can treat it as the authorized baseline.
#[derive(Debug, Clone)]
pub(crate) struct Baseline {
    pub(crate) primary: String,
    pub(crate) fallbacks: Vec<String>,
}

/// Derived from the embedded contract, which `Policy::inspect` proved equal to
/// `ROUTING.yaml`. `effective::resolve` calls this itself so a caller cannot
/// pair a validated policy with a different baseline.
pub(crate) fn baseline() -> Option<BTreeMap<&'static str, Baseline>> {
    let contract: Contract = toml::from_str(CONTRACT).ok()?;
    let developer = |primary: &Role| Baseline {
        primary: primary.registry_key.clone(),
        fallbacks: contract
            .developer_fallbacks
            .iter()
            .map(|role| role.registry_key.clone())
            .collect(),
    };
    Some(BTreeMap::from([
        (
            "R0_CONTROLLER",
            Baseline {
                primary: contract.controller.registry_key.clone(),
                fallbacks: Vec::new(),
            },
        ),
        (
            "R2_ARCHITECT",
            Baseline {
                primary: contract.architect.registry_key.clone(),
                fallbacks: Vec::new(),
            },
        ),
        (
            "R3_PRIMARY_DEVELOPER",
            developer(&contract.complex_developer),
        ),
        (
            "R4_SECONDARY_DEVELOPER",
            developer(&contract.routine_developer),
        ),
        (
            "R7_SCIENTIFIC_ANALYST",
            Baseline {
                primary: contract.scientific_analyst.registry_key.clone(),
                fallbacks: Vec::new(),
            },
        ),
        (
            "R8_INDEPENDENT_REVIEWER",
            Baseline {
                primary: contract.reviewer.registry_key.clone(),
                fallbacks: vec![contract.reviewer_fallback.registry_key.clone()],
            },
        ),
    ]))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Routing {
    schema: String,
    version: u32,
    roles: BTreeMap<String, BTreeMap<String, String>>,
    complexity_levels: BTreeMap<String, String>,
}

/// The report shape the CLI serialises. Every field that feeds an
/// authorization decision is private, so `inspect` is the only production
/// constructor: no other module can build a `Policy` literal or rewrite
/// `validation`, `version` or `fingerprint`, and `PolicyRef` can therefore
/// trust the values it reads. `runtime` stays crate-visible because it is not
/// part of that proof: it is the diagnostic Runtime summary that `gate` reads,
/// and mutating it cannot mint a `PolicyRef` or change `resolve`'s result.
#[derive(Serialize)]
pub struct Policy {
    version: Option<&'static str>,
    fingerprint: Option<String>,
    source: &'static str,
    registry: &'static str,
    validation: &'static str,
    reasons: Vec<&'static str>,
    roles: Vec<String>,
    controller_model: Option<String>,
    controller_reasoning: Option<String>,
    /// The exact Registry parsed while inspecting this policy. Resolution and
    /// listing reuse it instead of reopening the file, so a concurrent update
    /// cannot pair the earlier policy fingerprint with newer Registry bytes.
    #[serde(skip)]
    checked_registry: Option<Registry>,
    pub(crate) runtime: Runtime,
}

impl Policy {
    pub(crate) fn version(&self) -> Option<&'static str> {
        self.version
    }

    pub(crate) fn fingerprint(&self) -> Option<&str> {
        self.fingerprint.as_deref()
    }

    pub(crate) fn source(&self) -> &'static str {
        self.source
    }

    pub(crate) fn validation(&self) -> &'static str {
        self.validation
    }

    pub(crate) fn roles(&self) -> &[String] {
        &self.roles
    }

    pub(crate) fn checked_registry(&self) -> Option<&Registry> {
        self.checked_registry.as_ref()
    }

    pub fn inspect(config: &Config) -> Self {
        let docs = [
            "POLICY_V4.md",
            "ROUTING.yaml",
            "MODEL_REGISTRY.yaml",
            "RUNTIME_BINDING.yaml",
        ]
        .map(|name| read_text(&config.policy_dir.join(name)).ok());
        let [policy, routing, registry, binding] = docs.each_ref().map(Option::as_deref);
        let registry = registry.and_then(registry::parse);
        let runtime = Runtime::inspect(config, binding);
        let version = policy.and_then(policy_version);
        let fingerprint = match (policy, routing, docs[2].as_deref(), binding) {
            (Some(p), Some(r), Some(m), Some(b)) => Some(digest([p, r, m, b])),
            _ => None,
        };
        let constraints = constraints::load();
        let mut reasons = Vec::new();
        if constraints.is_err() {
            reasons.push("Bundled V4.2 constraint set is invalid");
        }
        if version != Some("4.2") {
            reasons.push("Authoritative policy version 4.2 is required");
        }
        if !policy.is_some_and(has_review_declaration) {
            reasons.push("Reviewer independence and revision binding are undeclared");
        }
        if fingerprint.is_none()
            || config
                .expected_policy_fingerprint
                .as_ref()
                .is_some_and(|expected| fingerprint.as_ref() != Some(expected))
        {
            reasons.push("Policy fingerprint unavailable or differs from expected digest");
        }
        let routing = routing
            .and_then(|doc| serde_saphyr::from_str::<Routing>(doc).ok())
            .filter(|doc| doc.schema == "v4.routing" && doc.version == 2);
        let mut controller = None;
        let mut routing_valid = false;
        if let Ok(contract) = toml::from_str::<Contract>(CONTRACT) {
            if let Ok(constraints) = &constraints
                && !contract.matches_constraints(constraints)
            {
                reasons.push("Bundled constraint set conflicts with the structural contract");
            }
            if let Some(registry) = &registry {
                controller = registry.compatible(
                    &contract.controller.registry_key,
                    &contract.controller.cli,
                    contract.controller.effort.as_deref(),
                    false,
                );
                if !contract.models_valid(registry, constraints.as_ref().ok()) {
                    reasons.push(
                        "A required Registry model, CLI, effort, or fallback is incompatible",
                    );
                }
            } else {
                reasons.push("Authoritative model registry is unavailable or malformed");
            }
            routing_valid = routing
                .as_ref()
                .is_some_and(|routing| contract.routing_valid(routing));
            if !routing_valid {
                reasons.push("Authoritative role mapping or fallback sequence conflicts with V4.2");
            }
        } else {
            reasons.push("Bundled V4.2 structural contract is invalid");
        }
        // Only an approved routing shape may name roles in reports. A malformed
        // routing document can contain arbitrary keys, including secrets.
        let roles = routing
            .as_ref()
            .filter(|_| routing_valid)
            .map(|routing| routing.roles.keys().cloned().collect())
            .unwrap_or_default();
        Self {
            version,
            fingerprint,
            source: config.policy_source,
            runtime,
            registry: if registry.is_some() { "PASS" } else { "FAIL" },
            validation: if reasons.is_empty() { "PASS" } else { "FAIL" },
            reasons,
            roles,
            controller_model: controller.map(|model| model.model_id.clone()),
            controller_reasoning: controller.map(|model| model.default_effort.clone()),
            checked_registry: registry,
        }
    }
}

#[cfg(test)]
impl Policy {
    /// Test-only starting point for a successfully inspected policy.
    pub(crate) fn fixture() -> Self {
        Self::fixture_with(Some("4.2"), Some(&"f".repeat(64)), "PASS")
    }

    /// Test-only builder for the `PolicyRef` rejection cases. Production code
    /// has no equivalent: the fields are private and `inspect` is the only
    /// constructor.
    pub(crate) fn fixture_with(
        version: Option<&'static str>,
        fingerprint: Option<&str>,
        validation: &'static str,
    ) -> Self {
        Self {
            version,
            fingerprint: fingerprint.map(str::to_owned),
            source: "AUTHORITATIVE",
            registry: "PASS",
            validation,
            reasons: Vec::new(),
            roles: Vec::new(),
            controller_model: None,
            controller_reasoning: None,
            checked_registry: None,
            runtime: Runtime {
                root: None,
                release_revision: None,
                audited_code_revision: None,
                binding: "PASS",
                compatibility: "PASS",
                ownership: "PASS",
                session: "PASS",
                active_task: "PASS",
                worker: "PASS",
                blocked_reason: "",
            },
        }
    }

    pub(crate) fn set_roles(&mut self, roles: Vec<String>) {
        self.roles = roles;
    }

    pub(crate) fn set_controller(&mut self, model: &str, reasoning: &str) {
        self.controller_model = Some(model.to_owned());
        self.controller_reasoning = Some(reasoning.to_owned());
    }

    pub(crate) fn set_checked_registry(&mut self, registry: Option<Registry>) {
        self.checked_registry = registry;
    }
}

impl Contract {
    fn matches_constraints(&self, constraints: &Constraints) -> bool {
        constraints.role_effort("R0_CONTROLLER") == self.controller.effort.as_deref()
            && constraints.role_effort("R2_ARCHITECT") == self.architect.effort.as_deref()
            && constraints.role_effort("R7_SCIENTIFIC_ANALYST")
                == self.scientific_analyst.effort.as_deref()
            && constraints.role_effort("R8_INDEPENDENT_REVIEWER") == self.reviewer.effort.as_deref()
            && constraints.fallback_count("R0_CONTROLLER") == Some(0)
            && constraints.fallback_count("R2_ARCHITECT") == Some(0)
            && constraints.fallback_count("R7_SCIENTIFIC_ANALYST") == Some(0)
            && constraints.fallback_count("R3_PRIMARY_DEVELOPER")
                == Some(self.developer_fallbacks.len())
            && constraints.fallback_count("R4_SECONDARY_DEVELOPER")
                == Some(self.developer_fallbacks.len())
            && constraints.fallback_count("R8_INDEPENDENT_REVIEWER") == Some(1)
            // Counts alone cannot tell two fallback chains apart: the
            // constraint set names the exact CLI and registry keys (M1/M4).
            && constraints.controller_agent() == self.controller.cli
            && constraints.reviewer_agent() == self.reviewer.cli
            && constraints.reviewer_fallback_agent() == self.reviewer_fallback.cli
            && constraints.reviewer_fallback_model() == self.reviewer_fallback.registry_key
            && constraints
                .developer_fallback_models()
                .iter()
                .map(String::as_str)
                .eq(self
                    .developer_fallbacks
                    .iter()
                    .map(|role| role.registry_key.as_str()))
    }

    fn authorized_registry_keys(&self) -> BTreeSet<&str> {
        [
            self.controller.registry_key.as_str(),
            self.complex_developer.registry_key.as_str(),
            self.routine_developer.registry_key.as_str(),
            self.developer_fallbacks[0].registry_key.as_str(),
            self.developer_fallbacks[1].registry_key.as_str(),
            self.architect.registry_key.as_str(),
            self.reviewer.registry_key.as_str(),
            self.reviewer_fallback.registry_key.as_str(),
            self.scientific_analyst.registry_key.as_str(),
        ]
        .into_iter()
        .collect()
    }

    fn models_valid(&self, registry: &Registry, constraints: Option<&Constraints>) -> bool {
        let Some(constraints) = constraints else {
            return false;
        };
        let controller_is_exclusive = self.controller_is_exclusive(registry, constraints);
        let reviewer_is_independent = self.reviewer_is_independent(registry, constraints);
        let exclusions_are_usable = exclusion_source_is_usable(registry, constraints);
        let scopes = [
            (&self.controller, &["R0_CONTROLLER"][..]),
            (&self.complex_developer, &["R3_PRIMARY_DEVELOPER"][..]),
            (&self.routine_developer, &["R4_SECONDARY_DEVELOPER"][..]),
            (
                &self.developer_fallbacks[0],
                &["R3_QUOTA_FALLBACK", "R4_QUOTA_FALLBACK"][..],
            ),
            (
                &self.developer_fallbacks[1],
                &["R3_SECONDARY_QUOTA_FALLBACK", "R4_SECONDARY_QUOTA_FALLBACK"][..],
            ),
            (&self.architect, &["R2_ARCHITECT"][..]),
            (&self.reviewer, &["R8_INDEPENDENT_REVIEWER"][..]),
            (
                &self.reviewer_fallback,
                &["R8_INDEPENDENT_REVIEWER_FALLBACK"][..],
            ),
            (&self.scientific_analyst, &["R7_SCIENTIFIC_ANALYST"][..]),
        ];
        let every_role_is_scoped = scopes
            .iter()
            .all(|(role, required)| role_is_scoped(registry, role, required));
        let authorized_keys = self.authorized_registry_keys();
        let every_enabled_model_is_authorized = registry.models.iter().all(|(key, model)| {
            if !model.enabled {
                return true;
            }
            let common = safe_model_id(&model.model_id)
                && !registry.is_excluded(model)
                && (model.model_id != "deepseek/deepseek-flash"
                    || matches!(key.as_str(), "opencode_deepseek_flash"));
            if authorized_keys.contains(key.as_str()) {
                return common;
            }
            // A Registry may declare additional enabled models that the
            // routing contract does not name. They remain fail-closed unless
            // the Registry itself explicitly scopes them to known role or
            // fallback pseudo-slots and they satisfy the same safety checks;
            // authorization records can then only replace primary-model
            // equality with such a Registry-authorized key (never relax M1-M10).
            common
                && agents::lookup(&model.cli).is_some()
                && !model.authorization_scope.is_empty()
                && model
                    .authorization_scope
                    .iter()
                    .all(|scope| known_authorization_scope(scope))
        });
        let no_unauthorized_deepseek_is_enabled = registry.models.iter().all(|(key, model)| {
            let is_deepseek = model.provider.as_deref() == Some("deepseek")
                || model.model_id.starts_with("deepseek/");
            !model.enabled
                || !is_deepseek
                || (matches!(key.as_str(), "opencode_deepseek_flash")
                    && matches!(
                        model.model_id.as_str(),
                        "deepseek/deepseek-flash" | "deepseek-flash"
                    ))
        });
        let deepseek_flash_is_fallback_only =
            registry
                .model("opencode_deepseek_flash")
                .is_none_or(|model| {
                    !model.enabled
                        || model.authorization_scope.iter().all(|scope| {
                            matches!(
                                scope.as_str(),
                                "R3_SECONDARY_QUOTA_FALLBACK" | "R4_SECONDARY_QUOTA_FALLBACK"
                            )
                        })
                });
        let mut enabled_bindings = BTreeSet::new();
        let every_enabled_binding_is_unique = registry.models.values().all(|model| {
            !model.enabled
                || enabled_bindings.insert((
                    model.cli.as_str(),
                    model.provider.as_deref().unwrap_or(""),
                    model.model_id.as_str(),
                ))
        });
        let unique = {
            let mut distinct = BTreeSet::new();
            [
                &self.controller,
                &self.complex_developer,
                &self.routine_developer,
                &self.developer_fallbacks[0],
                &self.developer_fallbacks[1],
                &self.architect,
                &self.reviewer,
                &self.reviewer_fallback,
            ]
            .into_iter()
            .all(|role| {
                registry
                    .model(&role.registry_key)
                    .is_some_and(|model| distinct.insert((&model.cli, &model.model_id)))
            })
        };
        controller_is_exclusive
            && reviewer_is_independent
            && every_role_is_scoped
            && exclusions_are_usable
            && unique
            && every_enabled_model_is_authorized
            && no_unauthorized_deepseek_is_enabled
            && every_enabled_binding_is_unique
            && deepseek_flash_is_fallback_only
            && [
                (&self.controller, false),
                (&self.complex_developer, false),
                (&self.routine_developer, false),
                (&self.architect, false),
                (&self.reviewer, false),
                (&self.reviewer_fallback, true),
                (&self.scientific_analyst, false),
                (&self.developer_fallbacks[0], true),
                (&self.developer_fallbacks[1], true),
            ]
            .into_iter()
            .all(|(role, fallback)| {
                registry
                    .compatible(
                        &role.registry_key,
                        &role.cli,
                        role.effort.as_deref(),
                        fallback,
                    )
                    .is_some()
            })
    }

    fn controller_is_exclusive(&self, registry: &Registry, constraints: &Constraints) -> bool {
        registry
            .model(&self.controller.registry_key)
            .is_some_and(|model| {
                model.cli == constraints.controller_agent() && !model.fallback_eligible
            })
    }

    fn reviewer_is_independent(&self, registry: &Registry, constraints: &Constraints) -> bool {
        let reviewer_agent = registry
            .model(&self.reviewer.registry_key)
            .map(|model| model.cli.as_str());
        let fallback_agent = registry
            .model(&self.reviewer_fallback.registry_key)
            .map(|model| model.cli.as_str());
        self.reviewer.cli != self.complex_developer.cli
            && self.reviewer.cli != self.routine_developer.cli
            && self.reviewer_fallback.cli != self.reviewer.cli
            && reviewer_agent == Some(constraints.reviewer_agent())
            && fallback_agent == Some(constraints.reviewer_fallback_agent())
    }

    fn routing_valid(&self, routing: &Routing) -> bool {
        let key = |role: &Role| role.registry_key.clone();
        let developer = |primary: &Role| {
            [
                ("primary", key(primary)),
                ("quota_fallback", key(&self.developer_fallbacks[0])),
                (
                    "secondary_quota_fallback",
                    key(&self.developer_fallbacks[1]),
                ),
            ]
        };
        let matches = |role, expected: &[(&str, String)]| {
            routing.roles.get(role).is_some_and(|fields| {
                fields.len() == expected.len()
                    && expected
                        .iter()
                        .all(|(field, value)| fields.get(*field) == Some(value))
            })
        };
        routing.roles.len() == 6
            && matches(
                "R0_CONTROLLER",
                &[
                    ("primary", key(&self.controller)),
                    (
                        "controller_exclusivity",
                        "STRICT_ANTIGRAVITY_CONTROLLER".into(),
                    ),
                ],
            )
            && matches(
                "R2_ARCHITECT",
                &[
                    ("primary", key(&self.architect)),
                    ("effort", self.architect.effort.clone().unwrap_or_default()),
                ],
            )
            && matches("R3_PRIMARY_DEVELOPER", &developer(&self.complex_developer))
            && matches(
                "R4_SECONDARY_DEVELOPER",
                &developer(&self.routine_developer),
            )
            && matches(
                "R7_SCIENTIFIC_ANALYST",
                &[("primary", key(&self.scientific_analyst))],
            )
            && matches(
                "R8_INDEPENDENT_REVIEWER",
                &[
                    ("primary", key(&self.reviewer)),
                    ("routine_effort", "high".into()),
                    ("critical_effort", "high".into()),
                    ("independent_non_gpt_fallback", key(&self.reviewer_fallback)),
                ],
            )
            && routing.complexity_levels.iter().all(|(level, role)| {
                matches!(
                    (level.as_str(), role.as_str()),
                    ("L2_ROUTINE_ENGINEERING", "R4_SECONDARY_DEVELOPER")
                        | ("L3_COMPLEX_ENGINEERING", "R3_PRIMARY_DEVELOPER")
                        | ("L4_SCIENTIFIC_REASONING", "R7_SCIENTIFIC_ANALYST")
                        | ("L5_ARCHITECTURAL_ARBITRATION", "R2_ARCHITECT")
                )
            })
            && routing.complexity_levels.len() == 4
            && [
                "L2_ROUTINE_ENGINEERING",
                "L3_COMPLEX_ENGINEERING",
                "L4_SCIENTIFIC_REASONING",
                "L5_ARCHITECTURAL_ARBITRATION",
            ]
            .iter()
            .all(|level| routing.complexity_levels.contains_key(*level))
    }
}

fn exclusion_source_is_usable(registry: &Registry, constraints: &Constraints) -> bool {
    !constraints.exclusions_must_be_non_empty() || !registry.excluded_providers_are_empty()
}

fn known_authorization_scope(scope: &str) -> bool {
    matches!(
        scope,
        "R0_CONTROLLER"
            | "R2_ARCHITECT"
            | "R3_PRIMARY_DEVELOPER"
            | "R4_SECONDARY_DEVELOPER"
            | "R7_SCIENTIFIC_ANALYST"
            | "R8_INDEPENDENT_REVIEWER"
            | "R3_QUOTA_FALLBACK"
            | "R3_SECONDARY_QUOTA_FALLBACK"
            | "R4_QUOTA_FALLBACK"
            | "R4_SECONDARY_QUOTA_FALLBACK"
            | "R8_INDEPENDENT_REVIEWER_FALLBACK"
    )
}

fn role_is_scoped(registry: &Registry, role: &Role, scopes: &[&str]) -> bool {
    registry
        .model(&role.registry_key)
        .is_some_and(|model| scopes.iter().all(|scope| is_authorized_for(model, scope)))
}

fn policy_version(doc: &str) -> Option<&'static str> {
    let title = doc.lines().next()?.strip_prefix("# ")?;
    ["4.0", "4.1", "4.2"].into_iter().find(|version| {
        title
            .strip_suffix(')')
            .and_then(|s| s.rsplit_once(" (V"))
            .is_some_and(|(_, current)| current == *version)
    })
}

fn has_review_declaration(doc: &str) -> bool {
    // R1 checks a declaration only. Runtime evidence is a separate gate.
    let mut lines = doc.lines().skip(1).filter(|line| !line.trim().is_empty());
    if lines.next() != Some("## Independent Review") {
        return false;
    }
    [
        "- Reviewers must use an independent session.",
        "- Reviewers must not have participated in implementation.",
        "- Review evidence must bind to the Git revision.",
        "- Material changes require review of the new Git revision.",
    ]
    .into_iter()
    .all(|required| lines.next() == Some(required))
}

fn digest(docs: [&str; 4]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"agy-collab/policy/v1\0");
    for doc in docs {
        digest.update((doc.len() as u64).to_be_bytes());
        digest.update(doc.as_bytes());
    }
    format!("{:x}", digest.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_framed_and_ordered() {
        assert_ne!(digest(["ab", "c", "", ""]), digest(["a", "bc", "", ""]));
        assert_ne!(digest(["a", "b", "", ""]), digest(["b", "a", "", ""]));
    }

    const REGISTRY_FIXTURE: &str = r#"
schema: v4.model-registry
version: 2
models:
  controller:
    cli: agy
    model_id: gemini-4-hydrogen-medium
    default_effort: medium
    supported_efforts: [medium]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R0_CONTROLLER]
  developer:
    cli: opencode
    model_id: google/gemini-4
    default_effort: high
    supported_efforts: [high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R3_PRIMARY_DEVELOPER]
  reviewer:
    cli: codex
    model_id: gpt-6.2-sol
    default_effort: high
    supported_efforts: [high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R8_INDEPENDENT_REVIEWER]
  reviewer_fallback:
    cli: agy
    model_id: gemini-4-neon-high
    default_effort: high
    supported_efforts: [high]
    enabled: true
    fallback_eligible: true
    authorization_scope: [R8_INDEPENDENT_REVIEWER_FALLBACK]
excluded_providers:
  - provider: "cursor"
"#;

    const CONTRACT_FIXTURE: &str = r#"
[controller]
registry_key = "controller"
cli = "agy"
effort = "medium"

[complex_developer]
registry_key = "developer"
cli = "opencode"

[routine_developer]
registry_key = "developer"
cli = "opencode"

[[developer_fallbacks]]
registry_key = "developer"
cli = "opencode"

[[developer_fallbacks]]
registry_key = "developer"
cli = "opencode"

[architect]
registry_key = "developer"
cli = "opencode"
effort = "high"

[reviewer]
registry_key = "reviewer"
cli = "codex"
effort = "high"

[reviewer_fallback]
registry_key = "reviewer_fallback"
cli = "agy"
effort = "high"

[scientific_analyst]
registry_key = "developer"
cli = "opencode"
effort = "high"
"#;

    fn contract() -> Contract {
        match toml::from_str(CONTRACT_FIXTURE) {
            Ok(contract) => contract,
            Err(_) => panic!("contract fixture must parse"),
        }
    }

    fn registry() -> Registry {
        match registry::parse(REGISTRY_FIXTURE) {
            Some(registry) => registry,
            None => panic!("registry fixture must parse"),
        }
    }

    fn loaded_constraints() -> Constraints {
        match constraints::load() {
            Ok(constraints) => constraints,
            Err(_) => panic!("embedded constraints must load"),
        }
    }

    #[test]
    fn controller_must_use_the_constraint_agent_and_have_no_fallback() {
        let constraints = loaded_constraints();
        let contract = contract();
        assert!(contract.controller_is_exclusive(&registry(), &constraints));
        let wrong_agent = REGISTRY_FIXTURE.replacen("cli: agy", "cli: opencode", 1);
        let wrong_agent = match registry::parse(&wrong_agent) {
            Some(registry) => registry,
            None => panic!("fixture must parse"),
        };
        assert!(!contract.controller_is_exclusive(&wrong_agent, &constraints));
        let fallback_eligible =
            REGISTRY_FIXTURE.replacen("fallback_eligible: false", "fallback_eligible: true", 1);
        let fallback_eligible = match registry::parse(&fallback_eligible) {
            Some(registry) => registry,
            None => panic!("fixture must parse"),
        };
        assert!(!contract.controller_is_exclusive(&fallback_eligible, &constraints));
    }

    #[test]
    fn reviewer_must_be_independent_from_developers_and_its_fallback() {
        let constraints = loaded_constraints();
        let registry = registry();
        assert!(contract().reviewer_is_independent(&registry, &constraints));
        let mut shared_agent = contract();
        shared_agent.reviewer.cli = "opencode".to_string();
        assert!(!shared_agent.reviewer_is_independent(&registry, &constraints));
        let mut same_fallback = contract();
        same_fallback.reviewer_fallback.cli = "codex".to_string();
        assert!(!same_fallback.reviewer_is_independent(&registry, &constraints));
        // The Agents come from the registry, not from the contract's own wording.
        let codex_fallback = REGISTRY_FIXTURE.replace(
            "  reviewer_fallback:\n    cli: agy",
            "  reviewer_fallback:\n    cli: codex",
        );
        assert_ne!(codex_fallback, REGISTRY_FIXTURE);
        let codex_fallback = match registry::parse(&codex_fallback) {
            Some(registry) => registry,
            None => panic!("fixture must parse"),
        };
        assert!(!contract().reviewer_is_independent(&codex_fallback, &constraints));
        let opencode_reviewer = REGISTRY_FIXTURE.replace(
            "  reviewer:\n    cli: codex",
            "  reviewer:\n    cli: opencode",
        );
        assert_ne!(opencode_reviewer, REGISTRY_FIXTURE);
        let opencode_reviewer = match registry::parse(&opencode_reviewer) {
            Some(registry) => registry,
            None => panic!("fixture must parse"),
        };
        assert!(!contract().reviewer_is_independent(&opencode_reviewer, &constraints));
    }

    #[test]
    fn role_scope_must_be_declared_by_the_registry() {
        let registry = registry();
        let contract = contract();
        assert!(role_is_scoped(
            &registry,
            &contract.controller,
            &["R0_CONTROLLER"]
        ));
        assert!(!role_is_scoped(
            &registry,
            &contract.controller,
            &["R2_ARCHITECT"]
        ));
        assert!(!role_is_scoped(
            &registry,
            &contract.architect,
            &["R2_ARCHITECT"]
        ));
    }

    #[test]
    fn missing_constraints_fail_closed() {
        assert!(!contract().models_valid(&registry(), None));
    }

    #[test]
    fn embedded_contract_agrees_with_the_constraint_set_on_identity() {
        let constraints = match constraints::load() {
            Ok(constraints) => constraints,
            Err(_) => panic!("embedded constraints must load"),
        };
        let contract = match toml::from_str::<Contract>(CONTRACT) {
            Ok(contract) => contract,
            Err(_) => panic!("embedded contract must parse"),
        };
        assert!(contract.matches_constraints(&constraints));
        let mut swapped = match toml::from_str::<Contract>(CONTRACT) {
            Ok(contract) => contract,
            Err(_) => panic!("embedded contract must parse"),
        };
        swapped.developer_fallbacks.swap(0, 1);
        assert!(!swapped.matches_constraints(&constraints));
        let mut wrong_agent = match toml::from_str::<Contract>(CONTRACT) {
            Ok(contract) => contract,
            Err(_) => panic!("embedded contract must parse"),
        };
        wrong_agent.controller.cli = "opencode".to_string();
        assert!(!wrong_agent.matches_constraints(&constraints));
        let mut wrong_reviewer_fallback = match toml::from_str::<Contract>(CONTRACT) {
            Ok(contract) => contract,
            Err(_) => panic!("embedded contract must parse"),
        };
        wrong_reviewer_fallback.reviewer_fallback.registry_key = "codex_gpt_6_2_sol".to_string();
        assert!(!wrong_reviewer_fallback.matches_constraints(&constraints));
        // Swapping both reviewer Agents keeps every inequality intact: the
        // pinned identities reject matches_constraints, while models_valid is
        // still stopped by compatible() requiring the contract CLI.
        let mut swapped_agents = match toml::from_str::<Contract>(CONTRACT) {
            Ok(contract) => contract,
            Err(_) => panic!("embedded contract must parse"),
        };
        swapped_agents.reviewer.cli = "agy".to_string();
        swapped_agents.reviewer_fallback.cli = "codex".to_string();
        assert!(!swapped_agents.matches_constraints(&constraints));
        assert!(!swapped_agents.models_valid(&registry(), Some(&constraints)));
    }

    #[test]
    fn the_exclusion_list_must_be_declared() {
        let constraints = loaded_constraints();
        let with = registry();
        assert!(exclusion_source_is_usable(&with, &constraints));
        let without =
            REGISTRY_FIXTURE.replace("excluded_providers:\n  - provider: \"cursor\"\n", "");
        assert_ne!(without, REGISTRY_FIXTURE);
        let without = match registry::parse(&without) {
            Some(registry) => registry,
            None => panic!("fixture without exclusions must parse"),
        };
        assert!(without.excluded_providers_are_empty());
        assert!(!exclusion_source_is_usable(&without, &constraints));
    }

    #[test]
    fn model_identifier_rejects_markup_and_known_secret_prefixes() {
        assert!(safe_model_id("provider/name-1.2"));
        assert!(!safe_model_id("--model"));
        assert!(!safe_model_id("sk-DoNotPrint"));
        assert!(!safe_model_id("provider/name\nother"));
    }
}
