use std::{
    collections::BTreeMap,
    io::{self, Write},
    path::PathBuf,
};

use clap::{Parser, Subcommand};
use serde::Serialize;

use crate::{
    agents::{self, Capability},
    config::{self, Config},
    constraints, contract,
    effective::{self, Effective, EffectiveConfig, PolicyRef, Provenance},
    gate,
    policy::{self, Policy},
    probe::{self, Probe, Tool},
    profile,
    project::{self, Project},
    registry, runtime_adapter,
};

#[derive(Parser)]
#[command(version, about)]
pub struct Args {
    /// Read policy documents from this absolute directory
    #[arg(long, global = true, value_name = "DIR")]
    policy_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

impl Args {
    pub const fn json(&self) -> bool {
        matches!(
            self.command,
            Some(Command::Doctor { json: true })
                | Some(Command::Status { json: true })
                | Some(Command::Policy { json: true })
                | Some(Command::Gate { json: true, .. })
                | Some(Command::Contract { json: true })
                | Some(Command::Config {
                    command: ConfigCommand::Validate { json: true, .. }
                        | ConfigCommand::Show { json: true, .. }
                        | ConfigCommand::Explain { json: true, .. },
                })
                | Some(Command::Profiles {
                    command: ListCommand::List { json: true },
                })
                | Some(Command::Roles {
                    command: ListCommand::List { json: true },
                })
                | Some(Command::Agents {
                    command: ListCommand::List { json: true },
                })
                | Some(Command::Models {
                    command: ModelsCommand::List { json: true, .. },
                })
        )
    }
}

#[derive(Subcommand)]
enum Command {
    /// Check local prerequisites without model inference
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Initialize this worktree's local metadata
    Init,
    /// Show read-only project and Runtime bindings
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Check the authoritative routing contract
    Policy {
        #[arg(long)]
        json: bool,
    },
    /// Evaluate the deterministic pre-dispatch gate
    Gate {
        #[arg(long)]
        json: bool,
        /// Role alias or V4.2 routing role name
        #[arg(long)]
        role: Option<String>,
        /// Git revision to bind; defaults to the current HEAD
        #[arg(long)]
        revision: Option<String>,
    },
    /// Print the Runtime interface contract
    Contract {
        #[arg(long)]
        json: bool,
    },
    /// Inspect Profile documents without touching the Runtime
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// List visible Profile documents
    Profiles {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// List Role Registry slots
    Roles {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// List the built-in Agent registry
    Agents {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// List authoritative Registry models
    Models {
        #[command(subcommand)]
        command: ModelsCommand,
    },
    /// Check whether a dedicated native session can be started
    Start {
        #[arg(long)]
        dry_run: bool,
    },
    /// Check whether an existing dedicated native session can be resumed
    Resume {
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Resolve a Profile and report the full validation pipeline
    Validate {
        /// Profile name under $XDG_CONFIG_HOME/agyflow/profiles
        #[arg(long)]
        profile: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Print the Effective Configuration of a Profile
    Show {
        /// Profile name under $XDG_CONFIG_HOME/agyflow/profiles
        #[arg(long)]
        profile: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Explain the source of one Effective Configuration field
    Explain {
        /// Profile name under $XDG_CONFIG_HOME/agyflow/profiles
        #[arg(long)]
        profile: Option<String>,
        /// Dotted field path, for example roles.R3_PRIMARY_DEVELOPER.model
        #[arg(long)]
        field: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum ListCommand {
    /// Print the entries
    List {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum ModelsCommand {
    /// Print Registry entries, optionally filtered to a role
    List {
        /// Only entries authorized and usable for this role slot
        #[arg(long)]
        role: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Config(#[from] config::Error),
    #[error(transparent)]
    Project(#[from] project::Error),
    #[error("policy directory override is not allowed for authorization commands")]
    PolicyOverride,
    #[error("report could not be written")]
    Output,
}

#[derive(Serialize)]
struct Status<'a> {
    project: &'a Project,
    initialized: bool,
    policy: &'a Policy,
    blocked_reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<&'static str>,
}

#[derive(Serialize)]
struct Doctor<'a> {
    status: Status<'a>,
    cli: [Probe; 3],
    project_identity: &'static str,
    project_config: &'static str,
    authentication: &'static str,
    model_availability: &'static str,
    native_plugin: &'static str,
    launch: &'static str,
}

#[derive(Serialize)]
struct ConfigReport {
    schema: &'static str,
    version: u32,
    command: &'static str,
    state: &'static str,
    validation: &'static str,
    authorization: &'static str,
    binding: &'static str,
    stage: &'static str,
    dry_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    profile: Option<ProfileSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    policy: Option<PolicySummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    constraints: Option<ConstraintSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    effective: Option<Effective>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fingerprint_input: Option<String>,
    sources: Vec<profile::Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provenance: Option<BTreeMap<String, Provenance>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    explain: Option<Explain>,
    #[serde(skip_serializing_if = "Option::is_none")]
    profiles: Option<Vec<ProfileEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    roles: Option<Vec<RoleEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agents: Option<Vec<AgentEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    models: Option<Vec<ModelEntry>>,
    pending: Vec<&'static str>,
    violations: Vec<profile::Violation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<&'static str>,
}

#[derive(Serialize)]
struct ProfileSummary {
    name: String,
    fingerprint: String,
    path: String,
}

#[derive(Serialize)]
struct PolicySummary {
    version: Option<&'static str>,
    fingerprint: Option<String>,
    source: &'static str,
    validation: &'static str,
}

#[derive(Serialize)]
struct ConstraintSummary {
    version: String,
    fingerprint: String,
}

#[derive(Serialize)]
struct Explain {
    field: String,
    value: serde_json::Value,
    winner: &'static str,
    shadowed: Vec<&'static str>,
}

#[derive(Serialize)]
struct ProfileEntry {
    name: String,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    fingerprint: Option<String>,
    selected: bool,
    allowed_for_project: bool,
    validation: &'static str,
    authorization: &'static str,
    violations: Vec<profile::Violation>,
}

#[derive(Serialize)]
struct RoleEntry {
    slot: &'static str,
    authorization: &'static str,
    max_fallbacks: usize,
    required_effort: Option<String>,
}

#[derive(Serialize)]
struct AgentEntry {
    id: &'static str,
    cli: &'static str,
    capabilities: BTreeMap<&'static str, &'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    executable: Option<PathBuf>,
}

#[derive(Serialize)]
struct ModelEntry {
    key: String,
    cli: String,
    provider: Option<String>,
    model_id: String,
    enabled: bool,
    fallback_eligible: bool,
    authorization_scope: Vec<String>,
    default_effort: String,
    supported_efforts: Vec<String>,
}

#[derive(Serialize)]
struct Launch<'a> {
    mode: &'static str,
    result: &'static str,
    dry_run: bool,
    status: Status<'a>,
    native_plugin: &'static str,
    antigravity_executable: Option<PathBuf>,
    verified_launch_arguments: [&'static str; 0],
    blockers: Vec<&'static str>,
}

pub fn report_error(error: &Error, json: bool) {
    if json && !matches!(error, Error::Output) {
        let value = serde_json::json!({ "state": "FAIL", "error": error.to_string() });
        if emit(&value, true, 2).is_ok() {
            return;
        }
    }
    eprintln!("BLOCKED: {error}");
}

pub fn run(args: Args) -> Result<u8, Error> {
    let project = Project::discover()?;
    let initialized = project.configured()?;
    if matches!(args.command, Some(Command::Init)) {
        let created = project.init()?;
        write_line(if created {
            "Project metadata created"
        } else {
            "Project metadata already initialized"
        })?;
        return Ok(0);
    }
    if args.policy_dir.is_some()
        && matches!(
            args.command,
            Some(Command::Gate { .. }) | Some(Command::Start { .. }) | Some(Command::Resume { .. })
        )
    {
        return Err(Error::PolicyOverride);
    }
    let config = Config::load(args.policy_dir.as_deref())?;
    let policy = Policy::inspect(&config);
    let blocked_reason = if policy.validation() != "PASS" {
        "Authoritative V4.2 policy validation failed"
    } else {
        policy.runtime.blocked_reason
    };
    let status = Status {
        project: &project,
        initialized,
        policy: &policy,
        blocked_reason,
        next: args
            .command
            .is_none()
            .then_some("agyflow start --dry-run or agyflow doctor"),
    };
    match args.command {
        None | Some(Command::Status { json: false }) => emit(&status, false, 0),
        Some(Command::Status { json: true }) => emit(&status, true, 0),
        Some(Command::Init) => Ok(0),
        Some(Command::Policy { json }) => emit(
            &policy,
            json,
            u8::from(policy.validation() != "PASS" || policy.runtime.binding != "PASS") * 2,
        ),
        Some(Command::Gate {
            json,
            role,
            revision,
        }) => {
            let role = role.as_deref().unwrap_or("developer");
            let revision = revision
                .as_deref()
                .or(project.revision.as_deref())
                .unwrap_or("");
            let decision = gate::evaluate(
                &policy,
                &project,
                initialized,
                role,
                revision,
                &runtime_adapter::UnavailableRuntime,
            );
            let code = if decision.decision == "ALLOW" { 0 } else { 2 };
            emit(&decision, json, code)
        }
        Some(Command::Contract { json }) => emit(&contract::document(), json, 0),
        Some(Command::Config { command }) => match command {
            ConfigCommand::Validate { profile, json } => {
                validate(&config, &policy, profile.as_deref(), json)
            }
            ConfigCommand::Show { profile, json } => {
                show(&config, &policy, profile.as_deref(), json)
            }
            ConfigCommand::Explain {
                profile,
                field,
                json,
            } => explain(&config, &policy, profile.as_deref(), &field, json),
        },
        Some(Command::Profiles {
            command: ListCommand::List { json },
        }) => profiles_list(&config, &policy, json),
        Some(Command::Roles {
            command: ListCommand::List { json },
        }) => roles_list(json),
        Some(Command::Agents {
            command: ListCommand::List { json },
        }) => agents_list(&config, &project, json),
        Some(Command::Models {
            command: ModelsCommand::List { role, json },
        }) => models_list(&config, role.as_deref(), json),
        Some(Command::Doctor { json }) => {
            let cli = [
                (Tool::Antigravity, &config.cli.agy),
                (Tool::OpenCode, &config.cli.opencode),
                (Tool::Codex, &config.cli.codex),
            ]
            .map(|(tool, path)| {
                probe::inspect(
                    tool,
                    probe::resolve(tool, path.as_deref(), &project.root, &config.home),
                    &project.root,
                )
            });
            let fail = policy.validation() != "PASS"
                || policy.runtime.binding != "PASS"
                || cli.iter().any(|probe| probe.state == "FAIL");
            emit(
                &Doctor {
                    status,
                    cli,
                    project_identity: "PASS",
                    project_config: if initialized { "PASS" } else { "WARN" },
                    authentication: "UNVERIFIED",
                    model_availability: "UNVERIFIED",
                    native_plugin: "UNVERIFIED",
                    launch: "BLOCKED",
                },
                json,
                if fail { 2 } else { 0 },
            )
        }
        Some(Command::Start { dry_run }) => launch(status, &config, "start", dry_run),
        Some(Command::Resume { dry_run }) => launch(status, &config, "resume", dry_run),
    }
}

fn empty_report(command: &'static str) -> ConfigReport {
    ConfigReport {
        schema: "agyflow.config",
        version: 1,
        command,
        state: "PASS",
        validation: "PASS",
        authorization: "NOT_AUTHORIZED",
        binding: "NOT_BOUND",
        stage: "STRUCTURE",
        dry_run: true,
        profile: None,
        policy: None,
        constraints: None,
        effective: None,
        fingerprint: None,
        fingerprint_input: None,
        sources: Vec::new(),
        provenance: None,
        explain: None,
        profiles: None,
        roles: None,
        agents: None,
        models: None,
        pending: vec!["RESOLVE", "AUTHORIZE", "BIND"],
        violations: Vec::new(),
        next: None,
    }
}

fn stage(report: &mut ConfigReport, name: &'static str, pending: &[&'static str]) {
    report.stage = name;
    report.pending = pending.to_vec();
}

fn fail(report: &mut ConfigReport, code: &'static str, path: &str) {
    report.state = "FAIL";
    report.validation = "FAIL";
    report.violations.push(profile::Violation {
        code,
        path: path.to_owned(),
    });
}

fn policy_summary(policy: &Policy) -> PolicySummary {
    PolicySummary {
        version: policy.version(),
        fingerprint: policy.fingerprint().map(str::to_owned),
        source: policy.source(),
        validation: policy.validation(),
    }
}

/// Runs STRUCTURE, RESOLVE and AUTHORIZE for one selected Profile. BIND stays
/// pending because the Runtime contract has no verified handoff yet.
fn pipeline(
    config: &Config,
    policy: &Policy,
    command: &'static str,
    name: Option<&str>,
) -> (ConfigReport, Option<EffectiveConfig>) {
    let mut report = empty_report(command);
    if let Some((path, sha256)) = &config.global_source {
        report.sources.push(profile::Source {
            kind: "GLOBAL",
            id: None,
            path: path.to_string_lossy().into_owned(),
            sha256: sha256.clone(),
        });
    }
    report.policy = Some(policy_summary(policy));
    let Some(name) = name else {
        // Nothing was read, so nothing can be reported as valid.
        fail(&mut report, "PROFILE_NOT_RESOLVED", "profile");
        return (report, None);
    };
    let (parsed, path) = match profile::load(name) {
        Ok(loaded) => loaded,
        Err(profile::LoadError::Invalid(violations)) => {
            report.state = "FAIL";
            report.validation = "FAIL";
            report.violations = violations;
            return (report, None);
        }
        Err(profile::LoadError::Unknown) => {
            fail(&mut report, "PROFILE_UNKNOWN", "profile");
            return (report, None);
        }
        Err(profile::LoadError::Path) => {
            fail(&mut report, "PROFILE_PATH_INVALID", "profile");
            return (report, None);
        }
    };
    let fingerprint = profile::fingerprint(&parsed);
    report.sources.push(profile::Source {
        kind: "PROFILE",
        id: Some(parsed.name.clone()),
        path: path.clone(),
        sha256: parsed.source_sha256.clone(),
    });
    report.profile = Some(ProfileSummary {
        name: parsed.name.clone(),
        fingerprint,
        path,
    });

    stage(&mut report, "RESOLVE", &["AUTHORIZE", "BIND"]);
    let Some(registry) = policy::registry(config) else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "registry");
        return (report, None);
    };
    let Ok(constraints) = constraints::load() else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "constraints");
        return (report, None);
    };
    report.constraints = Some(ConstraintSummary {
        version: constraints::version().to_string(),
        fingerprint: constraints::fingerprint().to_string(),
    });
    let Some(policy_ref) = PolicyRef::new(policy) else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "policy");
        return (report, None);
    };
    let Ok(resolved) = effective::resolve(&parsed, &registry, &constraints, policy_ref) else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "authorization");
        return (report, None);
    };
    report.validation = "PASS";
    stage(&mut report, "AUTHORIZE", &["BIND"]);
    report.authorization = resolved.authorization;
    report.effective = Some(resolved.effective.clone());
    report.fingerprint = Some(resolved.fingerprint.clone());
    report.fingerprint_input = Some(resolved.fingerprint_input.clone());
    report.provenance = Some(resolved.provenance.clone());
    report.violations = resolved.violations.clone();
    if resolved.authorization != "AUTHORIZED" {
        report.next = Some("Resolve the listed violations before requesting Runtime binding");
    }
    (report, Some(resolved))
}

fn validate(config: &Config, policy: &Policy, name: Option<&str>, json: bool) -> Result<u8, Error> {
    let (report, _) = pipeline(config, policy, "config.validate", name);
    let code = u8::from(report.validation != "PASS" || report.authorization != "AUTHORIZED") * 2;
    emit(&report, json, code)
}

fn show(config: &Config, policy: &Policy, name: Option<&str>, json: bool) -> Result<u8, Error> {
    let (mut report, resolved) = pipeline(config, policy, "config.show", name);
    if !json {
        // The text view stays a binding summary; provenance detail is JSON-only.
        report.provenance = None;
    }
    if resolved.is_none() {
        report.provenance = None;
    }
    let code = u8::from(report.validation != "PASS" || report.authorization != "AUTHORIZED") * 2;
    emit(&report, json, code)
}

fn explain(
    config: &Config,
    policy: &Policy,
    name: Option<&str>,
    field: &str,
    json: bool,
) -> Result<u8, Error> {
    let (mut report, resolved) = pipeline(config, policy, "config.explain", name);
    let Some(resolved) = resolved else {
        return emit(&report, json, 2);
    };
    let value = serde_json::to_value(&resolved.effective).map_err(|_| Error::Output)?;
    // Explain answers one leaf field: scalars and arrays qualify, an object is
    // a subtree and fails closed rather than reporting a provenance the value
    // lacks. `required_capabilities` and `fallbacks` carry provenance and stay
    // answerable even when the array is empty.
    let field_value = lookup_path(&value, field).filter(|field_value| !field_value.is_object());
    let Some(field_value) = field_value else {
        report.state = "FAIL";
        report.validation = "FAIL";
        report.authorization = "NOT_AUTHORIZED";
        report.violations = vec![profile::Violation {
            code: "CONFIG_FIELD_UNKNOWN",
            path: "field".to_owned(),
        }];
        return emit(&report, json, 2);
    };
    // A sub-path such as `roles.X.fallbacks.0.model` inherits the provenance
    // of the nearest declared ancestor; resolver-owned fields are BUILTIN.
    let provenance = provenance_prefix(field).find_map(|prefix| resolved.provenance.get(prefix));
    let (winner, shadowed) = provenance.map_or(("BUILTIN", Vec::new()), |provenance| {
        (provenance.winner, provenance.shadowed.clone())
    });
    report.explain = Some(Explain {
        field: field.to_owned(),
        value: field_value.clone(),
        winner,
        shadowed,
    });
    // Exit status is the same authorization verdict as `validate`/`show`;
    // a per-field answer must not turn an unauthorized Profile into a pass.
    let code = u8::from(report.validation != "PASS" || report.authorization != "AUTHORIZED") * 2;
    emit(&report, json, code)
}

fn provenance_prefix(field: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(field), |current| {
        current
            .rfind('.')
            .map(|index| current.get(..index).unwrap_or(current))
    })
}

fn lookup_path<'a>(value: &'a serde_json::Value, field: &str) -> Option<&'a serde_json::Value> {
    field.split('.').try_fold(value, |current, segment| {
        if let Some(index) = segment.parse::<usize>().ok().filter(|_| current.is_array()) {
            current.get(index)
        } else {
            current.get(segment)
        }
    })
}

fn profiles_list(config: &Config, policy: &Policy, json: bool) -> Result<u8, Error> {
    let mut report = empty_report("profiles.list");
    report.stage = "STRUCTURE";
    report.pending = Vec::new();
    report.provenance = None;
    if let Some((path, sha256)) = &config.global_source {
        report.sources.push(profile::Source {
            kind: "GLOBAL",
            id: None,
            path: path.to_string_lossy().into_owned(),
            sha256: sha256.clone(),
        });
    }
    report.policy = Some(policy_summary(policy));
    let names = match profile::list_names() {
        Ok(names) => names,
        // Enumeration is all-or-nothing: any failure would otherwise read as
        // "no Profiles" and pass.
        Err(_) => {
            fail(&mut report, "PROFILE_PATH_INVALID", "profiles");
            return emit(&report, json, 2);
        }
    };
    // Resolve every parseable Profile so `authorization` is the resolver's
    // answer, not a placeholder. Selection itself waits for global schema 2.
    let registry = policy::registry(config);
    let constraints = constraints::load().ok();
    if constraints.is_some() {
        report.constraints = Some(ConstraintSummary {
            version: constraints::version().to_string(),
            fingerprint: constraints::fingerprint().to_string(),
        });
    }
    let policy_ref = PolicyRef::new(policy);
    let mut profiles = Vec::new();
    for (name, path) in names {
        match profile::load(&name) {
            Ok((parsed, _)) => {
                let mut entry = ProfileEntry {
                    name,
                    path,
                    fingerprint: Some(profile::fingerprint(&parsed)),
                    selected: false,
                    allowed_for_project: false,
                    validation: "PASS",
                    authorization: "NOT_AUTHORIZED",
                    violations: Vec::new(),
                };
                if let (Some(registry), Some(constraints), Some(policy_ref)) =
                    (&registry, &constraints, policy_ref)
                {
                    match effective::resolve(&parsed, registry, constraints, policy_ref) {
                        Ok(resolved) => {
                            entry.authorization = resolved.authorization;
                            entry.violations = resolved.violations;
                        }
                        Err(_) => {
                            entry.validation = "FAIL";
                            entry.violations = vec![profile::Violation {
                                code: "PROFILE_NOT_AUTHORIZED",
                                path: "authorization".to_owned(),
                            }];
                        }
                    }
                }
                profiles.push(entry);
            }
            Err(profile::LoadError::Invalid(violations)) => profiles.push(ProfileEntry {
                name,
                path,
                fingerprint: None,
                selected: false,
                allowed_for_project: false,
                validation: "FAIL",
                authorization: "NOT_AUTHORIZED",
                violations,
            }),
            Err(profile::LoadError::Unknown) => profiles.push(ProfileEntry {
                name,
                path,
                fingerprint: None,
                selected: false,
                allowed_for_project: false,
                validation: "FAIL",
                authorization: "NOT_AUTHORIZED",
                violations: vec![profile::Violation {
                    code: "PROFILE_UNKNOWN",
                    path: "profile".to_owned(),
                }],
            }),
            Err(profile::LoadError::Path) => profiles.push(ProfileEntry {
                name,
                path,
                fingerprint: None,
                selected: false,
                allowed_for_project: false,
                validation: "FAIL",
                authorization: "NOT_AUTHORIZED",
                violations: vec![profile::Violation {
                    code: "PROFILE_PATH_INVALID",
                    path: "profile".to_owned(),
                }],
            }),
        }
    }
    report.profiles = Some(profiles);
    emit(&report, json, 0)
}

fn roles_list(json: bool) -> Result<u8, Error> {
    let mut report = empty_report("roles.list");
    report.stage = "STRUCTURE";
    report.pending = Vec::new();
    report.provenance = None;
    let Ok(constraints) = constraints::load() else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "constraints");
        return emit(&report, json, 2);
    };
    // Same guard `profile::load` applies: a divergence between the compiled
    // table and the reviewed constraints is not a fact to report.
    if constraints.slot_names() != Some(profile::AUTHORIZED_SLOTS) {
        fail(&mut report, "PROFILE_SCHEMA_INVALID", "constraints");
        return emit(&report, json, 2);
    }
    report.roles = Some(
        profile::KNOWN_SLOTS
            .iter()
            .copied()
            .map(|slot| RoleEntry {
                slot,
                authorization: if profile::AUTHORIZED_SLOTS.contains(&slot) {
                    "AUTHORIZED"
                } else {
                    "KNOWN_NOT_AUTHORIZED"
                },
                max_fallbacks: constraints.fallback_count(slot).unwrap_or(0),
                required_effort: constraints.role_effort(slot).map(str::to_owned),
            })
            .collect(),
    );
    emit(&report, json, 0)
}

fn agents_list(config: &Config, project: &Project, json: bool) -> Result<u8, Error> {
    let mut report = empty_report("agents.list");
    report.stage = "STRUCTURE";
    report.pending = Vec::new();
    report.provenance = None;
    let mut violations = Vec::new();
    let mut entries = Vec::new();
    for agent in agents::all() {
        let Some(tool) = cli_tool(agent.cli) else {
            // The frozen table only holds reviewed CLIs; if it grows, report
            // the gap instead of probing another tool's configured path.
            violations.push(profile::Violation {
                code: "AGENT_UNREGISTERED",
                path: format!("agents.{}", agent.cli),
            });
            continue;
        };
        let configured = match tool {
            Tool::Antigravity => config.cli.agy.as_ref(),
            Tool::OpenCode => config.cli.opencode.as_ref(),
            Tool::Codex => config.cli.codex.as_ref(),
        };
        let executable = probe::resolve(
            tool,
            configured.map(PathBuf::as_path),
            &project.root,
            &config.home,
        );
        let capabilities = [
            "model_call",
            "read_only",
            "worktree_write",
            "effort_control",
            "session_ref",
            "tool_permissions",
        ]
        .into_iter()
        .map(|name| {
            let state = agent.capability(name).map_or("UNKNOWN", capability_state);
            (name, state)
        })
        .collect();
        entries.push(AgentEntry {
            id: agent.cli,
            cli: agent.cli,
            capabilities,
            executable,
        });
    }
    report.agents = Some(entries);
    report.violations = violations;
    emit(&report, json, 0)
}

/// Maps a frozen-table CLI name to the probe target. `None` is a review gap,
/// never a reason to probe a different tool.
fn cli_tool(cli: &str) -> Option<Tool> {
    match cli {
        "agy" => Some(Tool::Antigravity),
        "opencode" => Some(Tool::OpenCode),
        "codex" => Some(Tool::Codex),
        _ => None,
    }
}

fn capability_state(capability: Capability) -> &'static str {
    match capability {
        Capability::Verified => "VERIFIED",
        Capability::Declared => "DECLARED",
        Capability::Unverified => "UNVERIFIED",
    }
}

fn models_list(config: &Config, role: Option<&str>, json: bool) -> Result<u8, Error> {
    let mut report = empty_report("models.list");
    report.stage = "STRUCTURE";
    report.pending = Vec::new();
    report.provenance = None;
    if let Some(role) = role
        && !profile::KNOWN_SLOTS.contains(&role)
    {
        fail(&mut report, "ROLE_UNKNOWN", "role");
        return emit(&report, json, 2);
    }
    let Some(registry) = policy::registry(config) else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "registry");
        return emit(&report, json, 2);
    };
    let mut models = Vec::new();
    for (key, model) in &registry.models {
        let safe = registry::safe_model_id(&model.model_id);
        // An unsafe identifier is an integrity signal about the Registry, so
        // `--role` must not hide it by filtering the entry out.
        if !safe {
            report.violations.push(profile::Violation {
                code: "MODEL_ID_UNSAFE",
                path: format!("models.{key}.model_id"),
            });
        }
        if let Some(role) = role
            && (!model.enabled
                || registry.is_excluded(model)
                || !safe
                || !registry::is_authorized_for(model, role))
        {
            continue;
        }
        models.push(ModelEntry {
            key: key.clone(),
            cli: model.cli.clone(),
            provider: model.provider.clone(),
            model_id: if safe {
                model.model_id.clone()
            } else {
                "[REDACTED]".to_owned()
            },
            enabled: model.enabled,
            fallback_eligible: model.fallback_eligible,
            authorization_scope: model.authorization_scope.clone(),
            default_effort: model.default_effort.clone(),
            supported_efforts: model.supported_efforts.clone(),
        });
    }
    report.models = Some(models);
    emit(&report, json, 0)
}

fn launch(
    status: Status<'_>,
    config: &Config,
    mode: &'static str,
    dry_run: bool,
) -> Result<u8, Error> {
    let executable = probe::resolve(
        Tool::Antigravity,
        config.cli.agy.as_deref(),
        &status.project.root,
        &config.home,
    );
    let mut blockers = vec![
        status.policy.runtime.blocked_reason,
        "Dedicated Antigravity agent and enforced tool permissions are unverified",
        "Antigravity launch compatibility and ownership handoff are unverified",
    ];
    if executable.is_none() {
        blockers.push("Antigravity executable unavailable");
    }
    if status.policy.validation() != "PASS" {
        blockers.push("Authoritative V4.2 policy validation failed");
    }
    if !status.initialized {
        blockers.push("Project metadata is not initialized");
    }
    if mode == "resume" {
        blockers
            .push("No verified Runtime session reference tied to project, policy and Git revision");
    }
    // The installed Runtime has no verified handoff API. Do not construct a
    // process or accept a caller-supplied session as a substitute.
    emit(
        &Launch {
            mode,
            dry_run,
            status,
            result: "BLOCKED",
            native_plugin: "UNVERIFIED",
            antigravity_executable: executable,
            verified_launch_arguments: [],
            blockers,
        },
        false,
        2,
    )
}

fn emit<T: Serialize>(value: &T, json: bool, code: u8) -> Result<u8, Error> {
    if json {
        let stdout = io::stdout();
        let mut output = stdout.lock();
        serde_json::to_writer_pretty(&mut output, value).map_err(|_| Error::Output)?;
        writeln!(output).map_err(|_| Error::Output)?;
    } else {
        let value = serde_json::to_value(value).map_err(|_| Error::Output)?;
        let mut output = io::stdout().lock();
        print_fields(&mut output, "", &value).map_err(|_| Error::Output)?;
    }
    Ok(code)
}

fn print_fields(writer: &mut impl Write, key: &str, value: &serde_json::Value) -> io::Result<()> {
    match value {
        serde_json::Value::Object(fields) => {
            for (name, child) in fields {
                let path = if key.is_empty() {
                    name.to_owned()
                } else {
                    format!("{key}.{name}")
                };
                print_fields(writer, &path, child)?;
            }
            Ok(())
        }
        value => writeln!(writer, "{key} = {value}"),
    }
}

fn write_line(line: &str) -> Result<(), Error> {
    writeln!(io::stdout().lock(), "{line}").map_err(|_| Error::Output)
}
