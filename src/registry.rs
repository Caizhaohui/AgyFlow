//! Authoritative model registry parsing and matching.
//!
//! The registry is the only source of available models, their CLI, effort
//! support, fallback eligibility and authorization scopes. Nothing here names
//! a concrete model or provider: version-specific rules stay in the policy
//! documents that the caller supplies.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::agents;

#[derive(Debug, Deserialize)]
pub(crate) struct Registry {
    pub(crate) schema: String,
    pub(crate) version: u32,
    pub(crate) models: BTreeMap<String, Model>,
    #[serde(default)]
    excluded_providers: Vec<ExcludedProvider>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Model {
    pub(crate) cli: String,
    pub(crate) model_id: String,
    pub(crate) default_effort: String,
    pub(crate) supported_efforts: Vec<String>,
    pub(crate) enabled: bool,
    pub(crate) fallback_eligible: bool,
    #[serde(default)]
    pub(crate) authorization_scope: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ExcludedProvider {
    provider: String,
}

/// Parses a registry document and accepts only the supported schema version.
pub(crate) fn parse(doc: &str) -> Option<Registry> {
    serde_saphyr::from_str::<Registry>(doc)
        .ok()
        .filter(|registry| registry.schema == "v4.model-registry" && registry.version == 2)
}

impl Registry {
    pub(crate) fn model(&self, key: &str) -> Option<&Model> {
        self.models.get(key)
    }

    /// True when the registry declares no exclusion list at all.
    pub(crate) fn excluded_providers_are_empty(&self) -> bool {
        self.excluded_providers.is_empty()
    }

    /// Whether an exclusion entry names this model's CLI, model id or provider
    /// pattern. Entries are matched exactly and against `provider/*` forms.
    pub(crate) fn is_excluded(&self, model: &Model) -> bool {
        self.excluded_providers.iter().any(|excluded| {
            excluded.provider.split(" / ").any(|entry| {
                entry == model.cli
                    || entry == model.model_id
                    || entry
                        .strip_suffix("/*")
                        .is_some_and(|provider| has_provider(model, provider))
                    || entry.split_once("/*").is_some_and(|(provider, suffix)| {
                        has_provider(model, provider)
                            && model
                                .model_id
                                .split_once('/')
                                .is_some_and(|(_, local)| local.ends_with(suffix))
                    })
            })
        })
    }

    /// Whether the model is usable for a role binding with this CLI, optional
    /// effort and fallback position.
    pub(crate) fn compatible(
        &self,
        key: &str,
        cli: &str,
        effort: Option<&str>,
        fallback: bool,
    ) -> Option<&Model> {
        let model = self.model(key)?;
        let agent = agents::lookup(&model.cli)?;
        (model.enabled
            && model.cli == cli
            && (!fallback || model.fallback_eligible)
            && safe_model_id(&model.model_id)
            && !self.is_excluded(model)
            && effort.is_none_or(|effort| {
                model.supported_efforts.iter().any(|value| value == effort)
                    && (model.default_effort == effort || agent.allows_explicit_effort())
            }))
        .then_some(model)
    }
}

/// Whether a model declares authorization for a role slot or fallback pseudo-slot.
pub(crate) fn is_authorized_for(model: &Model, scope: &str) -> bool {
    model.authorization_scope.iter().any(|value| value == scope)
}

/// Conservative model identifier check: path-safe and free of credential shapes.
pub(crate) fn safe_model_id(value: &str) -> bool {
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

fn has_provider(model: &Model, provider: &str) -> bool {
    model
        .model_id
        .split_once('/')
        .is_some_and(|(prefix, _)| prefix == provider)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r#"
schema: v4.model-registry
version: 2
models:
  dev_primary:
    cli: opencode
    model_id: google/gemini-4
    default_effort: high
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R3_PRIMARY_DEVELOPER]
  dev_fallback:
    cli: opencode
    model_id: deepseek/deepseek-flash
    default_effort: medium
    supported_efforts: [low, medium]
    enabled: true
    fallback_eligible: true
    authorization_scope: [R3_QUOTA_FALLBACK]
  architect:
    cli: codex
    model_id: gpt-6.2-astra
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R2_ARCHITECT]
  declared_agent_model:
    cli: agy
    model_id: gemini-4-neon-high
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R7_SCIENTIFIC_ANALYST]
excluded_providers:
  - provider: "cursor / cursor/* / omo/*-free"
"#;

    fn registry() -> Registry {
        match parse(DOC) {
            Some(registry) => registry,
            None => panic!("fixture registry must parse"),
        }
    }

    #[test]
    fn registry_schema_and_version_are_enforced() {
        assert!(parse(DOC).is_some());
        assert!(parse(&DOC.replace("version: 2", "version: 1")).is_none());
        assert!(parse(&DOC.replace("v4.model-registry", "v4.other")).is_none());
    }

    fn model(cli: &str, model_id: &str) -> Model {
        Model {
            cli: cli.to_string(),
            model_id: model_id.to_string(),
            default_effort: "high".to_string(),
            supported_efforts: vec!["high".to_string()],
            enabled: true,
            fallback_eligible: false,
            authorization_scope: Vec::new(),
        }
    }

    #[test]
    fn exclusions_match_cli_model_id_and_provider_patterns() {
        let registry = registry();
        assert!(registry.is_excluded(&model("cursor", "cursor/composer")));
        assert!(registry.is_excluded(&model("opencode", "cursor/composer")));
        assert!(registry.is_excluded(&model("opencode", "omo/foo-free")));
        assert!(!registry.is_excluded(&model("opencode", "omo/foo-paid")));
        assert!(!registry.is_excluded(&model("opencode", "google/gemini-4")));
    }

    #[test]
    fn effort_requires_support_and_verified_control_for_non_defaults() {
        let registry = registry();
        assert!(
            registry
                .compatible("architect", "codex", Some("high"), false)
                .is_some()
        );
        assert!(
            registry
                .compatible("dev_primary", "opencode", Some("high"), false)
                .is_some()
        );
        assert!(
            registry
                .compatible("dev_fallback", "opencode", Some("low"), true)
                .is_none()
        );
        assert!(
            registry
                .compatible("declared_agent_model", "agy", Some("high"), false)
                .is_none()
        );
        assert!(
            registry
                .compatible("declared_agent_model", "agy", Some("medium"), false)
                .is_some()
        );
    }

    #[test]
    fn fallback_position_and_authorization_scope_are_enforced() {
        let registry = registry();
        assert!(
            registry
                .compatible("dev_primary", "opencode", None, true)
                .is_none()
        );
        let model = &registry.models["dev_fallback"];
        assert!(is_authorized_for(model, "R3_QUOTA_FALLBACK"));
        assert!(!is_authorized_for(model, "R3_PRIMARY_DEVELOPER"));
    }

    #[test]
    fn unsafe_or_unknown_models_are_rejected() {
        assert!(safe_model_id("provider/name-1.2"));
        assert!(!safe_model_id("--model"));
        assert!(!safe_model_id("sk-DoNotPrint"));
        assert!(!safe_model_id("provider/name\nother"));
        let registry = registry();
        assert!(
            registry
                .compatible("missing", "codex", None, false)
                .is_none()
        );
    }
}
