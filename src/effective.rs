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
    authorization::{Context, RecordSnapshot, RecordSummary},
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
    /// Whether the final effective binding passed Schema §6 steps 1–10
    /// (E1–E5 and M1–M10); record/authorization gate failures are separate.
    pub(crate) validation_pass: bool,
    /// Unique contributing authorization record, if any. It is an envelope
    /// field and never enters `E` or its fingerprint.
    pub(crate) authorization_record: Option<RecordSummary>,
    pub(crate) violations: Vec<Violation>,
    pub(crate) provenance: BTreeMap<String, Provenance>,
}

/// Resolves one parsed Profile against the authoritative Registry and the
/// embedded constraint set. The ROUTING baseline is derived here from the
/// embedded contract, so a caller cannot pair a validated `PolicyRef` with a
/// baseline that disagrees with it; an unparsable contract yields an empty map
/// and therefore `NOT_AUTHORIZED`.
#[cfg(test)]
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

/// Record-aware resolver for callers without CLI overrides (`profiles list`).
pub(crate) fn resolve_authorized(
    profile: &Profile,
    registry: &Registry,
    constraints: &Constraints,
    policy: PolicyRef<'_>,
    context: &Context,
) -> Result<EffectiveConfig, SerialisationError> {
    resolve_with_context(
        profile,
        registry,
        constraints,
        policy,
        EffectiveOrigin::File,
        &BTreeSet::new(),
        &BTreeMap::new(),
        Some(context),
    )
}

/// `resolve` with an explicit origin and the set of overridden field paths.
/// The file entry point above keeps the origin `FILE` and no overrides, so the
/// headless resolver has exactly one implementation.
#[cfg(test)]
pub(crate) fn resolve_with(
    profile: &Profile,
    registry: &Registry,
    constraints: &Constraints,
    policy: PolicyRef<'_>,
    origin: EffectiveOrigin,
    overridden: &BTreeSet<String>,
    original_declared: &BTreeMap<String, bool>,
) -> Result<EffectiveConfig, SerialisationError> {
    resolve_with_context(
        profile,
        registry,
        constraints,
        policy,
        origin,
        overridden,
        original_declared,
        None,
    )
}

/// Resolver entry point used by the CLI. `context` carries the single
/// authorization-record snapshot read for this command (or `None` for the
/// record-free unit-test entry points).
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_with_context(
    profile: &Profile,
    registry: &Registry,
    constraints: &Constraints,
    policy: PolicyRef<'_>,
    origin: EffectiveOrigin,
    overridden: &BTreeSet<String>,
    original_declared: &BTreeMap<String, bool>,
    context: Option<&Context>,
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

    // Final effective-binding M1/M3/M7 checks. Records only replace the
    // per-slot primary-model equality and never relax these constraints.
    if let Some(controller) = roles.get("R0_CONTROLLER") {
        if controller.agent != constraints.controller_agent() {
            violations.push(violation(
                "CONTROLLER_EXCLUSIVITY_VIOLATION",
                "roles.R0_CONTROLLER.agent".to_string(),
            ));
        }
        if !controller.fallbacks.is_empty() {
            violations.push(violation(
                "CONTROLLER_FALLBACK_FORBIDDEN",
                "roles.R0_CONTROLLER.fallbacks".to_string(),
            ));
        }
    }
    if let Some(reviewer) = roles.get("R8_INDEPENDENT_REVIEWER") {
        let shares_agent = ["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"]
            .iter()
            .filter_map(|slot| roles.get(*slot))
            .any(|developer| developer.agent == reviewer.agent);
        let pinned_agent = reviewer.agent == constraints.reviewer_agent();
        if !pinned_agent || shares_agent {
            violations.push(violation(
                "REVIEWER_NOT_INDEPENDENT",
                "roles.R8_INDEPENDENT_REVIEWER.agent".to_string(),
            ));
        }
    }
    if let Some(scientist) = roles.get("R7_SCIENTIFIC_ANALYST")
        && !scientist.fallbacks.is_empty()
    {
        violations.push(violation(
            "ESCALATION_FORBIDDEN",
            "roles.R7_SCIENTIFIC_ANALYST.fallbacks".to_string(),
        ));
    }
    // V4.2 reserves the second developer fallback key for fallback use only.
    let secondary_fallback = constraints
        .developer_fallback_models()
        .get(1)
        .map(String::as_str);
    for slot in profile::AUTHORIZED_SLOTS {
        let Some(role) = roles.get(slot) else {
            continue;
        };
        if Some(role.model.as_str()) == secondary_fallback {
            let path = format!("roles.{slot}.model");
            if !violations
                .iter()
                .any(|item| item.code == "MODEL_NOT_AUTHORIZED_FOR_ROLE" && item.path == path)
            {
                violations.push(violation("MODEL_NOT_AUTHORIZED_FOR_ROLE", path));
            }
        }
    }
    // Schema §8.1: primary bindings must be unique across authorized roles,
    // judged by the Registry execution identity (CLI, provider, raw model_id)
    // rather than only the Registry key so aliases cannot duplicate a route.
    let mut primary_bindings = BTreeSet::new();
    for slot in profile::AUTHORIZED_SLOTS {
        let Some(role) = roles.get(slot) else {
            continue;
        };
        if role.model == REDACTED_MODEL
            || role.agent == REDACTED_AGENT
            || role.provider == REDACTED_PROVIDER
        {
            continue;
        }
        let Some(binding) = execution_binding(registry, &role.model) else {
            continue;
        };
        if !primary_bindings.insert(binding) {
            violations.push(violation(
                "MODEL_DUPLICATE_BINDING",
                format!("roles.{slot}.model"),
            ));
        }
    }
    // Final fallback uniqueness by execution identity: an override, record, or
    // Registry alias must not duplicate the primary or another fallback.
    for (slot, role) in &roles {
        let primary = execution_binding(registry, &role.model);
        let mut seen = BTreeSet::new();
        let duplicate = role.fallbacks.iter().any(|fallback| {
            let Some(identity) = execution_binding(registry, &fallback.model) else {
                return false;
            };
            Some(identity) == primary || !seen.insert(identity)
        });
        if duplicate {
            violations.push(violation(
                "FALLBACK_DUPLICATE",
                format!("roles.{slot}.fallbacks"),
            ));
        }
    }
    // M8 execution-parameter ceilings on the final effective roles.
    let [
        [timeout_low, timeout_high],
        [attempts_low, attempts_high],
        [rounds_low, rounds_high],
        [concurrency_low, concurrency_high],
    ] = constraints.limit_bounds();
    for (slot, role) in &roles {
        for (value, low, high, field, code) in [
            (
                role.timeout_s,
                timeout_low,
                timeout_high,
                "timeout_s",
                "TIMEOUT_OUT_OF_RANGE",
            ),
            (
                role.max_attempts,
                attempts_low,
                attempts_high,
                "max_attempts",
                "BUDGET_EXCEEDS_CEILING",
            ),
            (
                role.max_repair_rounds,
                rounds_low,
                rounds_high,
                "max_repair_rounds",
                "BUDGET_EXCEEDS_CEILING",
            ),
            (
                role.concurrency,
                concurrency_low,
                concurrency_high,
                "concurrency",
                "CONCURRENCY_EXCEEDS_CEILING",
            ),
        ] {
            if value < low || value > high {
                violations.push(violation(code, format!("roles.{slot}.{field}")));
            }
        }
    }
    let validation_pass = violations.is_empty();
    let profile_fingerprint = profile::fingerprint(profile);
    let mut deviating_slots = BTreeSet::new();
    for slot in profile::AUTHORIZED_SLOTS {
        if let Some(role) = roles.get(slot)
            && baseline
                .get(slot)
                .map(|base| role.model != base.primary)
                .unwrap_or(true)
        {
            deviating_slots.insert(slot.to_string());
        }
    }
    let record_snapshot = RecordSnapshot::empty();
    let evaluation = match context {
        Some(context) => context.snapshot.evaluate(
            &profile_fingerprint,
            policy.fingerprint,
            crate::constraints::fingerprint(),
            &context.project_id,
            &context.worktree_id,
            context.now,
            &deviating_slots,
        ),
        None => record_snapshot.evaluate(
            &profile_fingerprint,
            policy.fingerprint,
            crate::constraints::fingerprint(),
            "",
            "",
            0,
            &deviating_slots,
        ),
    };
    let crate::authorization::RecordEvaluation {
        violations: record_violations,
        record_gate_ok,
        active,
        contributor,
    } = evaluation;
    let all_slots_authorized = profile::AUTHORIZED_SLOTS.iter().all(|slot| {
        let Some(role) = roles.get(*slot) else {
            return false;
        };
        let Some(base) = baseline.get(*slot) else {
            return false;
        };
        let fallbacks_match = role
            .fallbacks
            .iter()
            .map(|fallback| fallback.model.as_str())
            .eq(base.fallbacks.iter().map(String::as_str));
        let effort_match = constraints
            .role_effort(slot)
            .is_none_or(|effort| role.effort.as_deref() == Some(effort));
        let agent_match = registry
            .model(&role.model)
            .is_some_and(|model| model.cli == role.agent);
        let binding_ok = fallbacks_match && effort_match && agent_match;
        let cover_count = active
            .iter()
            .filter(|record| record.roles.iter().any(|covered| covered == slot))
            .count();
        binding_ok && (role.model == base.primary || cover_count == 1)
    });
    let authorized = validation_pass && record_gate_ok && all_slots_authorized;
    violations.extend(record_violations);
    let authorization = if authorized {
        "AUTHORIZED"
    } else {
        violations.push(violation(
            "PROFILE_NOT_AUTHORIZED",
            "authorization".to_string(),
        ));
        "NOT_AUTHORIZED"
    };
    sort_violations(&mut violations);

    let effective = Effective {
        schema: EFFECTIVE_SCHEMA,
        version: EFFECTIVE_VERSION,
        profile: Some(ProfileRef {
            name: profile.name.clone(),
            fingerprint: profile_fingerprint,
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
        validation_pass,
        authorization_record: contributor,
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
        let candidate_start = violations.len();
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
        if !check_capabilities(&entry.agent, &capabilities, &entry_path, violations) {
            violations.push(violation(
                "FALLBACK_UNAUTHORIZED",
                format!("{entry_path}.required_capabilities"),
            ));
        }
        if slot == "R8_INDEPENDENT_REVIEWER" && entry.agent == "codex" {
            violations.push(violation(
                "REVIEWER_FALLBACK_MUST_BE_NON_GPT",
                format!("{entry_path}.agent"),
            ));
        }
        let tail = violations.split_off(candidate_start);
        let mut seen_fallback_unauthorized = false;
        for item in tail {
            if item.code == "FALLBACK_UNAUTHORIZED" {
                if seen_fallback_unauthorized {
                    continue;
                }
                seen_fallback_unauthorized = true;
            }
            violations.push(item);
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
        if fallback {
            violations.push(violation("FALLBACK_UNAUTHORIZED", format!("{path}.model")));
        }
        return None;
    };
    let mut candidate_ok = true;
    if agents::lookup(agent).is_none() {
        candidate_ok = false;
        violations.push(violation("AGENT_UNREGISTERED", format!("{path}.agent")));
    }
    if model.cli != agent {
        candidate_ok = false;
        violations.push(violation("AGENT_CLI_MISMATCH", format!("{path}.agent")));
    }
    if model.provider.as_deref() != Some(provider) {
        candidate_ok = false;
        violations.push(violation("PROVIDER_MISMATCH", format!("{path}.provider")));
    }
    if !model.enabled {
        candidate_ok = false;
        violations.push(violation("MODEL_DISABLED", format!("{path}.model")));
    }
    if registry.is_excluded(model) {
        candidate_ok = false;
        violations.push(violation("PROVIDER_EXCLUDED", format!("{path}.model")));
    }
    if !registry::safe_model_id(&model.model_id) {
        candidate_ok = false;
        violations.push(violation("MODEL_ID_UNSAFE", format!("{path}.model")));
    }
    if !registry::is_authorized_for(model, scope) {
        candidate_ok = false;
        violations.push(violation(
            "MODEL_NOT_AUTHORIZED_FOR_ROLE",
            format!("{path}.model"),
        ));
    }
    if !model.fallback_eligible {
        candidate_ok = false;
    }
    if fallback && !candidate_ok {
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
) -> bool {
    let Some(agent) = agents::lookup(agent) else {
        return true;
    };
    let mut ok = true;
    for capability in capabilities {
        match agent.capability(capability) {
            Some(Capability::Verified) => {}
            Some(Capability::Declared | Capability::Unverified) => {
                ok = false;
                violations.push(violation(
                    "CAPABILITY_UNVERIFIED",
                    format!("{path}.required_capabilities"),
                ));
            }
            None => {
                ok = false;
                violations.push(violation(
                    "CAPABILITY_MISSING",
                    format!("{path}.required_capabilities"),
                ));
            }
        }
    }
    ok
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

#[cfg(test)]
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

fn execution_binding<'a>(registry: &'a Registry, key: &str) -> Option<(&'a str, &'a str, &'a str)> {
    registry.model(key).map(|model| {
        (
            model.cli.as_str(),
            model.provider.as_deref().unwrap_or(""),
            model.model_id.as_str(),
        )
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
/// ranks ahead of fallback here. Authorization-record diagnostics use the §11
/// priority order after the binding/constraint stages, with
/// `PROFILE_NOT_AUTHORIZED` last.
fn stage_rank(violation: &Violation) -> u8 {
    if violation.path.starts_with("authorization_record") {
        return match violation.code {
            "AUTHORIZATION_RECORD_INVALID" | "ROLE_NOT_AUTHORIZED" | "ROLE_UNKNOWN" => 20,
            "AUTHORIZATION_RECORD_DUPLICATE" => 21,
            "AUTHORIZATION_RECORD_AMBIGUOUS" => 22,
            "AUTHORIZATION_RECORD_REVOKED" => 23,
            "AUTHORIZATION_RECORD_NOT_YET_VALID" => 24,
            "AUTHORIZATION_RECORD_EXPIRED" => 25,
            "AUTHORIZATION_RECORD_MISMATCH" => 26,
            _ => 27,
        };
    }
    match violation.code {
        "ROLE_UNKNOWN"
        | "ROLE_NOT_AUTHORIZED"
        | "ROLE_BINDING_MISSING"
        | "CONTROLLER_EXCLUSIVITY_VIOLATION" => 0,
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
        | "REVIEWER_FALLBACK_MUST_BE_NON_GPT"
        | "REVIEWER_NOT_INDEPENDENT"
        | "CONTROLLER_FALLBACK_FORBIDDEN"
        | "ESCALATION_FORBIDDEN" => 4,
        "TIMEOUT_OUT_OF_RANGE" | "BUDGET_EXCEEDS_CEILING" | "CONCURRENCY_EXCEEDS_CEILING" => 5,
        "PROFILE_NOT_AUTHORIZED" => 30,
        _ => 6,
    }
}

fn record_key(path: &str) -> Option<(&str, &str)> {
    if path == "authorization_record" {
        return Some(("", ""));
    }
    if path == "authorization_record.revoked" {
        return Some(("revoked", ""));
    }
    let rest = path.strip_prefix("authorization_record.")?;
    match rest.split_once(".roles.") {
        Some((id, slot)) => Some((id, slot)),
        None => Some((rest, "")),
    }
}

pub(crate) fn sort_violations(violations: &mut [Violation]) {
    violations.sort_by(|a, b| {
        let slot_rank = |path: &str| {
            profile::AUTHORIZED_SLOTS
                .iter()
                .position(|slot| path.starts_with(&format!("roles.{slot}")))
                .unwrap_or(profile::AUTHORIZED_SLOTS.len())
        };
        stage_rank(a)
            .cmp(&stage_rank(b))
            .then_with(|| match (record_key(&a.path), record_key(&b.path)) {
                (Some((left_id, left_slot)), Some((right_id, right_slot))) => left_id
                    .cmp(right_id)
                    .then_with(|| left_slot.cmp(right_slot)),
                _ => slot_rank(&a.path)
                    .cmp(&slot_rank(&b.path))
                    .then_with(|| a.path.cmp(&b.path)),
            })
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
  opencode_glm_5_4_alt:
    cli: opencode
    provider: zhipuai-coding-plan
    model_id: glm-5.4-alt
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R3_PRIMARY_DEVELOPER, R4_SECONDARY_DEVELOPER]
  opencode_glm_5_3_alt:
    cli: opencode
    provider: zhipuai-coding-plan
    model_id: glm-5.3-alt
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R4_SECONDARY_DEVELOPER]
  opencode_glm_5_4_alias:
    cli: opencode
    provider: zhipuai-coding-plan
    model_id: glm-5.4-alt
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R4_SECONDARY_DEVELOPER]
  opencode_fallback_alias:
    cli: opencode
    provider: google
    model_id: gemini-4-hydrogen
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R3_PRIMARY_DEVELOPER]
  opencode_controller_alt:
    cli: opencode
    provider: zhipuai-coding-plan
    model_id: glm-5.4-controller
    default_effort: medium
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R0_CONTROLLER]
  codex_developer_alt:
    cli: codex
    provider: chatgpt-plus
    model_id: gpt-6.2-dev
    default_effort: high
    supported_efforts: [low, medium, high]
    enabled: true
    fallback_eligible: false
    authorization_scope: [R3_PRIMARY_DEVELOPER]
  agy_reviewer_alt:
    cli: agy
    provider: antigravity
    model_id: gemini-4-reviewer-alt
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
                "FALLBACK_UNAUTHORIZED",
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
    fn fallback_capability_gaps_also_report_fallback_unauthorized() {
        let registry = registry();
        let doc = PROFILE.replace(
            "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"",
            "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"\nrequired_capabilities = [\"model_call\", \"worktree_write\", \"effort_control\"]",
        );
        assert_ne!(doc, PROFILE);
        let config = resolve_profile(&doc, &registry);
        let found = codes(&config);
        assert!(found.contains(&"CAPABILITY_UNVERIFIED"), "{found:?}");
        assert!(found.contains(&"FALLBACK_UNAUTHORIZED"), "{found:?}");
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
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

        let disabled = registry::parse(&REGISTRY.replace(
            "model_id: gemini-4-hydrogen\n    default_effort: medium\n    supported_efforts: [low, medium, high]\n    enabled: true\n    fallback_eligible: true",
            "model_id: gemini-4-hydrogen\n    default_effort: medium\n    supported_efforts: [low, medium, high]\n    enabled: false\n    fallback_eligible: true",
        ))
        .expect("disabled fallback registry");
        let config = resolve_profile(PROFILE, &disabled);
        let found = codes(&config);
        assert!(found.contains(&"MODEL_DISABLED"), "{found:?}");
        assert!(found.contains(&"FALLBACK_UNAUTHORIZED"), "{found:?}");
        assert_eq!(config.authorization, "NOT_AUTHORIZED");
    }

    #[test]
    fn an_unknown_fallback_emits_one_fallback_unauthorized() {
        let registry = registry();
        let doc = PROFILE.replacen(
            "model = \"opencode_gemini_4_hydrogen\"",
            "model = \"opencode_missing_fallback\"",
            1,
        );
        assert_ne!(doc, PROFILE);
        let config = resolve_profile(&doc, &registry);
        let found = codes(&config);
        assert!(found.contains(&"MODEL_UNKNOWN"), "{found:?}");
        assert_eq!(
            found
                .iter()
                .filter(|code| **code == "FALLBACK_UNAUTHORIZED")
                .count(),
            1,
            "{found:?}"
        );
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
    fn an_empty_record_snapshot_is_clean() {
        let snapshot = RecordSnapshot::empty();
        let evaluation =
            snapshot.evaluate("a", "b", "c", "project", "worktree", 0, &BTreeSet::new());
        assert!(evaluation.record_gate_ok);
        assert!(evaluation.active.is_empty());
        assert!(evaluation.contributor.is_none());
        assert!(evaluation.violations.is_empty());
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
    const GOLDEN_NOW: &str = "2026-12-15T12:00:00Z";
    const GOLDEN_NOT_BEFORE: &str = "2026-12-01T00:00:00Z";
    const GOLDEN_EXPIRES: &str = "2027-02-01T00:00:00Z";

    fn dev_profile() -> String {
        PROFILE
            .replace(
                "model = \"opencode_glm_5_4\"",
                "model = \"opencode_glm_5_4_alt\"",
            )
            .replace(
                "model = \"opencode_glm_5_3_flash\"",
                "model = \"opencode_glm_5_3_alt\"",
            )
    }

    fn controller_profile() -> String {
        PROFILE.replace(
            "[roles.R0_CONTROLLER]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_gemini_hydrogen_medium\"\neffort = \"medium\"",
            "[roles.R0_CONTROLLER]\nagent = \"opencode\"\nprovider = \"zhipuai-coding-plan\"\nmodel = \"opencode_controller_alt\"\neffort = \"medium\"",
        )
    }

    fn codex_developer_profile() -> String {
        PROFILE.replace(
            "[roles.R3_PRIMARY_DEVELOPER]\nagent = \"opencode\"\nprovider = \"zhipuai-coding-plan\"\nmodel = \"opencode_glm_5_4\"",
            "[roles.R3_PRIMARY_DEVELOPER]\nagent = \"codex\"\nprovider = \"chatgpt-plus\"\nmodel = \"codex_developer_alt\"",
        )
    }

    fn test_project(temp: &std::path::Path) -> crate::project::Project {
        use std::fs;
        let root = temp.join("project");
        fs::create_dir_all(&root).expect("project dir");
        let root = fs::canonicalize(&root).expect("canonical project");
        crate::project::Project {
            id: "a".repeat(64),
            worktree_id: crate::project::Project::derive_worktree_id(&root),
            root,
            git_common_dir: None,
            revision: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn write_test_record(
        dir: &std::path::Path,
        name: &str,
        id: &str,
        profile_fp: &str,
        project_id: &str,
        worktree_id: Option<&str>,
        roles: &[&str],
        not_before: &str,
        expires_at: &str,
        extra: &str,
    ) {
        use std::fs;
        let worktree = worktree_id
            .map(|value| format!("worktree_id = \"{value}\"\n"))
            .unwrap_or_default();
        let roles = roles
            .iter()
            .map(|role| format!("\"{role}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let text = format!(
            "schema = \"agyflow.profile-authorization\"\nversion = 1\nid = \"{id}\"\nissuer = \"maintainer:test\"\nreview_ref = \"review-123\"\nissued_at = \"2026-11-01T00:00:00Z\"\nnot_before = \"{not_before}\"\nexpires_at = \"{expires_at}\"\nproject_id = \"{project_id}\"\n{worktree}profile_fingerprint = \"{profile_fp}\"\npolicy_fingerprint = \"{}\"\nconstraints_fingerprint = \"{}\"\nroles = [{roles}]\nreason = \"golden fixture reason\"\n{extra}",
            "a".repeat(64),
            constraints::fingerprint()
        );
        fs::write(dir.join(name), text).expect("write record");
    }

    fn resolve_recorded(
        doc: &str,
        registry: &Registry,
        project: &crate::project::Project,
        records: &std::path::Path,
    ) -> EffectiveConfig {
        resolve_parsed_recorded(&profile(doc), registry, project, records)
    }

    fn resolve_parsed_recorded(
        parsed: &Profile,
        registry: &Registry,
        project: &crate::project::Project,
        records: &std::path::Path,
    ) -> EffectiveConfig {
        let constraints = constraints();
        let policy = validated_policy(&"a".repeat(64));
        let snapshot = RecordSnapshot::load(
            &crate::config::AuthorizationSettings {
                dir: records.to_path_buf(),
                xdg: None,
                xdg_missing: false,
            },
            project,
        );
        let context = Context {
            snapshot,
            project_id: project.id.clone(),
            worktree_id: project.worktree_id.clone(),
            now: crate::authorization::parse_timestamp(GOLDEN_NOW).expect("now"),
        };
        resolve_with_context(
            parsed,
            registry,
            &constraints,
            validate(&policy),
            EffectiveOrigin::File,
            &BTreeSet::new(),
            &BTreeMap::new(),
            Some(&context),
        )
        .expect("effective configuration must serialise")
    }

    #[test]
    fn matched_record_replaces_only_primary_model_equality() {
        use std::fs;
        let temp = tempfile::tempdir().expect("tempdir");
        let project = test_project(temp.path());
        let records = temp.path().join("records");
        fs::create_dir_all(&records).expect("records");
        let registry = registry();
        let doc = dev_profile();
        let parsed = profile(&doc);
        let profile_fp = profile::fingerprint(&parsed);

        let without = resolve_profile(&doc, &registry);
        assert_eq!(without.authorization, "NOT_AUTHORIZED");
        assert_eq!(codes(&without), vec!["PROFILE_NOT_AUTHORIZED"]);
        assert!(without.authorization_record.is_none());

        write_test_record(
            &records,
            "one.toml",
            "auth-golden-one",
            &profile_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let with = resolve_recorded(&doc, &registry, &project, &records);
        assert_eq!(with.authorization, "AUTHORIZED", "{:?}", with.violations);
        assert!(with.violations.is_empty(), "{:?}", with.violations);
        assert_ne!(with.fingerprint, without.fingerprint);
        let record = with.authorization_record.clone().expect("envelope");
        assert_eq!(record.id, "auth-golden-one");
        assert_eq!(
            record.roles,
            ["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"]
        );
        // The record identity/digest is outside E; authorization inside E is
        // what changes the fingerprint.
        assert!(!with.fingerprint_input.contains("auth-golden-one"));
        assert!(!with.fingerprint_input.contains("authorization_record"));
        assert!(
            with.fingerprint_input
                .contains("\"authorization\":\"AUTHORIZED\"")
        );

        // A different record with the same judgment yields the same E
        // fingerprint but a different envelope digest.
        fs::remove_file(records.join("one.toml")).expect("remove");
        write_test_record(
            &records,
            "two.toml",
            "auth-golden-two",
            &profile_fp,
            &project.id,
            None,
            &["R4_SECONDARY_DEVELOPER", "R3_PRIMARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "\n",
        );
        let second = resolve_recorded(&doc, &registry, &project, &records);
        assert_eq!(second.authorization, "AUTHORIZED");
        assert_eq!(second.fingerprint, with.fingerprint);
        let second_record = second.authorization_record.expect("second envelope");
        assert_eq!(second_record.id, "auth-golden-two");
        assert_ne!(second_record.sha256, record.sha256);

        // An identity Profile has no contributing record and no envelope, even
        // when an active record exists.
        fs::remove_file(records.join("two.toml")).expect("remove");
        let identity = profile(PROFILE);
        let identity_fp = profile::fingerprint(&identity);
        write_test_record(
            &records,
            "identity.toml",
            "auth-golden-identity",
            &identity_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let identity_result = resolve_recorded(PROFILE, &registry, &project, &records);
        assert_eq!(identity_result.authorization, "AUTHORIZED");
        assert!(identity_result.authorization_record.is_none());
    }

    #[test]
    fn records_cannot_relax_final_binding_m1_to_m6_validation() {
        use std::fs;
        let temp = tempfile::tempdir().expect("tempdir");
        let project = test_project(temp.path());
        let records = temp.path().join("records");
        fs::create_dir_all(&records).expect("records");

        // M1: record covers R0 but Controller exclusivity still fails.
        let registry = registry();
        let controller = controller_profile();
        let controller_fp = profile::fingerprint(&profile(&controller));
        write_test_record(
            &records,
            "controller.toml",
            "auth-m1-controller",
            &controller_fp,
            &project.id,
            None,
            &["R0_CONTROLLER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let result = resolve_recorded(&controller, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        let found = codes(&result);
        assert!(
            found.contains(&"CONTROLLER_EXCLUSIVITY_VIOLATION"),
            "{found:?}"
        );
        assert!(found.contains(&"PROFILE_NOT_AUTHORIZED"), "{found:?}");
        fs::remove_file(records.join("controller.toml")).expect("remove");

        // M3: final R8 and R3 both use codex.
        let codex_dev = codex_developer_profile();
        let codex_fp = profile::fingerprint(&profile(&codex_dev));
        write_test_record(
            &records,
            "codex-dev.toml",
            "auth-m3-codex",
            &codex_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let result = resolve_recorded(&codex_dev, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"REVIEWER_NOT_INDEPENDENT"));
        fs::remove_file(records.join("codex-dev.toml")).expect("remove");

        // M3 pinned reviewer primary: a Registry-scoped agy reviewer is not
        // made independent by a matching record.
        let reviewer = PROFILE
            .replace(
                "[roles.R8_INDEPENDENT_REVIEWER]\nagent = \"codex\"\nprovider = \"chatgpt-plus\"\nmodel = \"codex_gpt_6_2_sol\"\neffort = \"high\"\nrequired_capabilities = [\"model_call\", \"read_only\", \"effort_control\"]",
                "[roles.R8_INDEPENDENT_REVIEWER]\nagent = \"agy\"\nprovider = \"antigravity\"\nmodel = \"agy_reviewer_alt\"\neffort = \"high\"",
            );
        assert_ne!(reviewer, PROFILE);
        let reviewer_fp = profile::fingerprint(&profile(&reviewer));
        write_test_record(
            &records,
            "reviewer.toml",
            "auth-m3-reviewer-agy",
            &reviewer_fp,
            &project.id,
            None,
            &["R8_INDEPENDENT_REVIEWER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let result = resolve_recorded(&reviewer, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"REVIEWER_NOT_INDEPENDENT"));
        fs::remove_file(records.join("reviewer.toml")).expect("remove");

        // Final fallback uniqueness on a diagnostic override: the parser
        // rejects this shape before overrides, so the resolver must also
        // enforce it on the final effective binding.
        let mut duplicate_primary = profile(PROFILE);
        let binding = duplicate_primary
            .roles
            .get_mut("R3_PRIMARY_DEVELOPER")
            .expect("R3 binding");
        binding.model = "opencode_gemini_4_hydrogen".to_owned();
        binding.provider = "google".to_owned();
        let duplicate_fp = profile::fingerprint(&duplicate_primary);
        let duplicate_registry = registry::parse(&REGISTRY.replace(
            "authorization_scope: [R3_QUOTA_FALLBACK, R4_QUOTA_FALLBACK]",
            "authorization_scope: [R3_PRIMARY_DEVELOPER, R3_QUOTA_FALLBACK, R4_QUOTA_FALLBACK]",
        ))
        .expect("duplicate-scope registry");
        write_test_record(
            &records,
            "duplicate.toml",
            "auth-m4-duplicate",
            &duplicate_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let result =
            resolve_parsed_recorded(&duplicate_primary, &duplicate_registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"FALLBACK_DUPLICATE"));
        fs::remove_file(records.join("duplicate.toml")).expect("remove");

        // Schema §8.1: primary bindings must be unique across roles.
        let base_dev = dev_profile();
        let duplicate_primary_profile = base_dev.replace(
            "model = \"opencode_glm_5_3_alt\"",
            "model = \"opencode_glm_5_4_alt\"",
        );
        assert_ne!(duplicate_primary_profile, base_dev);
        let duplicate_primary_fp = profile::fingerprint(&profile(&duplicate_primary_profile));
        write_test_record(
            &records,
            "duplicate-primary.toml",
            "auth-m5-duplicate-primary",
            &duplicate_primary_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let result = resolve_recorded(&duplicate_primary_profile, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"MODEL_DUPLICATE_BINDING"));
        fs::remove_file(records.join("duplicate-primary.toml")).expect("remove");

        // Different Registry keys with the same execution identity are still
        // duplicate primary bindings.
        let alias_base = dev_profile();
        let alias_profile = alias_base.replace(
            "model = \"opencode_glm_5_3_alt\"",
            "model = \"opencode_glm_5_4_alias\"",
        );
        assert_ne!(alias_profile, alias_base);
        let alias_fp = profile::fingerprint(&profile(&alias_profile));
        write_test_record(
            &records,
            "alias-primary.toml",
            "auth-m5-alias-primary",
            &alias_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let result = resolve_recorded(&alias_profile, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"MODEL_DUPLICATE_BINDING"));
        fs::remove_file(records.join("alias-primary.toml")).expect("remove");

        // A primary key aliasing its own fallback execution identity is still
        // FALLBACK_DUPLICATE.
        let fallback_alias = PROFILE
            .replace(
                "[roles.R3_PRIMARY_DEVELOPER]\nagent = \"opencode\"\nprovider = \"zhipuai-coding-plan\"\nmodel = \"opencode_glm_5_4\"",
                "[roles.R3_PRIMARY_DEVELOPER]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_fallback_alias\"",
            );
        let fallback_alias_fp = profile::fingerprint(&profile(&fallback_alias));
        write_test_record(
            &records,
            "fallback-alias.toml",
            "auth-m4-fallback-alias",
            &fallback_alias_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let result = resolve_recorded(&fallback_alias, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"FALLBACK_DUPLICATE"));
        fs::remove_file(records.join("fallback-alias.toml")).expect("remove");

        // DeepSeek Flash is reserved for developer secondary fallback only and
        // cannot be authorized as a primary even when a Registry scope grants it.
        let flash_primary_profile = PROFILE.replace(
            "[roles.R2_ARCHITECT]\nagent = \"codex\"\nprovider = \"chatgpt-plus\"\nmodel = \"codex_gpt_6_2_astra\"\neffort = \"high\"\nrequired_capabilities = [\"model_call\", \"read_only\", \"effort_control\"]",
            "[roles.R2_ARCHITECT]\nagent = \"opencode\"\nprovider = \"deepseek\"\nmodel = \"opencode_deepseek_flash\"\neffort = \"high\"",
        );
        assert_ne!(flash_primary_profile, PROFILE);
        let flash_primary_fp = profile::fingerprint(&profile(&flash_primary_profile));
        write_test_record(
            &records,
            "flash-primary.toml",
            "auth-m5-flash-primary",
            &flash_primary_fp,
            &project.id,
            None,
            &["R2_ARCHITECT"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let flash_registry = registry::parse(&REGISTRY.replace(
            "  opencode_deepseek_flash:\n    cli: opencode\n    provider: deepseek\n    model_id: deepseek-flash\n    default_effort: medium\n    supported_efforts: [low, medium, high]\n    enabled: true\n    fallback_eligible: true\n    authorization_scope: [R3_SECONDARY_QUOTA_FALLBACK, R4_SECONDARY_QUOTA_FALLBACK]",
            "  opencode_deepseek_flash:\n    cli: opencode\n    provider: deepseek\n    model_id: deepseek-flash\n    default_effort: high\n    supported_efforts: [low, medium, high]\n    enabled: true\n    fallback_eligible: true\n    authorization_scope: [R2_ARCHITECT, R3_SECONDARY_QUOTA_FALLBACK, R4_SECONDARY_QUOTA_FALLBACK]",
        ))
        .expect("flash-primary registry");
        let result = resolve_recorded(&flash_primary_profile, &flash_registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"MODEL_NOT_AUTHORIZED_FOR_ROLE"));
        fs::remove_file(records.join("flash-primary.toml")).expect("remove");

        // M2/M4/M5/M6 on the recorded dev profile.
        let dev = dev_profile();
        let dev_fp = profile::fingerprint(&profile(&dev));
        write_test_record(
            &records,
            "dev.toml",
            "auth-m2to6-dev",
            &dev_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let m2 = dev.replace(
            "model = \"codex_gpt_6_2_astra\"\neffort = \"high\"",
            "model = \"codex_gpt_6_2_astra\"\neffort = \"low\"",
        );
        let m2_fp = profile::fingerprint(&profile(&m2));
        fs::write(
            records.join("dev.toml"),
            fs::read_to_string(records.join("dev.toml"))
                .expect("read")
                .replace(&dev_fp, &m2_fp),
        )
        .expect("rewrite");
        let result = resolve_recorded(&m2, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"EFFORT_CONSTRAINT_CONFLICT"));

        let m4 = dev
            .replace(
                "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"\n\n[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"deepseek\"\nmodel = \"opencode_deepseek_flash\"",
                "[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"deepseek\"\nmodel = \"opencode_deepseek_flash\"\n\n[[roles.R3_PRIMARY_DEVELOPER.fallbacks]]\nagent = \"opencode\"\nprovider = \"google\"\nmodel = \"opencode_gemini_4_hydrogen\"",
            );
        let m4_fp = profile::fingerprint(&profile(&m4));
        fs::write(
            records.join("dev.toml"),
            fs::read_to_string(records.join("dev.toml"))
                .expect("read")
                .replace(&m2_fp, &m4_fp),
        )
        .expect("rewrite");
        let result = resolve_recorded(&m4, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"FALLBACK_UNAUTHORIZED"));

        let scoped = registry::parse(&REGISTRY.replace(
            "authorization_scope: [R3_PRIMARY_DEVELOPER, R4_SECONDARY_DEVELOPER]",
            "authorization_scope: [R4_SECONDARY_DEVELOPER]",
        ))
        .expect("scoped registry");
        fs::write(
            records.join("dev.toml"),
            fs::read_to_string(records.join("dev.toml"))
                .expect("read")
                .replace(&m4_fp, &dev_fp),
        )
        .expect("rewrite");
        let result = resolve_recorded(&dev, &scoped, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"MODEL_NOT_AUTHORIZED_FOR_ROLE"));

        let excluded = registry::parse(
            &REGISTRY.replace("- provider: \"cursor/*\"", "- provider: \"opencode\""),
        )
        .expect("excluded registry");
        let result = resolve_recorded(&dev, &excluded, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"PROVIDER_EXCLUDED"));

        // M6 must match the Registry's explicit provider field, not only the
        // model_id prefix/CLI/model_id spellings.
        let provider_excluded = registry::parse(
            &REGISTRY
                .replace(
                    "  opencode_glm_5_3_alt:\n    cli: opencode\n    provider: zhipuai-coding-plan\n    model_id: glm-5.3-alt",
                    "  opencode_glm_5_3_alt:\n    cli: opencode\n    provider: cursor\n    model_id: fixture/example",
                ),
        )
        .expect("provider-excluded registry");
        let mut profile_with_cursor = dev_profile();
        // Replace only R4's provider/model pair to match the Registry entry.
        profile_with_cursor = profile_with_cursor.replace(
            "[roles.R4_SECONDARY_DEVELOPER]\nagent = \"opencode\"\nprovider = \"zhipuai-coding-plan\"\nmodel = \"opencode_glm_5_3_alt\"",
            "[roles.R4_SECONDARY_DEVELOPER]\nagent = \"opencode\"\nprovider = \"cursor\"\nmodel = \"opencode_glm_5_3_alt\"",
        );
        assert_ne!(profile_with_cursor, dev_profile());
        let cursor_fp = profile::fingerprint(&profile(&profile_with_cursor));
        fs::write(
            records.join("dev.toml"),
            fs::read_to_string(records.join("dev.toml"))
                .expect("read")
                .replace(&dev_fp, &cursor_fp),
        )
        .expect("rewrite");
        let result = resolve_recorded(&profile_with_cursor, &provider_excluded, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"PROVIDER_EXCLUDED"));
    }

    #[test]
    fn lifecycle_ambiguity_and_duplicate_records_are_global_gates() {
        use std::fs;
        let temp = tempfile::tempdir().expect("tempdir");
        let project = test_project(temp.path());
        let records = temp.path().join("records");
        fs::create_dir_all(&records).expect("records");
        let registry = registry();
        let dev = dev_profile();
        let dev_fp = profile::fingerprint(&profile(&dev));

        write_test_record(
            &records,
            "expired.toml",
            "auth-expired-dev",
            &dev_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            "2026-12-05T00:00:00Z",
            "",
        );
        let result = resolve_recorded(&dev, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&result).contains(&"AUTHORIZATION_RECORD_EXPIRED"));
        assert!(codes(&result).contains(&"PROFILE_NOT_AUTHORIZED"));
        assert!(result.authorization_record.is_none());

        // Duplicate id fails the global gate even for an identity Profile.
        fs::remove_file(records.join("expired.toml")).expect("remove");
        write_test_record(
            &records,
            "dup-a.toml",
            "auth-dup-record",
            &dev_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        fs::write(
            records.join("dup-b.toml"),
            fs::read_to_string(records.join("dup-a.toml")).expect("read"),
        )
        .expect("copy");
        let identity_fp = profile::fingerprint(&profile(PROFILE));
        let baseline_result = {
            // Duplicate record has the wrong profile fingerprint for the
            // baseline Profile, but DUPLICATE is still global.
            resolve_recorded(PROFILE, &registry, &project, &records)
        };
        assert_eq!(baseline_result.authorization, "NOT_AUTHORIZED");
        assert!(codes(&baseline_result).contains(&"AUTHORIZATION_RECORD_DUPLICATE"));
        assert!(baseline_result.authorization_record.is_none());
        let _ = identity_fp;

        // Overlapping active records: AMBIGUOUS even when they cover slots
        // beyond the deviating set.
        fs::remove_file(records.join("dup-a.toml")).expect("remove");
        fs::remove_file(records.join("dup-b.toml")).expect("remove");
        write_test_record(
            &records,
            "overlap-a.toml",
            "auth-overlap-a",
            &dev_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        write_test_record(
            &records,
            "overlap-b.toml",
            "auth-overlap-b",
            &dev_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let overlap = resolve_recorded(&dev, &registry, &project, &records);
        assert_eq!(overlap.authorization, "NOT_AUTHORIZED");
        assert_eq!(
            codes(&overlap)
                .iter()
                .filter(|code| **code == "AUTHORIZATION_RECORD_AMBIGUOUS")
                .count(),
            2
        );
        assert!(overlap.authorization_record.is_none());

        // Non-overlapping records covering R3 and R4 separately require two
        // contributors, which is also globally ambiguous.
        fs::remove_file(records.join("overlap-b.toml")).expect("remove");
        fs::write(
            records.join("overlap-a.toml"),
            fs::read_to_string(records.join("overlap-a.toml"))
                .expect("read")
                .replace("auth-overlap-a", "auth-split-a")
                .replace(
                    "\"R3_PRIMARY_DEVELOPER\", \"R4_SECONDARY_DEVELOPER\"",
                    "\"R3_PRIMARY_DEVELOPER\"",
                ),
        )
        .expect("rewrite");
        write_test_record(
            &records,
            "split-b.toml",
            "auth-split-b",
            &dev_fp,
            &project.id,
            None,
            &["R4_SECONDARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let split = resolve_recorded(&dev, &registry, &project, &records);
        assert_eq!(split.authorization, "NOT_AUTHORIZED");
        assert_eq!(
            codes(&split)
                .iter()
                .filter(|code| **code == "AUTHORIZATION_RECORD_AMBIGUOUS")
                .count(),
            2
        );
        assert!(split.authorization_record.is_none());
    }

    #[test]
    fn authorization_golden_vectors_match_expectations() {
        use std::{fs, path::PathBuf};
        let root =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/authorization_golden");
        let registry = registry();
        let constraints = constraints();
        let cases = [
            "gv1-authorize-r3r4",
            "gv2-expired",
            "gv3-controller-m1",
            "gv4-invalid-role",
            "gv5a-overlap",
            "gv5b-split",
        ];
        for case_name in cases {
            let dir = root.join(case_name);
            let case: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.join("case.json")).expect("case.json"))
                    .expect("case json");
            let expected: serde_json::Value = serde_json::from_slice(
                &fs::read(dir.join("expected.json")).expect("expected.json"),
            )
            .expect("expected json");
            let profile_text = fs::read_to_string(dir.join("profile.toml")).expect("profile");
            let parsed = profile(&profile_text);
            let profile_fp = profile::fingerprint(&parsed);
            assert_eq!(
                profile_fp,
                case["profile_fingerprint"]
                    .as_str()
                    .expect("profile fingerprint"),
                "{case_name}"
            );
            assert_eq!(
                profile_fp,
                expected["profile_fingerprint"]
                    .as_str()
                    .expect("expected fingerprint"),
                "{case_name}"
            );
            let policy_fp = case["policy_fingerprint"]
                .as_str()
                .expect("policy fingerprint");
            let policy = validated_policy(policy_fp);
            assert_eq!(
                constraints::fingerprint(),
                case["constraints_fingerprint"]
                    .as_str()
                    .expect("constraints fingerprint")
            );
            let project_id = case["project_id"].as_str().expect("project id").to_owned();
            let root_path = PathBuf::from("/tmp/agyflow-golden-worktree");
            let worktree_id = crate::project::Project::derive_worktree_id(&root_path);
            assert_eq!(
                worktree_id,
                case["worktree_id"].as_str().expect("worktree id"),
                "{case_name}"
            );
            assert_eq!(
                worktree_id,
                expected["worktree_id"].as_str().expect("expected worktree"),
                "{case_name}"
            );
            let project = crate::project::Project {
                id: project_id,
                worktree_id,
                root: root_path,
                git_common_dir: None,
                revision: None,
            };
            let snapshot = RecordSnapshot::load(
                &crate::config::AuthorizationSettings {
                    dir: dir.join("records"),
                    xdg: None,
                    xdg_missing: false,
                },
                &project,
            );
            let context = Context {
                snapshot,
                project_id: project.id.clone(),
                worktree_id: project.worktree_id.clone(),
                now: crate::authorization::parse_timestamp(case["now"].as_str().expect("now"))
                    .expect("timestamp"),
            };
            let resolved = resolve_with_context(
                &parsed,
                &registry,
                &constraints,
                validate(&policy),
                EffectiveOrigin::File,
                &BTreeSet::new(),
                &BTreeMap::new(),
                Some(&context),
            )
            .expect("resolve");
            assert_eq!(
                resolved.authorization,
                expected["authorization"].as_str().expect("auth"),
                "{case_name}: {:?}",
                resolved.violations
            );
            assert_eq!(resolved.effective.authorization, resolved.authorization);
            let expected_record = &expected["authorization_record"];
            match &resolved.authorization_record {
                None => assert!(expected_record.is_null(), "{case_name}"),
                Some(record) => {
                    assert!(!expected_record.is_null(), "{case_name}");
                    assert_eq!(
                        record.id,
                        expected_record["id"].as_str().expect("record id"),
                        "{case_name}"
                    );
                    assert_eq!(
                        record.sha256,
                        expected_record["sha256"].as_str().expect("record sha"),
                        "{case_name}"
                    );
                    assert_eq!(
                        record.expires_at,
                        expected_record["expires_at"].as_str().expect("expires"),
                        "{case_name}"
                    );
                    let roles: Vec<&str> = expected_record["roles"]
                        .as_array()
                        .expect("roles")
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .collect();
                    assert_eq!(record.roles, roles, "{case_name}");
                }
            }
            let codes: Vec<&str> = resolved.violations.iter().map(|item| item.code).collect();
            let expected_codes: Vec<&str> = expected["violation_codes"]
                .as_array()
                .expect("violation codes")
                .iter()
                .filter_map(serde_json::Value::as_str)
                .collect();
            assert_eq!(codes, expected_codes, "{case_name}");
            // The Python validator consumes these context fields; verify they
            // describe the Rust resolver's final effective binding.
            let baseline = crate::policy::baseline().expect("baseline");
            for slot in profile::AUTHORIZED_SLOTS {
                let base = &baseline[slot];
                assert_eq!(
                    base.primary,
                    case["baseline"][slot]["primary"].as_str().expect("primary"),
                    "{case_name}"
                );
                let expected_fallbacks: Vec<&str> = case["baseline"][slot]["fallbacks"]
                    .as_array()
                    .expect("fallbacks")
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .collect();
                assert_eq!(base.fallbacks, expected_fallbacks, "{case_name}");
                let role = &resolved.effective.roles[slot];
                assert_eq!(
                    role.model,
                    case["roles"][slot]["model"].as_str().expect("model"),
                    "{case_name}"
                );
                assert_eq!(
                    role.agent,
                    case["roles"][slot]["agent"].as_str().expect("agent"),
                    "{case_name}"
                );
                assert_eq!(
                    role.effort.as_deref(),
                    case["roles"][slot]["effort"].as_str(),
                    "{case_name}"
                );
                let fallbacks: Vec<&str> = role
                    .fallbacks
                    .iter()
                    .map(|fallback| fallback.model.as_str())
                    .collect();
                let expected_role_fallbacks: Vec<&str> = case["roles"][slot]["fallbacks"]
                    .as_array()
                    .expect("role fallbacks")
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .collect();
                assert_eq!(fallbacks, expected_role_fallbacks, "{case_name}");
            }
            if let Some(validation_codes) = case["validation_codes"].as_array()
                && !validation_codes.is_empty()
            {
                assert_eq!(resolved.authorization, "NOT_AUTHORIZED", "{case_name}");
                for code in validation_codes {
                    let code = code.as_str().expect("validation code");
                    assert!(codes.contains(&code), "{case_name}: {code}");
                }
            }
        }

        // GV6's Runtime v2 part is explicitly BLOCKED; the AgyFlow-side
        // TOCTOU fixture proves the envelope digest binds the same snapshot
        // bytes and changes when those bytes change.
        let gv6 = root.join("gv6-toctou-runtime-v2");
        let initial = fs::read(gv6.join("records_initial/record.toml")).expect("initial");
        let changed = fs::read(gv6.join("records_changed/record.toml")).expect("changed");
        assert_ne!(initial, changed);
        let blocked: serde_json::Value =
            serde_json::from_slice(&fs::read(gv6.join("expected.json")).expect("gv6"))
                .expect("gv6 json");
        assert_eq!(blocked["status"], "BLOCKED");
        assert_eq!(
            blocked["runtime_v2"]["record_bytes_changed"]["reason"],
            "EFFECTIVE_CONFIG_MISMATCH"
        );
        assert_eq!(
            blocked["runtime_v2"]["baseline_overlap_or_duplicate_added"]["reason"],
            "ROUTE_UNAUTHORIZED"
        );
        let gv1_dir = root.join("gv1-authorize-r3r4");
        let gv1_case: serde_json::Value =
            serde_json::from_slice(&fs::read(gv1_dir.join("case.json")).expect("gv1 case"))
                .expect("gv1 case json");
        let gv1_profile = fs::read_to_string(gv1_dir.join("profile.toml")).expect("gv1 profile");
        let parsed = profile(&gv1_profile);
        let project = crate::project::Project {
            id: gv1_case["project_id"].as_str().expect("project").to_owned(),
            worktree_id: gv1_case["worktree_id"]
                .as_str()
                .expect("worktree")
                .to_owned(),
            root: PathBuf::from("/tmp/agyflow-golden-worktree"),
            git_common_dir: None,
            revision: None,
        };
        let policy = validated_policy(gv1_case["policy_fingerprint"].as_str().expect("policy"));
        let now = crate::authorization::parse_timestamp(gv1_case["now"].as_str().expect("now"))
            .expect("now");
        let mut digests = Vec::new();
        for (dir, raw) in [("records_initial", &initial), ("records_changed", &changed)] {
            let snapshot = RecordSnapshot::load(
                &crate::config::AuthorizationSettings {
                    dir: gv6.join(dir),
                    xdg: None,
                    xdg_missing: false,
                },
                &project,
            );
            let context = Context {
                snapshot,
                project_id: project.id.clone(),
                worktree_id: project.worktree_id.clone(),
                now,
            };
            let resolved = resolve_with_context(
                &parsed,
                &registry,
                &constraints,
                validate(&policy),
                EffectiveOrigin::File,
                &BTreeSet::new(),
                &BTreeMap::new(),
                Some(&context),
            )
            .expect("resolve gv6");
            assert_eq!(resolved.authorization, "AUTHORIZED");
            let record = resolved.authorization_record.expect("gv6 envelope");
            assert_eq!(record.sha256, hex(&Sha256::digest(raw)));
            digests.push(record.sha256);
        }
        assert_ne!(digests[0], digests[1]);

        // GV6 baseline mutation fixture: initial empty record set authorizes
        // the baseline Profile; records added after validation make the full
        // record-set gate fail closed (overlap or duplicate id).
        let baseline_case: serde_json::Value = serde_json::from_slice(
            &fs::read(gv6.join("baseline/case.json")).expect("baseline case"),
        )
        .expect("baseline case json");
        let baseline_profile =
            fs::read_to_string(gv6.join("baseline/profile.toml")).expect("baseline profile");
        let baseline_parsed = profile(&baseline_profile);
        let baseline_project = crate::project::Project {
            id: baseline_case["project_id"]
                .as_str()
                .expect("baseline project")
                .to_owned(),
            worktree_id: baseline_case["worktree_id"]
                .as_str()
                .expect("baseline worktree")
                .to_owned(),
            root: PathBuf::from("/tmp/agyflow-golden-worktree"),
            git_common_dir: None,
            revision: None,
        };
        let baseline_policy = validated_policy(
            baseline_case["policy_fingerprint"]
                .as_str()
                .expect("baseline policy"),
        );
        let baseline_now = crate::authorization::parse_timestamp(
            baseline_case["now"].as_str().expect("baseline now"),
        )
        .expect("baseline now");
        for (directory, expected_authorization, expected_codes_key) in [
            ("records_initial", "AUTHORIZED", "expected_initial_codes"),
            (
                "records_overlap",
                "NOT_AUTHORIZED",
                "expected_overlap_codes",
            ),
            (
                "records_duplicate",
                "NOT_AUTHORIZED",
                "expected_duplicate_codes",
            ),
        ] {
            let snapshot = RecordSnapshot::load(
                &crate::config::AuthorizationSettings {
                    dir: gv6.join("baseline").join(directory),
                    xdg: None,
                    xdg_missing: false,
                },
                &baseline_project,
            );
            let context = Context {
                snapshot,
                project_id: baseline_project.id.clone(),
                worktree_id: baseline_project.worktree_id.clone(),
                now: baseline_now,
            };
            let resolved = resolve_with_context(
                &baseline_parsed,
                &registry,
                &constraints,
                validate(&baseline_policy),
                EffectiveOrigin::File,
                &BTreeSet::new(),
                &BTreeMap::new(),
                Some(&context),
            )
            .expect("resolve baseline mutation");
            assert_eq!(
                resolved.authorization, expected_authorization,
                "{directory}"
            );
            assert!(resolved.authorization_record.is_none(), "{directory}");
            let actual_codes: Vec<&str> = resolved
                .violations
                .iter()
                .map(|violation| violation.code)
                .collect();
            let expected_codes: Vec<&str> =
                blocked["runtime_v2"]["baseline_overlap_or_duplicate_added"][expected_codes_key]
                    .as_array()
                    .expect("expected codes")
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .collect();
            assert_eq!(actual_codes, expected_codes, "{directory}");
        }
        assert_eq!(
            blocked["runtime_v2"]["baseline_overlap_or_duplicate_added"]["records_overlap"],
            "baseline/records_overlap"
        );
        assert_eq!(
            blocked["runtime_v2"]["baseline_overlap_or_duplicate_added"]["records_duplicate"],
            "baseline/records_duplicate"
        );
    }
    #[test]
    fn overlapping_active_records_fail_even_for_identity_profiles() {
        use std::fs;
        let temp = tempfile::tempdir().expect("tempdir");
        let project = test_project(temp.path());
        let records = temp.path().join("records");
        fs::create_dir_all(&records).expect("records");
        let registry = registry();
        let baseline_fp = profile::fingerprint(&profile(PROFILE));
        write_test_record(
            &records,
            "a.toml",
            "auth-identity-overlap-a",
            &baseline_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        write_test_record(
            &records,
            "b.toml",
            "auth-identity-overlap-b",
            &baseline_fp,
            &project.id,
            None,
            &["R3_PRIMARY_DEVELOPER", "R4_SECONDARY_DEVELOPER"],
            GOLDEN_NOT_BEFORE,
            GOLDEN_EXPIRES,
            "",
        );
        let result = resolve_recorded(PROFILE, &registry, &project, &records);
        assert_eq!(result.authorization, "NOT_AUTHORIZED");
        assert_eq!(
            codes(&result)
                .iter()
                .filter(|code| **code == "AUTHORIZATION_RECORD_AMBIGUOUS")
                .count(),
            2
        );
        assert!(result.authorization_record.is_none());
    }
}
