//! CLI override parsing and application (CLI contract §4–§5, CFG-CLI-01…10).
//!
//! Overrides are per-field and diagnostic-only. They are applied to a copy of
//! the parsed Profile before resolution, so every mandatory constraint and the
//! Schema §7.2 authorization predicate still run on the final values. Nothing
//! here can widen authorization or mint an authorization record.
//!
//! Two invariants keep an override from impersonating a file configuration:
//! the effective `origin` becomes `CLI_OVERRIDE`, and each overridden field's
//! provenance winner becomes `CLI_OVERRIDE`. The file's Profile fingerprint is
//! untouched because it is computed from the original document bytes.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    gate,
    profile::{self, Profile, Violation},
    registry::Registry,
};

pub(crate) const EFFORTS: [&str; 6] = ["low", "medium", "high", "xhigh", "max", "ultra"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Model,
    Effort,
}

impl Field {
    const fn name(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Effort => "effort",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Override {
    slot: &'static str,
    field: Field,
    value: String,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct Overrides {
    entries: Vec<Override>,
}

/// The exact field paths an override changed, plus whether the original file
/// declared each of those fields. Provenance needs the pre-override
/// declaration state: an effort override on a role that omitted `effort`
/// shadows `BUILTIN`, not `PROFILE`.
#[derive(Debug, Default, Clone)]
pub(crate) struct AppliedOverrides {
    pub(crate) changed: BTreeSet<String>,
    pub(crate) original_declared: BTreeMap<String, bool>,
}

impl Overrides {
    pub(crate) const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Parses `--role-model` and `--role-effort` values in argument order.
    /// All violations are collected, in the same order as the inputs, so a
    /// caller can report every defect at once.
    pub(crate) fn parse(models: &[String], efforts: &[String]) -> Result<Self, Vec<Violation>> {
        let mut violations = Vec::new();
        let mut entries: Vec<Override> = Vec::new();
        for (raw, field) in models
            .iter()
            .map(|raw| (raw, Field::Model))
            .chain(efforts.iter().map(|raw| (raw, Field::Effort)))
        {
            let Some((role, value)) = split(raw) else {
                violations.push(violation("OVERRIDE_SYNTAX_INVALID", "role"));
                continue;
            };
            // Aliases resolve to an authorized slot; a known-but-unauthorized
            // slot name is distinguishable from a typo, which keeps the error
            // vocabulary honest without echoing the caller's string.
            let slot = match gate::normalize_role(role) {
                Some(slot) => slot,
                None if profile::KNOWN_SLOTS.contains(&role) => {
                    violations.push(violation("ROLE_NOT_AUTHORIZED", "role"));
                    continue;
                }
                None => {
                    violations.push(violation("ROLE_UNKNOWN", "role"));
                    continue;
                }
            };
            let path = format!("roles.{slot}.{}", field.name());
            if field == Field::Model {
                // Agent, provider and raw model identifiers are never
                // caller-selectable; only a Registry key has this grammar.
                if !model_key(value) {
                    violations.push(violation("OVERRIDE_FIELD_NOT_ALLOWED", &path));
                    continue;
                }
            } else if !EFFORTS.contains(&value) {
                violations.push(violation("EFFORT_UNSUPPORTED", &path));
                continue;
            }
            if entries
                .iter()
                .any(|entry| entry.slot == slot && entry.field == field)
            {
                violations.push(violation("CONFIG_SOURCE_CONFLICT", &path));
                continue;
            }
            entries.push(Override {
                slot,
                field,
                value: value.to_owned(),
            });
        }
        if violations.is_empty() {
            Ok(Self { entries })
        } else {
            Err(violations)
        }
    }

    /// Applies the overrides to a parsed Profile and returns the exact field
    /// paths that changed, for provenance. A model override also adopts the
    /// Registry entry's CLI and provider: those are properties of the key, not
    /// caller input, and are attributed to the CLI override as well. An
    /// unknown key changes only `model`, so the resolver reports `MODEL_UNKNOWN`
    /// and redacts the value.
    pub(crate) fn apply(
        &self,
        profile: &mut Profile,
        registry: &Registry,
    ) -> AppliedOverrides {
        let mut applied = AppliedOverrides::default();
        for entry in &self.entries {
            let Some(binding) = profile.roles.get_mut(entry.slot) else {
                continue;
            };
            match entry.field {
                Field::Model => {
                    let model_path = format!("roles.{}.model", entry.slot);
                    applied.changed.insert(model_path.clone());
                    applied.original_declared.insert(model_path, true);
                    binding.model = entry.value.clone();
                    if let Some(model) = registry.model(&entry.value) {
                        binding.agent = model.cli.clone();
                        binding.provider = model.provider.clone().unwrap_or_default();
                        for field in ["agent", "provider"] {
                            let path = format!("roles.{}.{field}", entry.slot);
                            applied.changed.insert(path.clone());
                            applied.original_declared.insert(path, true);
                        }
                    }
                }
                Field::Effort => {
                    let effort_path = format!("roles.{}.effort", entry.slot);
                    applied
                        .original_declared
                        .insert(effort_path.clone(), binding.effort.is_some());
                    binding.effort = Some(entry.value.clone());
                    applied.changed.insert(effort_path);
                }
            }
        }
        applied
    }
}

/// Splits `A=B` and rejects empty halves plus values that could smuggle a
/// flag, whitespace or a control character.
fn split(raw: &str) -> Option<(&str, &str)> {
    let (role, value) = raw.split_once('=')?;
    if role.is_empty() || value.is_empty() {
        return None;
    }
    if value.starts_with('-')
        || value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return None;
    }
    Some((role, value))
}

fn model_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn violation(code: &'static str, path: &str) -> Violation {
    Violation {
        code,
        path: path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn syntax_and_vocabulary_fail_closed() {
        for (models, efforts, code, path) in [
            (
                args(&["developer"]),
                args(&[]),
                "OVERRIDE_SYNTAX_INVALID",
                "role",
            ),
            (
                args(&["developer="]),
                args(&[]),
                "OVERRIDE_SYNTAX_INVALID",
                "role",
            ),
            (
                args(&["developer=-x"]),
                args(&[]),
                "OVERRIDE_SYNTAX_INVALID",
                "role",
            ),
            (args(&["nobody=key"]), args(&[]), "ROLE_UNKNOWN", "role"),
            (
                args(&["R9_FINAL_AUDITOR=key"]),
                args(&[]),
                "ROLE_NOT_AUTHORIZED",
                "role",
            ),
            (
                args(&["developer=provider/model-id"]),
                args(&[]),
                "OVERRIDE_FIELD_NOT_ALLOWED",
                "roles.R3_PRIMARY_DEVELOPER.model",
            ),
            (
                args(&[]),
                args(&["developer=turbo"]),
                "EFFORT_UNSUPPORTED",
                "roles.R3_PRIMARY_DEVELOPER.effort",
            ),
        ] {
            let violations = Overrides::parse(&models, &efforts)
                .expect_err("invalid overrides must be rejected");
            assert_eq!(violations[0].code, code);
            assert_eq!(violations[0].path, path);
        }
    }

    #[test]
    fn duplicate_overrides_are_a_conflict() {
        let violations = Overrides::parse(&args(&["developer=a", "R3_PRIMARY_DEVELOPER=b"]), &[])
            .expect_err("duplicate overrides must conflict");
        assert_eq!(violations[0].code, "CONFIG_SOURCE_CONFLICT");
        assert_eq!(violations[0].path, "roles.R3_PRIMARY_DEVELOPER.model");
    }

    #[test]
    fn aliases_normalise_to_the_canonical_slot() {
        let overrides = Overrides::parse(&args(&["complex_developer=key"]), &[])
            .expect("an alias must resolve");
        assert_eq!(overrides.entries[0].slot, "R3_PRIMARY_DEVELOPER");
        assert_eq!(overrides.entries[0].value, "key");
    }
}
