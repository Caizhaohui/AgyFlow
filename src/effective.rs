//! Effective Configuration resolution and the frozen authorization predicate
//! (Schema §6–§7, Architecture §6–§7).
//!
//! The resolver is the only place that turns a parsed Profile into bindings.
//! It consumes the authoritative Registry and the embedded constraint set; it
//! never parses policy documents itself. `PolicyRef::new` is the only way to
//! carry a policy into `resolve`, and it refuses a policy whose validation did
//! not pass, so a caller cannot mint `AUTHORIZED` from an unvalidated one.
//! `resolve` derives the ROUTING baseline from the embedded contract itself, so
//! a caller cannot supply a baseline that disagrees with the validated policy.
//!
//! 4A-3.3 wires the CLI (`config validate`/`show`/`explain`). Two defensive
//! branches (`ROLE_BINDING_MISSING`, `FALLBACK_CHAIN_TOO_LONG`) are unreachable
//! for a Profile that `profile::parse` accepted; they stay so a future parser
//! change fails closed instead of panicking.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    agents::{self, Capability},
    constraints::Constraints,
    policy::{Baseline, Policy},
    profile::{self, Binding, ExecuteParams, Profile, Violation},
    registry::{self, Model, Registry},
};

/// `sha256("agyflow/effective-config/v1\0" || u64be(len(E)) || E)`.
const EFFECTIVE_DOMAIN: &[u8] = b"agyflow/effective-config/v1\0";
pub(crate) const EFFECTIVE_SCHEMA: &str = "agyflow.effective-config";
pub(crate) const EFFECTIVE_VERSION: u32 = 1;
const REDACTED_MODEL: &str = "[REDACTED_MODEL]";
const REDACTED_AGENT: &str = "[REDACTED_AGENT]";
const REDACTED_PROVIDER: &str = "[REDACTED_PROVIDER]";
const PROFILE_WINNER: &str = "PROFILE";
const BUILTIN_WINNER: &str = "BUILTIN";
const CLI_WINNER: &str = "CLI_OVERRIDE";

/// Whether `E` was resolved from the file document or from a diagnostic CLI
/// override. The value is part of `E`, so equal-valued overrides still produce
/// a different `effective_fingerprint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectiveOrigin {
    File,
    CliOverride,
}

impl EffectiveOrigin {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::File => "FILE",
            Self::CliOverride => CLI_WINNER,
        }
    }
}

/// The parts of an authoritative policy that `E` binds. Fields are private so
/// the only constructor is `new`, which refuses a policy that did not validate.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PolicyRef<'a> {
    version: &'a str,
    fingerprint: &'a str,
}

impl<'a> PolicyRef<'a> {
    /// `None` unless inspection passed, with a non-empty unpadded version and
    /// the 64 lowercase hex digits `policy::digest` emits. `Policy`'s decision
    /// fields are private, so in production every `&Policy` was built by
    /// `Policy::inspect`; these shape checks are defence in depth and the
    /// only way to exercise them is the crate's test builder.
    pub(crate) fn new(policy: &'a Policy) -> Option<Self> {
        let version = policy
            .version()
            .filter(|version| !version.is_empty() && version.trim() == *version)?;
        let fingerprint = policy.fingerprint()?;
        (policy.validation() == "PASS"
            && fingerprint.len() == 64
            && fingerprint
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
        .then_some(Self {
            version,
            fingerprint,
        })
    }
}

/// `E` is a fixed struct of strings, integers and string-keyed maps, so
/// serialisation cannot fail for a valid input. The `Result` keeps a future
/// change from silently fingerprinting an empty string.
#[derive(Debug)]
pub(crate) struct SerialisationError;

impl std::fmt::Display for SerialisationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("effective configuration could not be canonicalised")
    }
}

impl std::error::Error for SerialisationError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Limits {
    pub(crate) timeout_s: u32,
    pub(crate) max_attempts: u32,
    pub(crate) max_repair_rounds: u32,
    pub(crate) concurrency: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct EffectiveFallback {
    pub(crate) agent: String,
    pub(crate) provider: String,
    pub(crate) model: String,
    pub(crate) effort: Option<String>,
    pub(crate) required_capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Role {
    pub(crate) agent: String,
    pub(crate) provider: String,
    pub(crate) model: String,
    pub(crate) effort: Option<String>,
    pub(crate) timeout_s: u32,
    pub(crate) max_attempts: u32,
    pub(crate) max_repair_rounds: u32,
    pub(crate) concurrency: u32,
    pub(crate) required_capabilities: Vec<String>,
    pub(crate) fallbacks: Vec<EffectiveFallback>,
    pub(crate) binding_source: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ProfileRef {
    pub(crate) name: String,
    pub(crate) fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Versioned {
    pub(crate) version: String,
    pub(crate) fingerprint: String,
}

/// `effective` minus `fingerprint`, `fingerprint_input` and `provenance`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Effective {
    pub(crate) schema: &'static str,
    pub(crate) version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile: Option<ProfileRef>,
    pub(crate) policy: Versioned,
    pub(crate) constraints: Versioned,
    pub(crate) roles: BTreeMap<String, Role>,
    pub(crate) defaults: Limits,
    pub(crate) authorization: &'static str,
    pub(crate) origin: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Provenance {
    pub(crate) winner: &'static str,
    pub(crate) shadowed: Vec<&'static str>,
}

#[derive(Debug, Clone)]
pub(crate) struct EffectiveConfig {
    pub(crate) effective: Effective,
    /// Canonical JSON `E`, safe to echo as `fingerprint_input`.
    pub(crate) fingerprint_input: String,
    pub(crate) fingerprint: String,
    pub(crate) authorization: &'static str,
    pub(crate) violations: Vec<Violation>,
    pub(crate) provenance: BTreeMap<String, Provenance>,
}

/// Resolves one parsed Profile against the authoritative Registry and the
/// embedded constraint set. The ROUTING baseline is derived here from the
/// embedded contract, so a caller cannot pair a validated `PolicyRef` with a
/// baseline that disagrees with it; an unparsable contract yields an empty map
/// and therefore `NOT_AUTHORIZED`.
pub(crate) fn resolve(
    profile: &Profile,
    registry: &Registry,
    constraints: &Constraints,
    policy: PolicyRef<'_>,
) -> Result<EffectiveConfig, SerialisationError> {
    resolve_with(
        profile,
        registry,
        constraints,
        policy,
        EffectiveOrigin::File,
        &BTreeSet::new(),
        &BTreeMap::new(),
    )
}

/// `resolve` with an explicit origin and the set of overridden field paths.
/// The file entry point above keeps the origin `FILE` and no overrides, so the
/// headless resolver has exactly one implementation.
pub(crate) fn resolve_with(
    profile: &Profile,
    registry: &Registry,
    constraints: &Constraints,
    policy: PolicyRef<'_>,
    origin: EffectiveOrigin,
    overridden: &BTreeSet<String>,
    original_declared: &BTreeMap<String, bool>,
) -> Result<EffectiveConfig, SerialisationError> {
    let baseline = crate::policy::baseline().unwrap_or_default();
    let mut violations = Vec::new();
    let mut provenance = BTreeMap::new();
    let defaults = limits(&profile.defaults, constraints);
    for (field, declared) in [
        ("timeout_s", profile.defaults.timeout_s.is_some()),
        ("max_attempts", profile.defaults.max_attempts.is_some()),
        (
            "max_repair_rounds",
            profile.defaults.max_repair_rounds.is_some(),
        ),
        ("concurrency", profile.defaults.concurrency.is_some()),
    ] {
        provenance.insert(format!("defaults.{field}"), source(declared));
    }

    let mut roles = BTreeMap::new();
    for slot in profile::AUTHORIZED_SLOTS {
        let Some(binding) = profile.roles.get(slot) else {
            violations.push(violation("ROLE_BINDING_MISSING", format!("roles.{slot}")));
            continue;
        };
        let role_overridden = overridden.contains(&format!("roles.{slot}.model"))
            || overridden.contains(&format!("roles.{slot}.effort"));
        let role = resolve_role(
            slot,
            binding,
            registry,
            constraints,
            &defaults,
            baseline.get(slot),
            role_overridden,
            &mut violations,
        );
        for field in [
            "agent",
            "provider",
            "model",
            "effort",
            "timeout_s",
            "max_attempts",
            "max_repair_rounds",
            "concurrency",
            "required_capabilities",
            "fallbacks",
        ] {
            let base_declared = match field {
                "timeout_s" => binding
                    .params
                    .timeout_s
                    .or(profile.defaults.timeout_s)
                    .is_some(),
                "max_attempts" => binding
                    .params
                    .max_attempts
                    .or(profile.defaults.max_attempts)
                    .is_some(),
                "max_repair_rounds" => binding
                    .params
                    .max_repair_rounds
                    .or(profile.defaults.max_repair_rounds)
                    .is_some(),
                "concurrency" => binding
                    .params
                    .concurrency
                    .or(profile.defaults.concurrency)
                    .is_some(),
                "required_capabilities" => !binding.capabilities.is_empty(),
                "effort" => binding.effort.is_some(),
                "fallbacks" => !binding.fallbacks.is_empty(),
                _ => true,
            };
            let path = format!("roles.{slot}.{field}");
            // Overrides mutate the Profile before resolution; the shadow chain
            // must describe what the original file declared, not the mutated
            // value. Paths absent from the applied map are unmodified.
            let declared = original_declared
                .get(&path)
                .copied()
                .unwrap_or(base_declared);
            provenance.insert(
                path.clone(),
                source_with(declared, overridden.contains(&path)),
            );
        }
        // The baseline leaves `binding_source` as a resolver-owned field with
        // no provenance entry (explain falls back to BUILTIN). Only an
        // overridden role needs the explicit CLI attribution.
        if role_overridden {
            provenance.insert(
                format!("roles.{slot}.binding_source"),
                Provenance {
                    winner: CLI_WINNER,
                    shadowed: vec![PROFILE_WINNER],
                },
            );
        }
        roles.insert(slot.to_string(), role);
    }

    // The predicate is necessary; a clean binding is also required. Treating
    // any violation as `NOT_AUTHORIZED` can only under-claim, never widen the
    // authorized set.
    let authorized =
        violations.is_empty() && policy_permits(profile, registry, constraints, &baseline);
    let authorization = if authorized {
        "AUTHORIZED"
    } else {
        "NOT_AUTHORIZED"
    };
    if !authorized {
        violations.push(violation(
            "PROFILE_NOT_AUTHORIZED",
            "authorization".to_string(),
        ));
    }
    sort_violations(&mut violations);

    let effective = Effective {
        schema: EFFECTIVE_SCHEMA,
        version: EFFECTIVE_VERSION,
        profile: Some(ProfileRef {
            name: profile.name.clone(),
            fingerprint: profile::fingerprint(profile),
        }),
        policy: Versioned {
            version: policy.version.to_string(),
            fingerprint: policy.fingerprint.to_string(),
        },
        constraints: Versioned {
            version: crate::constraints::version().to_string(),
            fingerprint: crate::constraints::fingerprint().to_string(),
        },
        roles,
        defaults,
        authorization,
        origin: origin.as_str(),
    };
    let fingerprint_input = canonical(&effective)?;
    let fingerprint = fingerprint_of(&fingerprint_input);
    Ok(EffectiveConfig {
        effective,
        fingerprint_input,
        fingerprint,
        authorization,
        violations,
        provenance,
    })
}

fn limits(declared: &ExecuteParams, constraints: &Constraints) -> Limits {
    let [timeout_s, max_attempts, max_repair_rounds, concurrency] = constraints.limit_defaults();
    Limits {
        timeout_s: declared.timeout_s.unwrap_or(timeout_s),
        max_attempts: declared.max_attempts.unwrap_or(max_attempts),
        max_repair_rounds: declared.max_repair_rounds.unwrap_or(max_repair_rounds),
        concurrency: declared.concurrency.unwrap_or(concurrency),
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_role(
    slot: &str,
    binding: &Binding,
    registry: &Registry,
    constraints: &Constraints,
    defaults: &Limits,
    baseline: Option<&Baseline>,
    overridden: bool,
    violations: &mut Vec<Violation>,
) -> Role {
    let path = format!("roles.{slot}");
    let model = check_model(
        registry,
        &path,
        &binding.agent,
        &binding.provider,
        &binding.model,
        slot,
        false,
        violations,
    );
    let model_known = model.is_some();
    if let Some(model) = model {
        check_effort(
            model,
            &binding.agent,
            binding.effort.as_deref(),
            constraints.role_effort(slot),
            &path,
            violations,
        );
    }
    let capabilities = effective_capabilities(slot, &binding.capabilities);
    check_capabilities(&binding.agent, &capabilities, &path, violations);

    let expected = constraints.fallback_count(slot).unwrap_or(0);
    let expected_keys = baseline
        .map(|base| base.fallbacks.as_slice())
        .unwrap_or(&[]);
    if binding.fallbacks.len() > expected {
        violations.push(violation(
            "FALLBACK_CHAIN_TOO_LONG",
            format!("{path}.fallbacks"),
        ));
    } else if binding.fallbacks.len() != expected {
        violations.push(violation(
            "FALLBACK_UNAUTHORIZED",
            format!("{path}.fallbacks"),
        ));
    }
    let mut fallbacks = Vec::new();
    for (index, entry) in binding.fallbacks.iter().enumerate() {
        let entry_path = format!("{path}.fallbacks[{index}]");
        let Some(scope) = fallback_scope(slot, index) else {
            violations.push(violation("FALLBACK_UNAUTHORIZED", entry_path.clone()));
            continue;
        };
        if expected_keys
            .get(index)
            .is_none_or(|key| key != &entry.model)
        {
            violations.push(violation("FALLBACK_UNAUTHORIZED", entry_path.clone()));
        }
        let checked = check_model(
            registry,
            &entry_path,
            &entry.agent,
            &entry.provider,
            &entry.model,
            scope,
            true,
            violations,
        );
        if let Some(model) = checked {
            check_effort(
                model,
                &entry.agent,
                entry.effort.as_deref(),
                None,
                &entry_path,
                violations,
            );
        }
        let capabilities = effective_capabilities(slot, &entry.capabilities);
        check_capabilities(&entry.agent, &capabilities, &entry_path, violations);
        if slot == "R8_INDEPENDENT_REVIEWER" && entry.agent == "codex" {
            violations.push(violation(
                "REVIEWER_FALLBACK_MUST_BE_NON_GPT",
                format!("{entry_path}.agent"),
            ));
        }
        fallbacks.push(EffectiveFallback {
            agent: emit_agent(&entry.agent),
            provider: emit_provider(&entry.provider, checked),
            model: if checked.is_some() {
                entry.model.clone()
            } else {
                REDACTED_MODEL.to_string()
            },
            effort: entry.effort.clone(),
            required_capabilities: capabilities,
        });
    }

    Role {
        agent: emit_agent(&binding.agent),
        provider: emit_provider(&binding.provider, model),
        model: if model_known {
            binding.model.clone()
        } else {
            REDACTED_MODEL.to_string()
        },
        effort: binding.effort.clone(),
        timeout_s: binding.params.timeout_s.unwrap_or(defaults.timeout_s),
        max_attempts: binding.params.max_attempts.unwrap_or(defaults.max_attempts),
        max_repair_rounds: binding
            .params
            .max_repair_rounds
            .unwrap_or(defaults.max_repair_rounds),
        concurrency: binding.params.concurrency.unwrap_or(defaults.concurrency),
        required_capabilities: capabilities,
        fallbacks,
        binding_source: if overridden {
            CLI_WINNER
        } else {
            PROFILE_WINNER
        },
    }
}

/// Only a built-in Agent name is emit-able; anything else is user-controlled
/// text and must not be echoed (CLI contract §9).
fn emit_agent(agent: &str) -> String {
    if agents::lookup(agent).is_some() {
        agent.to_string()
    } else {
        REDACTED_AGENT.to_string()
    }
}

/// A Provider is emit-able only when the resolved Registry model names it.
fn emit_provider(provider: &str, model: Option<&Model>) -> String {
    if model.is_some_and(|model| model.provider.as_deref() == Some(provider)) {
        provider.to_string()
    } else {
        REDACTED_PROVIDER.to_string()
    }
}

/// Model, Agent, Provider, enablement, exclusion, identifier safety and the
/// `authorization_scope` assertion, in Schema §6 step 7 order.
#[allow(clippy::too_many_arguments)]
fn check_model<'a>(
    registry: &'a Registry,
    path: &str,
    agent: &str,
    provider: &str,
    key: &str,
    scope: &str,
    fallback: bool,
    violations: &mut Vec<Violation>,
) -> Option<&'a Model> {
    let Some(model) = registry.model(key) else {
        violations.push(violation("MODEL_UNKNOWN", format!("{path}.model")));
        return None;
    };
    if agents::lookup(agent).is_none() {
        violations.push(violation("AGENT_UNREGISTERED", format!("{path}.agent")));
    }
    if model.cli != agent {
        violations.push(violation("AGENT_CLI_MISMATCH", format!("{path}.agent")));
    }
    if model.provider.as_deref() != Some(provider) {
        violations.push(violation("PROVIDER_MISMATCH", format!("{path}.provider")));
    }
    if !model.enabled {
        violations.push(violation("MODEL_DISABLED", format!("{path}.model")));
    }
    if registry.is_excluded(model) {
        violations.push(violation("PROVIDER_EXCLUDED", format!("{path}.model")));
    }
    if !registry::safe_model_id(&model.model_id) {
        violations.push(violation("MODEL_ID_UNSAFE", format!("{path}.model")));
    }
    if !registry::is_authorized_for(model, scope) {
        violations.push(violation(
            "MODEL_NOT_AUTHORIZED_FOR_ROLE",
            format!("{path}.model"),
        ));
    }
    if fallback && !model.fallback_eligible {
        violations.push(violation("FALLBACK_UNAUTHORIZED", format!("{path}.model")));
    }
    Some(model)
}

/// E1 (supported effort), E2 (explicit effort needs `VERIFIED`) and E3
/// (mandated effort). E4 is satisfied by calling this per fallback.
fn check_effort(
    model: &Model,
    agent: &str,
    effort: Option<&str>,
    mandated: Option<&str>,
    path: &str,
    violations: &mut Vec<Violation>,
) {
    if let Some(effort) = effort {
        let supported = model.supported_efforts.iter().any(|value| value == effort);
        let explicit = model.default_effort == effort
            || agents::lookup(agent).is_some_and(|agent| agent.allows_explicit_effort());
        if !supported || !explicit {
            violations.push(violation("EFFORT_UNSUPPORTED", format!("{path}.effort")));
        }
    }
    if let Some(mandated) = mandated
        && effort != Some(mandated)
    {
        violations.push(violation(
            "EFFORT_CONSTRAINT_CONFLICT",
            format!("{path}.effort"),
        ));
    }
}

fn check_capabilities(
    agent: &str,
    capabilities: &[String],
    path: &str,
    violations: &mut Vec<Violation>,
) {
    let Some(agent) = agents::lookup(agent) else {
        return;
    };
    for capability in capabilities {
        match agent.capability(capability) {
            Some(Capability::Verified) => {}
            Some(Capability::Declared | Capability::Unverified) => violations.push(violation(
                "CAPABILITY_UNVERIFIED",
                format!("{path}.required_capabilities"),
            )),
            None => violations.push(violation(
                "CAPABILITY_MISSING",
                format!("{path}.required_capabilities"),
            )),
        }
    }
}

/// Default lower bounds from Schema §3.4.
fn effective_capabilities(slot: &str, declared: &[String]) -> Vec<String> {
    if !declared.is_empty() {
        return declared.to_vec();
    }
    match slot {
        "R3_PRIMARY_DEVELOPER" | "R4_SECONDARY_DEVELOPER" => {
            vec!["model_call".to_string(), "worktree_write".to_string()]
        }
        _ => vec!["model_call".to_string(), "read_only".to_string()],
    }
}

/// Schema §3.6.1 pseudo-slots. A fallback outside this table can never be
/// authorized.
fn fallback_scope(slot: &str, index: usize) -> Option<&'static str> {
    match (slot, index) {
        ("R3_PRIMARY_DEVELOPER", 0) => Some("R3_QUOTA_FALLBACK"),
        ("R3_PRIMARY_DEVELOPER", 1) => Some("R3_SECONDARY_QUOTA_FALLBACK"),
        ("R4_SECONDARY_DEVELOPER", 0) => Some("R4_QUOTA_FALLBACK"),
        ("R4_SECONDARY_DEVELOPER", 1) => Some("R4_SECONDARY_QUOTA_FALLBACK"),
        ("R8_INDEPENDENT_REVIEWER", 0) => Some("R8_INDEPENDENT_REVIEWER_FALLBACK"),
        _ => None,
    }
}

/// Schema §7.2, exactly as frozen: model, fallback key sequence, mandated
/// effort and Agent/Registry CLI equality for every authorized slot.
fn policy_permits(
    profile: &Profile,
    registry: &Registry,
    constraints: &Constraints,
    baseline: &BTreeMap<&'static str, Baseline>,
) -> bool {
    profile::AUTHORIZED_SLOTS.iter().all(|slot| {
        let Some(binding) = profile.roles.get(*slot) else {
            return false;
        };
        let Some(base) = baseline.get(*slot) else {
            return false;
        };
        let fallbacks: Vec<&str> = binding
            .fallbacks
            .iter()
            .map(|fallback| fallback.model.as_str())
            .collect();
        let expected: Vec<&str> = base.fallbacks.iter().map(String::as_str).collect();
        binding.model == base.primary
            && fallbacks == expected
            && constraints
                .role_effort(slot)
                .is_none_or(|effort| binding.effort.as_deref() == Some(effort))
            && registry
                .model(&binding.model)
                .map(|model| model.cli.as_str())
                == Some(binding.agent.as_str())
    })
}

fn source(declared: bool) -> Provenance {
    if declared {
        Provenance {
            winner: PROFILE_WINNER,
            shadowed: vec![BUILTIN_WINNER],
        }
    } else {
        Provenance {
            winner: BUILTIN_WINNER,
            shadowed: Vec::new(),
        }
    }
}

/// A CLI override shadows the file value; the shadow chain still lists what
/// the lower layers would have supplied, so explain output stays complete.
fn source_with(declared: bool, overridden: bool) -> Provenance {
    if !overridden {
        return source(declared);
    }
    Provenance {
        winner: CLI_WINNER,
        shadowed: if declared {
            vec![PROFILE_WINNER, BUILTIN_WINNER]
        } else {
            vec![BUILTIN_WINNER]
        },
    }
}

fn violation(code: &'static str, path: String) -> Violation {
    Violation { code, path }
}

/// Contract order: stage, then slot, then field, then code.
///
/// The stage is the code family, not the path, so a fallback entry's
/// `MODEL_UNKNOWN` sorts with the other model codes while its capability or
/// chain findings sort with their families. Schema §6 places effort and the
/// capability floor (step 8) before the fallback chain (step 9), so capability
/// ranks ahead of fallback here.
fn stage_rank(code: &str) -> u8 {
    match code {
        "ROLE_UNKNOWN" | "ROLE_NOT_AUTHORIZED" | "ROLE_BINDING_MISSING" => 0,
        "MODEL_UNKNOWN"
        | "AGENT_UNREGISTERED"
        | "AGENT_CLI_MISMATCH"
        | "PROVIDER_MISMATCH"
        | "MODEL_DISABLED"
        | "PROVIDER_EXCLUDED"
        | "MODEL_ID_UNSAFE"
        | "MODEL_NOT_AUTHORIZED_FOR_ROLE"
        | "MODEL_DUPLICATE_BINDING" => 1,
        "EFFORT_UNSUPPORTED" | "EFFORT_CONSTRAINT_CONFLICT" => 2,
        "CAPABILITY_MISSING" | "CAPABILITY_UNVERIFIED" => 3,
        "FALLBACK_CHAIN_TOO_LONG"
        | "FALLBACK_UNAUTHORIZED"
        | "FALLBACK_DUPLICATE"
        | "REVIEWER_FALLBACK_MUST_BE_NON_GPT" => 4,
        "TIMEOUT_OUT_OF_RANGE" | "BUDGET_EXCEEDS_CEILING" | "CONCURRENCY_EXCEEDS_CEILING" => 5,
        _ => 6,
    }
}

fn sort_violations(violations: &mut [Violation]) {
    violations.sort_by(|a, b| {
        let slot_rank = |path: &str| {
            profile::AUTHORIZED_SLOTS
                .iter()
                .position(|slot| path.starts_with(&format!("roles.{slot}")))
                .unwrap_or(profile::AUTHORIZED_SLOTS.len())
        };
        stage_rank(a.code)
            .cmp(&stage_rank(b.code))
            .then_with(|| slot_rank(&a.path).cmp(&slot_rank(&b.path)))
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.code.cmp(b.code))
    });
}

fn canonical(effective: &Effective) -> Result<String, SerialisationError> {
    serde_json::to_value(effective)
        .and_then(|value| serde_json::to_string(&value))
        .map_err(|_| SerialisationError)
}

fn fingerprint_of(input: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(EFFECTIVE_DOMAIN);
    digest.update((input.len() as u64).to_be_bytes());
    digest.update(input.as_bytes());
    hex(&digest.finalize())
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constraints;

    const REGISTRY: &str = r#"
schema: v4.model-registry
version: 2
models:
  agy_gemini_hydrogen_medium:
    cli: agy
    provider: antigravity
    model_id: gemini-4-hydrogen-medium
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R0_CONTROLLER]
  codex_gpt_6_2_astra:
    cli: codex
    provider: chatgpt-plus
    model_id: gpt-6.2-astra
    default_effort: high
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R2_ARCHITECT]
  opencode_glm_5_4:
    cli: opencode
    provider: zhipuai-coding-plan
    model_id: glm-5.4
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R3_PRIMARY_DEVELOPER]
  opencode_glm_5_3_flash:
    cli: opencode
    provider: zhipuai-coding-plan
    model_id: glm-5.3-flash
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R4_SECONDARY_DEVELOPER]
  opencode_gemini_4_hydrogen:
    cli: opencode
    provider: google
    model_id: gemini-4-hydrogen
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: true
    authorization_scope: [R3_QUOTA_FALLBACK, R4_QUOTA_FALLBACK]
  opencode_deepseek_flash:
    cli: opencode
    provider: deepseek
    model_id: deepseek-flash
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: true
    authorization_scope: [R3_SECONDARY_QUOTA_FALLBACK, R4_SECONDARY_QUOTA_FALLBACK]
  agy_gemini_neon_high:
    cli: agy
    provider: antigravity
    model_id: gemini-4-neon-high
    default_effort: high
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: true
    authorization_scope: [R7_SCIENTIFIC_ANALYST, R8_INDEPENDENT_REVIEWER_FALLBACK]
  codex_gpt_6_2_sol:
    cli: codex
    provider: chatgpt-plus
    model_id: gpt-6.2-sol
    default_effort: high
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R8_INDEPENDENT_REVIEWER]
excluded_providers:
  - provider: "cursor/*"
"#;

    const PROFILE: &str = r#"
schema = "agyflow.profile"
version = 1
name = "standard"
description = "resolver fixture"

[roles.R0_CONTROLLER]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_hydrogen_medium"
effort = "medium"

[roles.R2_ARCHITECT]
agent = "codex"
provider = "chatgpt-plus"
model = "codex_gpt_6_2_astra"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[roles.R3_PRIMARY_DEVELOPER]
agent = "opencode"
provider = "zhipuai-coding-plan"
model = "opencode_glm_5_4"

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "google"
model = "opencode_gemini_4_hydrogen"

[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "deepseek"
model = "opencode_deepseek_flash"

[roles.R4_SECONDARY_DEVELOPER]
agent = "opencode"
provider = "zhipuai-coding-plan"
model = "opencode_glm_5_3_flash"

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "google"
model = "opencode_gemini_4_hydrogen"

[[roles.R4_SECONDARY_DEVELOPER.fallbacks]]
agent = "opencode"
provider = "deepseek"
model = "opencode_deepseek_flash"

[roles.R7_SCIENTIFIC_ANALYST]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_neon_high"
effort = "high"

[roles.R8_INDEPENDENT_REVIEWER]
agent = "codex"
provider = "chatgpt-plus"
model = "codex_gpt_6_2_sol"
effort = "high"
required_capabilities = ["model_call", "read_only", "effort_control"]

[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]
agent = "agy"
provider = "antigravity"
model = "agy_gemini_neon_high"
effort = "high"
"#;

    fn registry() -> Registry {
        registry::parse(REGISTRY).expect("registry fixture must parse")
    }

    fn constraints() -> Constraints {
        constraints::load().expect("embedded constraints must load")
    }

    fn profile(doc: &str) -> Profile {
        profile::parse(doc, Some("standard")).expect("profile fixture must parse")
    }

    fn validated_policy(fingerprint: &str) -> Policy {
        Policy::fixture_with(Some("4.2"), Some(fingerprint), "PASS")
    }

    fn validate(policy: &Policy) -> PolicyRef<'_> {
        PolicyRef::new(policy).expect("validated policy")
    }

    fn resolve_profile(doc: &str, registry: &Registry) -> EffectiveConfig {
        let constraints = constraints();
        let policy = validated_policy(&"a".repeat(64));
        resolve(&profile(doc), registry, &constraints, validate(&policy))
            .expect("effective configuration must serialise")
    }

    fn recompute(input: &str) -> String {
        let mut digest = Sha256::new();
        digest.update(EFFECTIVE_DOMAIN);
        digest.update((input.len() as u64).to_be_bytes());
        digest.update(input.as_bytes());
        hex(&digest.finalize())
    }

    fn codes(config: &EffectiveConfig) -> Vec<&'static str> {
        config
            .violations
            .iter()
            .map(|violation| violation.code)
            .collect()
    }

    #[test]
    fn a_profile_equal_to_the_routing_is_authorized_and_stable() {
        let registry = registry();
        let config = resolve_profile(PROFILE, &registry);
        assert!(config.violations.is_empty(), "{:?}", config.violations);
        assert_eq!(config.authorization, "AUTHORIZED");
        assert_eq!(config.effective.roles.len(), 6);

        let developer = &config.effective.roles["R3_PRIMARY_DEVELOPER"];
        assert_eq!(developer.model, "opencode_glm_5_4");
        assert_eq!(developer.effort, None);
        assert_eq!(developer.timeout_s, 1800);
        assert_eq!(
            developer.required_capabilities,
            ["model_call", "worktree_write"]
        );
        assert_eq!(
            developer
                .fallbacks
                .iter()
                .map(|fallback| fallback.model.as_str())
                .collect::<Vec<_>>(),
            ["opencode_gemini_4_hydrogen", "opencode_deepseek_flash"]
        );
        assert_eq!(config.effective.defaults.timeout_s, 1800);
        assert_eq!(config.effective.defaults.concurrency, 1);
        assert_eq!(
            config.effective.constraints.fingerprint,
            constraints::fingerprint()
        );

        assert_eq!(config.fingerprint, recompute(&config.fingerprint_input));
        assert!(!config.fingerprint_input.contains("provenance"));
        assert!(!config.fingerprint_input.contains("fingerprint_input"));
        assert_eq!(config.effective.authorization, config.authorization);
        assert!(!config.fingerprint_input.contains(": "));
        assert!(!config.fingerprint_input.contains('\n'));
        assert_eq!(
            config.provenance["roles.R3_PRIMARY_DEVELOPER.model"].winner,
            "PROFILE"
        );
        assert_eq!(config.provenance["defaults.timeout_s"].winner, "BUILTIN");
        // Undeclared effort/fallbacks are constraints defaults, not Profile
        // declarations: R3 declares no effort and R0 declares no fallback.
        assert_eq!(
            config.provenance["roles.R3_PRIMARY_DEVELOPER.effort"].winner,
            "BUILTIN"
        );
        assert!(
            config.provenance["roles.R3_PRIMARY_DEVELOPER.effort"]
                .shadowed
                .is_empty()
        );
        assert_eq!(
            config.provenance["roles.R0_CONTROLLER.fallbacks"].winner,
            "BUILTIN"
        );
        assert!(
            config.provenance["roles.R0_CONTROLLER.fallbacks"]
                .shadowed
                .is_empty()
        );
        assert_eq!(
            config.provenance["roles.R8_INDEPENDENT_REVIEWER.fallbacks"].winner,
            "PROFILE"
        );
        assert_eq!(
            config.provenance["roles.R8_INDEPENDENT_REVIEWER.fallbacks"].shadowed,
            vec!["BUILTIN"]
        );
    }

    #[test]
    fn unregistered_models_are_redacted_from_the_effective_config() {
        let registry = registry();
        let doc = PROFILE.replace(
            "model = \"opencode_glm_5_4\"",
            "model = \"attacker/sk_live_secret\"",
        );
        assert_ne!(doc, PROFILE);
        let config = resolve_profile(&doc, &registry);
        assert!(codes(&config).contains(&"MODEL_UNKNOWN"));
        assert!(!config.fingerprint_input.contains("attacker/sk_live_secret"));
        assert!(config.fingerprint_input.contains(REDACTED_MODEL));
        assert_eq!(
            config.effective.roles["R3_PRIMARY_DEVELOPER"].model,
            REDACTED_MODEL
        );
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn a_codex_reviewer_fallback_is_rejected() {
        let registry = registry();
        let doc = PROFILE.replace(
            "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"",
            "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"codex\"",
        );
        assert_ne!(doc, PROFILE);
        let config = resolve_profile(&doc, &registry);
        // The fallback key and provider still match, so the reviewer rule is
        // the only role-specific finding; the Agent/CLI mismatch is separate.
        assert_eq!(
            codes(&config),
            vec![
                "AGENT_CLI_MISMATCH",
                "REVIEWER_FALLBACK_MUST_BE_NON_GPT",
                "PROFILE_NOT_AUTHORIZED"
            ]
        );
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn the_policy_reference_requires_a_passed_validation() {
        let good = "a".repeat(64);
        assert!(PolicyRef::new(&validated_policy(&good)).is_some());
        // A failed inspection can never authorize, whatever the report says.
        assert!(PolicyRef::new(&Policy::fixture_with(Some("4.2"), Some(&good), "FAIL")).is_none());
        assert!(PolicyRef::new(&Policy::fixture_with(None, Some(&good), "PASS")).is_none());
        assert!(PolicyRef::new(&Policy::fixture_with(Some(""), Some(&good), "PASS")).is_none());
        assert!(
            PolicyRef::new(&Policy::fixture_with(Some(" 4.2 "), Some(&good), "PASS")).is_none()
        );
        assert!(PolicyRef::new(&Policy::fixture_with(Some("4.2"), None, "PASS")).is_none());

        assert!(PolicyRef::new(&validated_policy("")).is_none());
        assert!(PolicyRef::new(&validated_policy(&"A".repeat(64))).is_none());
        assert!(PolicyRef::new(&validated_policy(&"a".repeat(63))).is_none());
        assert!(PolicyRef::new(&validated_policy(&format!(" {}", "a".repeat(63)))).is_none());
    }

    #[test]
    fn undeclared_effort_and_fallbacks_are_not_profile_wins() {
        let registry = registry();
        let config = resolve_profile(PROFILE, &registry);
        // R3 declares no effort and R0 no fallback, so the constraint's value
        // wins and nothing is shadowed.
        assert_eq!(
            config.provenance["roles.R3_PRIMARY_DEVELOPER.effort"].winner,
            "BUILTIN"
        );
        assert!(
            config.provenance["roles.R3_PRIMARY_DEVELOPER.effort"]
                .shadowed
                .is_empty()
        );
        assert_eq!(
            config.provenance["roles.R0_CONTROLLER.fallbacks"].winner,
            "BUILTIN"
        );
        // R3 declares both fallbacks, so the Profile wins and shadows BUILTIN.
        assert_eq!(
            config.provenance["roles.R3_PRIMARY_DEVELOPER.fallbacks"].winner,
            "PROFILE"
        );
        assert_eq!(
            config.provenance["roles.R3_PRIMARY_DEVELOPER.fallbacks"].shadowed,
            vec!["BUILTIN"]
        );
    }

    #[test]
    fn an_unregistered_agent_and_provider_are_redacted_too() {
        let registry = registry();
        let doc = PROFILE
            .replace(
                "[roles.R3_PRIMARY_DEVELOPER]\nagent = \"opencode\"",
                "[roles.R3_PRIMARY_DEVELOPER]\nagent = \"sk_live_secret\"",
            )
            .replace(
                "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"\nprovider = \"antigravity\"",
                "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"\nprovider = \"sk_live_fallback\"",
            )
            .replace(
                "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"",
                "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"attacker/sk_live_fallback_model\"",
            );
        assert_ne!(doc, PROFILE);
        let config = resolve_profile(&doc, &registry);
        assert!(codes(&config).contains(&"AGENT_UNREGISTERED"));
        assert!(codes(&config).contains(&"PROVIDER_MISMATCH"));
        assert!(codes(&config).contains(&"MODEL_UNKNOWN"));
        assert!(!config.fingerprint_input.contains("sk_live_secret"));
        assert!(!config.fingerprint_input.contains("sk_live_fallback"));
        assert!(!config.fingerprint_input.contains("sk_live_fallback_model"));
        assert_eq!(
            config.effective.roles["R3_PRIMARY_DEVELOPER"].fallbacks[0].model,
            REDACTED_MODEL
        );
        assert!(config.fingerprint_input.contains(REDACTED_AGENT));
        assert!(config.fingerprint_input.contains(REDACTED_PROVIDER));
        assert_eq!(
            config.effective.roles["R3_PRIMARY_DEVELOPER"].agent,
            REDACTED_AGENT
        );
        assert_eq!(
            config.effective.roles["R8_INDEPENDENT_REVIEWER"].fallbacks[0].provider,
            REDACTED_PROVIDER
        );
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn the_effective_shape_omits_an_absent_profile() {
        let registry = registry();
        let mut config = resolve_profile(PROFILE, &registry);
        config.effective.profile = None;
        let input = canonical(&config.effective).expect("canonical");
        assert!(!input.contains("\"profile\""));
        assert!(input.starts_with("{\"authorization\":"));
    }

    #[test]
    fn excluded_models_and_unsafe_identifiers_are_rejected() {
        let registry = registry::parse(
            &REGISTRY.replace("- provider: \"cursor/*\"", "- provider: \"deepseek-flash\""),
        )
        .expect("registry");
        let config = resolve_profile(PROFILE, &registry);
        assert!(codes(&config).contains(&"PROVIDER_EXCLUDED"));
        assert_eq!(config.authorization, "NOT_AUTHORIZED");

        let registry =
            registry::parse(&REGISTRY.replace("model_id: glm-5.4", "model_id: sk-live-secret"))
                .expect("registry");
        let config = resolve_profile(PROFILE, &registry);
        assert!(codes(&config).contains(&"MODEL_ID_UNSAFE"));
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn a_different_fallback_order_is_not_authorized() {
        let registry = registry();
        let swapped = PROFILE
            .replace(
                "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"\n\n[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"deepseek\"\nmodel = \"opencode_deepseek_flash\"",
                "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"deepseek\"\nmodel = \"opencode_deepseek_flash\"\n\n[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"",
            );
        assert_ne!(swapped, PROFILE);
        let config = resolve_profile(&swapped, &registry);
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
        assert!(codes(&config).contains(&"FALLBACK_UNAUTHORIZED"));
        // Order is data, not presentation: it changes `E`.
        let original = resolve_profile(PROFILE, &registry);
        assert_ne!(original.fingerprint, config.fingerprint);
    }

    #[test]
    fn a_mandated_effort_must_be_declared_exactly() {
        // Raise the model default so E2 passes and only E3 can fail.
        let registry = registry::parse(
            &REGISTRY.replace(
                "default_effort: medium\n    supported_efforts: [low, medium, high]\n    enabled: true\n    fallback_eligible: false\n    authorization_scope: [R0_CONTROLLER]",
                "default_effort: high\n    supported_efforts: [high]\n    enabled: true\n    fallback_eligible: false\n    authorization_scope: [R0_CONTROLLER]",
            ),
        )
        .expect("registry");
        let config = resolve_profile(
            &PROFILE.replace(
                "model = \"agy_gemini_hydrogen_medium\"\neffort = \"medium\"",
                "model = \"agy_gemini_hydrogen_medium\"\neffort = \"high\"",
            ),
            &registry,
        );
        assert!(codes(&config).contains(&"EFFORT_CONSTRAINT_CONFLICT"));
        assert!(!codes(&config).contains(&"EFFORT_UNSUPPORTED"));
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn explicit_effort_requires_a_verified_agent() {
        let registry = registry();
        let doc = PROFILE.replace(
            "model = \"opencode_glm_5_4\"",
            "model = \"opencode_glm_5_4\"\neffort = \"high\"",
        );
        let config = resolve_profile(&doc, &registry);
        assert!(codes(&config).contains(&"EFFORT_UNSUPPORTED"));
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn an_unsupported_mandated_effort_fails_e1_only() {
        // The Architect keeps its mandated `high` and its model default, but
        // the model no longer advertises support for it, so only E1 can fail.
        let registry = registry::parse(&REGISTRY.replace(
            "  codex_gpt_6_2_astra:\n    cli: codex\n    provider: chatgpt-plus\n    model_id: gpt-6.2-astra\n    default_effort: high\n    supported_efforts: [low, medium, high]",
            "  codex_gpt_6_2_astra:\n    cli: codex\n    provider: chatgpt-plus\n    model_id: gpt-6.2-astra\n    default_effort: high\n    supported_efforts: [low, medium]",
        ))
        .expect("registry");
        let config = resolve_profile(PROFILE, &registry);
        assert!(codes(&config).contains(&"EFFORT_UNSUPPORTED"));
        assert!(!codes(&config).contains(&"EFFORT_CONSTRAINT_CONFLICT"));
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn capability_gaps_are_reported_per_slot() {
        let registry = registry();
        // Both Schema §3.8 capabilities that no built-in Agent verifies must
        // block the slot through the resolver, not only in the frozen table.
        for capability in ["session_ref", "tool_permissions"] {
            let doc = PROFILE.replace(
                "model = \"opencode_glm_5_4\"",
                &format!(
                    "model = \"opencode_glm_5_4\"\nrequired_capabilities = [\"model_call\", \"{capability}\"]"
                ),
            );
            let config = resolve_profile(&doc, &registry);
            let paths: Vec<&str> = config
                .violations
                .iter()
                .filter(|violation| violation.code == "CAPABILITY_UNVERIFIED")
                .map(|violation| violation.path.as_str())
                .collect();
            assert!(
                paths.contains(&"roles.R3_PRIMARY_DEVELOPER.required_capabilities"),
                "{capability}: {paths:?}"
            );
            assert_eq!(config.authorization, "NOT_AUTHORIZED", "{capability}");
        }
    }

    #[test]
    fn fallback_candidates_must_be_eligible() {
        let registry = registry::parse(&REGISTRY.replace(
            "model_id: gemini-4-hydrogen\n    default_effort: medium\n    supported_efforts: [low, medium, high]\n    enabled: true\n    fallback_eligible: true",
            "model_id: gemini-4-hydrogen\n    default_effort: medium\n    supported_efforts: [low, medium, high]\n    enabled: true\n    fallback_eligible: false",
        ))
        .expect("registry");
        let config = resolve_profile(PROFILE, &registry);
        assert!(codes(&config).contains(&"FALLBACK_UNAUTHORIZED"));
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn a_fallback_is_held_to_the_same_identifier_rules() {
        let registry = registry::parse(&REGISTRY.replace(
            "model_id: gemini-4-hydrogen\n",
            "model_id: sk-live-secret\n",
        ))
        .expect("registry");
        let config = resolve_profile(PROFILE, &registry);
        let path = config
            .violations
            .iter()
            .find(|violation| violation.code == "MODEL_ID_UNSAFE")
            .map(|violation| violation.path.as_str())
            .unwrap_or_default();
        assert_eq!(path, "roles.R3_PRIMARY_DEVELOPER.fallbacks[0].model");
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn every_mandated_slot_rejects_a_different_supported_effort() {
        // Architect and Reviewer declare an explicit value their VERIFIED Agent
        // is allowed to request, so only the mandated value can fail.
        let registry = registry();
        for (from, to) in [
            (
                "model = \"codex_gpt_6_2_astra\"\neffort = \"high\"",
                "model = \"codex_gpt_6_2_astra\"\neffort = \"medium\"",
            ),
            (
                "model = \"codex_gpt_6_2_sol\"\neffort = \"high\"",
                "model = \"codex_gpt_6_2_sol\"\neffort = \"medium\"",
            ),
        ] {
            let doc = PROFILE.replace(from, to);
            assert_ne!(doc, PROFILE);
            let config = resolve_profile(&doc, &registry);
            assert!(
                codes(&config).contains(&"EFFORT_CONSTRAINT_CONFLICT"),
                "{to}"
            );
            assert!(!codes(&config).contains(&"EFFORT_UNSUPPORTED"), "{to}");
            assert_eq!(config.authorization, "NOT_AUTHORIZED");
        }

        // The Scientist model default is lowered so the declaration is
        // explicit-default and only the mandated value can fail.
        let registry = registry::parse(&REGISTRY.replace(
            "model_id: gemini-4-neon-high\n    default_effort: high",
            "model_id: gemini-4-neon-high\n    default_effort: medium",
        ))
        .expect("registry");
        // The same model is the Reviewer fallback, so its declaration is
        // lowered too; only the Scientist mandated value may fail.
        let doc = PROFILE
            .replace(
                "[roles.R7_SCIENTIFIC_ANALYST]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_neon_high\"\neffort = \"high\"",
                "[roles.R7_SCIENTIFIC_ANALYST]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_neon_high\"\neffort = \"medium\"",
            )
            .replace(
                "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_neon_high\"\neffort = \"high\"",
                "[[roles.R8_INDEPENDENT_REVIEWER.fallbacks]]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_neon_high\"\neffort = \"medium\"",
            );
        assert_ne!(doc, PROFILE);
        let config = resolve_profile(&doc, &registry);
        assert!(codes(&config).contains(&"EFFORT_CONSTRAINT_CONFLICT"));
        assert!(!codes(&config).contains(&"EFFORT_UNSUPPORTED"));
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn a_declared_agent_cannot_satisfy_effort_control() {
        let registry = registry();
        let doc = PROFILE.replace(
            "[roles.R7_SCIENTIFIC_ANALYST]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_neon_high\"\neffort = \"high\"",
            "[roles.R7_SCIENTIFIC_ANALYST]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_neon_high\"\neffort = \"high\"\nrequired_capabilities = [\"model_call\", \"read_only\", \"effort_control\"]",
        );
        assert_ne!(doc, PROFILE);
        let config = resolve_profile(&doc, &registry);
        let path = config
            .violations
            .iter()
            .find(|violation| violation.code == "CAPABILITY_UNVERIFIED")
            .map(|violation| violation.path.as_str())
            .unwrap_or_default();
        assert_eq!(path, "roles.R7_SCIENTIFIC_ANALYST.required_capabilities");
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn an_empty_baseline_never_authorizes() {
        let registry = registry();
        let constraints = constraints();
        assert!(!policy_permits(
            &profile(PROFILE),
            &registry,
            &constraints,
            &BTreeMap::new()
        ));
    }

    #[test]
    fn fallback_scope_is_a_pseudo_slot_assertion() {
        let registry = registry::parse(&REGISTRY.replace(
            "authorization_scope: [R7_SCIENTIFIC_ANALYST, R8_INDEPENDENT_REVIEWER_FALLBACK]",
            "authorization_scope: [R7_SCIENTIFIC_ANALYST]",
        ))
        .expect("registry");
        let config = resolve_profile(PROFILE, &registry);
        assert!(codes(&config).contains(&"MODEL_NOT_AUTHORIZED_FOR_ROLE"));
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn provider_and_agent_assertions_fail_closed() {
        let registry = registry();
        let doc = PROFILE.replace(
            "provider = \"chatgpt-plus\"\nmodel = \"codex_gpt_6_2_astra\"",
            "provider = \"openai\"\nmodel = \"codex_gpt_6_2_astra\"",
        );
        let config = resolve_profile(&doc, &registry);
        assert!(codes(&config).contains(&"PROVIDER_MISMATCH"));

        let doc = PROFILE.replace(
            "agent = \"codex\"\nprovider = \"chatgpt-plus\"\nmodel = \"codex_gpt_6_2_astra\"",
            "agent = \"opencode\"\nprovider = \"chatgpt-plus\"\nmodel = \"codex_gpt_6_2_astra\"",
        );
        let config = resolve_profile(&doc, &registry);
        assert!(codes(&config).contains(&"AGENT_CLI_MISMATCH"));
    }

    #[test]
    fn unknown_models_and_disabled_models_are_rejected() {
        let registry = registry();
        let doc = PROFILE.replace(
            "model = \"opencode_glm_5_3_flash\"",
            "model = \"opencode_missing\"",
        );
        let config = resolve_profile(&doc, &registry);
        assert!(codes(&config).contains(&"MODEL_UNKNOWN"));

        // A raw model identifier is not a Registry key.
        let raw = PROFILE.replace("model = \"opencode_glm_5_4\"", "model = \"glm-5.4\"");
        assert_ne!(raw, PROFILE);
        assert!(codes(&resolve_profile(&raw, &registry)).contains(&"MODEL_UNKNOWN"));

        let registry = registry::parse(
            &REGISTRY.replace(
                "model_id: glm-5.4\n    default_effort: medium\n    supported_efforts: [low, medium, high]\n    enabled: true",
                "model_id: glm-5.4\n    default_effort: medium\n    supported_efforts: [low, medium, high]\n    enabled: false",
            ),
        )
        .expect("registry");
        let config = resolve_profile(PROFILE, &registry);
        assert!(codes(&config).contains(&"MODEL_DISABLED"));
    }

    #[test]
    fn execution_parameters_and_policy_change_the_fingerprint() {
        let registry = registry();
        let original = resolve_profile(PROFILE, &registry);
        let tightened = resolve_profile(
            &PROFILE.replace(
                "description = \"resolver fixture\"",
                "description = \"resolver fixture\"\n\n[defaults]\ntimeout_s = 60",
            ),
            &registry,
        );
        assert_eq!(tightened.effective.defaults.timeout_s, 60);
        assert_eq!(
            tightened.effective.roles["R7_SCIENTIFIC_ANALYST"].timeout_s,
            60
        );
        assert_ne!(original.fingerprint, tightened.fingerprint);
        assert_eq!(
            tightened.fingerprint,
            recompute(&tightened.fingerprint_input)
        );

        let constraints = constraints();
        let policy = validated_policy(&"b".repeat(64));
        let other = resolve(
            &profile(PROFILE),
            &registry,
            &constraints,
            validate(&policy),
        )
        .expect("effective configuration must serialise");
        assert_eq!(tightened.authorization, "AUTHORIZED");
        assert_eq!(other.authorization, "AUTHORIZED");
        assert_ne!(original.fingerprint, other.fingerprint);
        // `P` does not contain policy, so the Profile fingerprint is stable.
        assert_eq!(
            original.effective.profile.as_ref().map(|p| &p.fingerprint),
            other.effective.profile.as_ref().map(|p| &p.fingerprint)
        );
    }
}
