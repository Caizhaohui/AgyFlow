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
    /// Present in the authoritative registry; optional so older fixtures still
    /// parse. The resolver fails closed when a binding needs it and it is absent.
    #[serde(default)]
    pub(crate) provider: Option<String>,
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

impl ExcludedProvider {
    /// Segments are the unit of both validation and matching, and both trim.
    /// Validating raw bytes while matching trimmed ones would let a typo such
    /// as `" cursor"` keep the list non-empty while excluding nothing.
    fn segments(&self) -> impl Iterator<Item = &str> {
        self.provider.split(" / ").map(str::trim)
    }

    /// Every segment must be addressable by the matcher: a built-in Agent name,
    /// an exact CLI or model identifier, or a `<provider>/*<suffix>` pattern.
    /// `"*"`, `"a/*/"` and zero-width characters can never match any shape and
    /// are rejected. A well-formed spelling that matches no current model
    /// (`"grok"`, `"opencode/*-free"`) is accepted: such entries may be
    /// reserved for future models, so the check guarantees the list exists and
    /// is addressable, not that it covers every Provider M6 names.
    fn is_well_formed(&self) -> bool {
        !self.provider.trim().is_empty()
            && self.segments().all(|entry| {
                agents::lookup(entry).is_some()
                    || safe_model_id(entry)
                    || entry.split_once("/*").is_some_and(|(provider, suffix)| {
                        provider_pattern_ok(provider) && suffix_pattern_ok(suffix)
                    })
            })
    }
}

fn provider_pattern_ok(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && value.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_' || b == b'.'
        })
}

fn suffix_pattern_ok(value: &str) -> bool {
    value.len() <= 96
        && value.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_' || b == b'.'
        })
}

/// Registry keys are emitted verbatim in `effective.roles[].model`, so they use
/// a closed grammar: lower-case ASCII letters, digits and `_`, at most 96 bytes.
/// That also keeps the `[REDACTED_MODEL]` marker from colliding with a real key.
fn model_key_is_addressable(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 96
        && key
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// Provider strings are emitted verbatim beside the model key, so they use a
/// closed grammar too; the `[REDACTED_PROVIDER]` marker is unrepresentable.
fn provider_is_addressable(provider: &str) -> bool {
    !provider.is_empty()
        && provider.len() <= 96
        && provider.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_' | b'.')
        })
}

/// `EFFORT_UNVERIFIED` is a sentinel, not an effort a Profile may request. A
/// model that declares it may not advertise any supported effort, and no model
/// may list the sentinel itself; otherwise E1 (`supported`) could accept a
/// declaration that E2 (`explicit`) was meant to stop.
fn effort_declarations_are_consistent(model: &Model) -> bool {
    !model
        .supported_efforts
        .iter()
        .any(|effort| effort == "EFFORT_UNVERIFIED")
        && (model.default_effort != "EFFORT_UNVERIFIED" || model.supported_efforts.is_empty())
}

/// Parses a registry document and accepts only the supported schema version,
/// addressable model keys and providers, consistent effort declarations and
/// well-formed exclusion entries.
pub(crate) fn parse(doc: &str) -> Option<Registry> {
    serde_saphyr::from_str::<Registry>(doc)
        .ok()
        .filter(|registry| registry.schema == "v4.model-registry" && registry.version == 2)
        .filter(|registry| {
            registry
                .excluded_providers
                .iter()
                .all(ExcludedProvider::is_well_formed)
        })
        .filter(|registry| {
            registry
                .models
                .keys()
                .all(|key| model_key_is_addressable(key.as_str()))
        })
        .filter(|registry| {
            registry.models.values().all(|model| {
                model
                    .provider
                    .as_deref()
                    .is_none_or(provider_is_addressable)
            })
        })
        .filter(|registry| {
            registry
                .models
                .values()
                .all(effort_declarations_are_consistent)
        })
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
        let explicit_provider = model.provider.as_deref();
        let local_model_id = model
            .model_id
            .split_once('/')
            .map_or(model.model_id.as_str(), |(_, local)| local);
        self.excluded_providers.iter().any(|excluded| {
            excluded.segments().any(|entry| {
                entry == model.cli
                    || entry == model.model_id
                    || has_provider(model, entry)
                    || explicit_provider.is_some_and(|provider| {
                        entry == provider
                            || entry
                                .strip_prefix(provider)
                                .and_then(|rest| rest.strip_prefix('/'))
                                .is_some_and(|rest| rest == model.model_id)
                    })
                    || entry.strip_suffix("/*").is_some_and(|provider| {
                        has_provider(model, provider) || explicit_provider == Some(provider)
                    })
                    || entry.split_once("/*").is_some_and(|(provider, suffix)| {
                        (has_provider(model, provider) || explicit_provider == Some(provider))
                            && local_model_id.ends_with(suffix)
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
  unknown_agent_model:
    cli: unknown-agent
    model_id: unknown/agent-model
    default_effort: high
    supported_efforts: [high]
    enabled: true
    fallback_eligible: false
    authorization_scope: []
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

    #[test]
    fn an_unverified_effort_cannot_be_advertised() {
        let sentinel_default = DOC.replace(
            "    default_effort: high\n    supported_efforts: [low, medium, high]",
            "    default_effort: EFFORT_UNVERIFIED\n    supported_efforts: [low, medium, high]",
        );
        assert_ne!(sentinel_default, DOC);
        assert!(parse(&sentinel_default).is_none());

        let sentinel_supported = DOC.replace(
            "    default_effort: high\n    supported_efforts: [low, medium, high]",
            "    default_effort: high\n    supported_efforts: [EFFORT_UNVERIFIED]",
        );
        assert_ne!(sentinel_supported, DOC);
        assert!(parse(&sentinel_supported).is_none());
    }

    #[test]
    fn model_keys_use_a_closed_grammar() {
        // Keys are echoed verbatim in `effective.roles[].model`, so a key that
        // could collide with the redaction marker or smuggle text is rejected.
        assert!(parse(&DOC.replace("  dev_primary:", "  bad-key:")).is_none());
        assert!(parse(&DOC.replace("  dev_primary:", "  \"[REDACTED_MODEL]\":")).is_none());
        assert!(
            parse(&DOC.replace(
                "  dev_primary:\n    cli: opencode",
                "  dev_primary:\n    cli: opencode\n    provider: \"[REDACTED_PROVIDER]\""
            ))
            .is_none()
        );
    }

    fn model(cli: &str, model_id: &str) -> Model {
        Model {
            cli: cli.to_string(),
            provider: None,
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
        let mut explicit = model("opencode", "fixture/example");
        explicit.provider = Some("cursor".to_string());
        assert!(registry.is_excluded(&explicit));
        let mut explicit_suffix = model("opencode", "fixture/example-free");
        explicit_suffix.provider = Some("omo".to_string());
        assert!(registry.is_excluded(&explicit_suffix));
        let qualified_doc = DOC.replace(
            "  - provider: \"cursor / cursor/* / omo/*-free\"",
            "  - provider: \"deepseek/deepseek-v4-pro\"",
        );
        let qualified = parse(&qualified_doc).expect("qualified exclusion registry");
        let mut provider_model = model("opencode", "deepseek-v4-pro");
        provider_model.provider = Some("deepseek".to_string());
        assert!(qualified.is_excluded(&provider_model));
        let bare_doc = DOC.replace(
            "  - provider: \"cursor / cursor/* / omo/*-free\"",
            "  - provider: \"opencode-go\"",
        );
        let bare = parse(&bare_doc).expect("bare exclusion registry");
        let mut bare_model = model("opencode", "opencode-go/glm");
        bare_model.provider = Some("fixture".to_string());
        assert!(bare.is_excluded(&bare_model));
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
    fn exclusion_entries_must_be_able_to_match() {
        assert!(!registry().excluded_providers_are_empty());
        for provider in [
            "\"\"",
            "\"   \"",
            "\"cursor / \"",
            "\"cursor /  / omo/*-free\"",
            "\"*\"",
            "\"a/*/\"",
            "\"\u{3000}\"",
            "\"\u{200b}\"",
        ] {
            let doc = DOC.replace(
                "  - provider: \"cursor / cursor/* / omo/*-free\"",
                &format!("  - provider: {provider}"),
            );
            assert_ne!(doc, DOC, "fixture must change the exclusion entry");
            assert!(
                parse(&doc).is_none(),
                "exclusion entry {provider} must be rejected"
            );
        }
    }

    #[test]
    fn exclusion_matching_tolerates_surrounding_whitespace() {
        let registry = registry();
        assert!(registry.is_excluded(&model("cursor", "cursor/composer")));
        let spaced = DOC.replace(
            "  - provider: \"cursor / cursor/* / omo/*-free\"",
            "  - provider: \" cursor  /  omo/*-free \"",
        );
        assert_ne!(spaced, DOC);
        let spaced = match parse(&spaced) {
            Some(registry) => registry,
            None => panic!("padded entry must still parse"),
        };
        assert!(spaced.is_excluded(&model("cursor", "cursor/composer")));
        assert!(spaced.is_excluded(&model("opencode", "omo/foo-free")));
        // The provider grammar must accept every shape the matcher can address,
        // including dotted Providers.
        let dotted = DOC.replace(
            "  - provider: \"cursor / cursor/* / omo/*-free\"",
            "  - provider: \"deepseek.ai/*\"",
        );
        assert_ne!(dotted, DOC);
        let dotted = match parse(&dotted) {
            Some(registry) => registry,
            None => panic!("dotted provider must parse"),
        };
        assert!(dotted.is_excluded(&model("opencode", "deepseek.ai/chat")));
    }

    #[test]
    fn agents_outside_the_builtin_registry_are_rejected() {
        let registry = registry();
        assert!(
            registry
                .compatible("unknown_agent_model", "unknown-agent", None, false)
                .is_none()
        );
        assert!(agents::lookup("unknown-agent").is_none());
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
