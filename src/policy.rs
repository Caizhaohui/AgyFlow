use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    config::{Config, read_text},
    constraints::{self, Constraints},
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

#[derive(Deserialize)]
struct Registry {
    schema: String,
    version: u32,
    models: BTreeMap<String, Model>,
    #[serde(default)]
    excluded_providers: Vec<ExcludedProvider>,
}

#[derive(Deserialize)]
struct ExcludedProvider {
    provider: String,
}

#[derive(Deserialize)]
struct Model {
    cli: String,
    model_id: String,
    default_effort: String,
    supported_efforts: Vec<String>,
    enabled: bool,
    fallback_eligible: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Routing {
    schema: String,
    version: u32,
    roles: BTreeMap<String, BTreeMap<String, String>>,
    complexity_levels: BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct Policy {
    pub version: Option<&'static str>,
    pub fingerprint: Option<String>,
    pub source: &'static str,
    pub registry: &'static str,
    pub validation: &'static str,
    pub reasons: Vec<&'static str>,
    pub roles: Vec<String>,
    pub controller_model: Option<String>,
    pub controller_reasoning: Option<String>,
    pub runtime: Runtime,
}

impl Policy {
    pub fn inspect(config: &Config) -> Self {
        let docs = [
            "POLICY_V4.md",
            "ROUTING.yaml",
            "MODEL_REGISTRY.yaml",
            "RUNTIME_BINDING.yaml",
        ]
        .map(|name| read_text(&config.policy_dir.join(name)).ok());
        let [policy, routing, registry, binding] = docs.each_ref().map(Option::as_deref);
        let registry = registry
            .and_then(|doc| serde_saphyr::from_str::<Registry>(doc).ok())
            .filter(|doc| doc.schema == "v4.model-registry" && doc.version == 2);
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
            if let Ok(constraints) = &constraints {
                if !contract.matches_constraints(constraints) {
                    reasons.push("Bundled constraint set conflicts with the structural contract");
                }
            }
            if let Some(registry) = &registry {
                controller = compatible_model(registry, &contract.controller, false);
                if !contract.models_valid(registry) {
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
        }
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

    fn models_valid(&self, registry: &Registry) -> bool {
        let mut distinct = BTreeSet::new();
        let unique = [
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
                .models
                .get(&role.registry_key)
                .is_some_and(|model| distinct.insert((&model.cli, &model.model_id)))
        });
        let authorized_keys = self.authorized_registry_keys();
        let every_enabled_model_is_authorized = registry.models.iter().all(|(key, model)| {
            !model.enabled
                || (authorized_keys.contains(key.as_str())
                    && safe_model_id(&model.model_id)
                    && !model_is_excluded(registry, model)
                    && (model.model_id != "deepseek/deepseek-flash"
                        || matches!(key.as_str(), "opencode_deepseek_flash")))
        });
        let no_unauthorized_deepseek_is_enabled = registry.models.values().all(|model| {
            !model.enabled
                || !model.model_id.starts_with("deepseek/")
                || model.model_id == "deepseek/deepseek-flash"
        });
        unique
            && every_enabled_model_is_authorized
            && no_unauthorized_deepseek_is_enabled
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
            .all(|(role, fallback)| compatible_model(registry, role, fallback).is_some())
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

fn model_is_excluded(registry: &Registry, model: &Model) -> bool {
    registry.excluded_providers.iter().any(|excluded| {
        excluded.provider.split(" / ").any(|entry| {
            entry == model.cli
                || entry == model.model_id
                || entry
                    .strip_suffix("/*")
                    .is_some_and(|provider| model_id_has_provider(model, provider))
                || entry.split_once("/*").is_some_and(|(provider, suffix)| {
                    model_id_has_provider(model, provider)
                        && model
                            .model_id
                            .split_once('/')
                            .is_some_and(|(_, local)| local.ends_with(suffix))
                })
        })
    })
}

fn model_id_has_provider(model: &Model, provider: &str) -> bool {
    model
        .model_id
        .split_once('/')
        .is_some_and(|(prefix, _)| prefix == provider)
}

fn compatible_model<'a>(registry: &'a Registry, role: &Role, fallback: bool) -> Option<&'a Model> {
    let model = registry.models.get(&role.registry_key)?;
    (model.enabled
        && model.cli == role.cli
        && (!fallback || model.fallback_eligible)
        && safe_model_id(&model.model_id)
        && !model_is_excluded(registry, model)
        && role.effort.as_ref().is_none_or(|effort| {
            model.supported_efforts.contains(effort)
                && (model.default_effort == *effort || matches!(role.cli.as_str(), "codex"))
        }))
    .then_some(model)
}

fn safe_model_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && value.bytes().all(
            |b| matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'/' | b'.'),
        )
        && !value.split('/').any(|part| {
            ["sk-", "sk_", "ghp_", "AIza", "ya29."]
                .iter()
                .any(|prefix| part.starts_with(prefix))
        })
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

    #[test]
    fn model_identifier_rejects_markup_and_known_secret_prefixes() {
        assert!(safe_model_id("provider/name-1.2"));
        assert!(!safe_model_id("--model"));
        assert!(!safe_model_id("sk-DoNotPrint"));
        assert!(!safe_model_id("provider/name\nother"));
    }
}
