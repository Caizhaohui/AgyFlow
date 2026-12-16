use std::{
    collections::BTreeMap,
    io::{self, Write},
    path::PathBuf,
};

use clap::{Parser, Subcommand};
use serde::Serialize;

use crate::{
    agents::{self, Capability},
    authorization,
    config::{self, Config},
    constraints, contract,
    effective::{self, Effective, EffectiveConfig, EffectiveOrigin, PolicyRef, Provenance},
    gate,
    overrides::Overrides,
    policy::Policy,
    probe::{self, Probe, Tool},
    profile,
    project::{self, Project},
    registry, runtime_adapter,
    selection::{self, Selection},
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
            Some(Command::Doctor { json: true, .. })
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
        /// Resolve this Profile as a diagnostic only
        #[arg(long)]
        profile: Option<String>,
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
        /// Diagnostic-only; rejected by authorization commands
        #[arg(long = "role-model", value_name = "ROLE=KEY")]
        role_model: Vec<String>,
        /// Diagnostic-only; rejected by authorization commands
        #[arg(long = "role-effort", value_name = "ROLE=EFFORT")]
        role_effort: Vec<String>,
        /// Restate the resolved Profile; a mismatch is rejected
        #[arg(long)]
        profile: Option<String>,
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
        /// Diagnostic-only; rejected by authorization commands
        #[arg(long = "role-model", value_name = "ROLE=KEY")]
        role_model: Vec<String>,
        /// Diagnostic-only; rejected by authorization commands
        #[arg(long = "role-effort", value_name = "ROLE=EFFORT")]
        role_effort: Vec<String>,
        /// Restate the resolved Profile; a mismatch is rejected
        #[arg(long)]
        profile: Option<String>,
    },
    /// Check whether an existing dedicated native session can be resumed
    Resume {
        #[arg(long)]
        dry_run: bool,
        /// Diagnostic-only; rejected by authorization commands
        #[arg(long = "role-model", value_name = "ROLE=KEY")]
        role_model: Vec<String>,
        /// Diagnostic-only; rejected by authorization commands
        #[arg(long = "role-effort", value_name = "ROLE=EFFORT")]
        role_effort: Vec<String>,
        /// Restate the resolved Profile; a mismatch is rejected
        #[arg(long)]
        profile: Option<String>,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Resolve a Profile and report the full validation pipeline
    Validate {
        /// Profile name under the configured Profiles directory
        #[arg(long)]
        profile: Option<String>,
        /// Override one role model with a Registry key
        #[arg(long = "role-model", value_name = "ROLE=KEY")]
        role_model: Vec<String>,
        /// Override one role reasoning effort
        #[arg(long = "role-effort", value_name = "ROLE=EFFORT")]
        role_effort: Vec<String>,
        /// Required when overrides are present
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    /// Print the Effective Configuration of a Profile
    Show {
        /// Profile name under the configured Profiles directory
        #[arg(long)]
        profile: Option<String>,
        /// Override one role model with a Registry key
        #[arg(long = "role-model", value_name = "ROLE=KEY")]
        role_model: Vec<String>,
        /// Override one role reasoning effort
        #[arg(long = "role-effort", value_name = "ROLE=EFFORT")]
        role_effort: Vec<String>,
        /// Required when overrides are present
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    /// Explain the source of one Effective Configuration field
    Explain {
        /// Profile name under the configured Profiles directory
        #[arg(long)]
        profile: Option<String>,
        /// Dotted field path, for example roles.R3_PRIMARY_DEVELOPER.model
        #[arg(long)]
        field: String,
        /// Override one role model with a Registry key
        #[arg(long = "role-model", value_name = "ROLE=KEY")]
        role_model: Vec<String>,
        /// Override one role reasoning effort
        #[arg(long = "role-effort", value_name = "ROLE=EFFORT")]
        role_effort: Vec<String>,
        /// Required when overrides are present
        #[arg(long)]
        dry_run: bool,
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

impl Error {
    /// Stable code for the structured JSON error envelope, drawn only from the
    /// frozen Schema §8.1 vocabulary. Infrastructure failures with no frozen
    /// term keep the human `error` string and omit the key rather than
    /// inventing a code.
    const fn code(&self) -> Option<&'static str> {
        match self {
            Self::Config(config::Error::SchemaUnsupported) => {
                Some("GLOBAL_CONFIG_SCHEMA_UNSUPPORTED")
            }
            Self::Config(config::Error::UnknownField) => Some("PROFILE_UNKNOWN_FIELD"),
            Self::Config(config::Error::ConfigInvalid) => Some("PROFILE_CONFIG_INVALID"),
            Self::Config(config::Error::NameInvalid) => Some("PROFILE_NAME_INVALID"),
            Self::Config(config::Error::Duplicate) => Some("CONFIG_SOURCE_CONFLICT"),
            Self::Config(config::Error::Schema) => Some("PROFILE_SCHEMA_INVALID"),
            Self::Config(config::Error::Path) => Some("PROFILE_CONFIG_INVALID"),
            Self::Config(config::Error::Home)
            | Self::Config(config::Error::Read)
            | Self::Config(config::Error::PolicyDir)
            | Self::Project(_)
            | Self::PolicyOverride
            | Self::Output => None,
        }
    }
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
    #[serde(skip_serializing_if = "Option::is_none")]
    profile_binding: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    effective_fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    authorization: Option<&'static str>,
}

#[derive(Serialize)]
struct ConfigReport {
    schema: &'static str,
    version: u32,
    command: &'static str,
    state: &'static str,
    validation: &'static str,
    authorization: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    authorization_record: Option<authorization::RecordSummary>,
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

fn override_latch_missing(command: Option<&Command>) -> bool {
    let Some(Command::Config { command }) = command else {
        return false;
    };
    match command {
        ConfigCommand::Validate {
            role_model,
            role_effort,
            dry_run,
            ..
        }
        | ConfigCommand::Show {
            role_model,
            role_effort,
            dry_run,
            ..
        }
        | ConfigCommand::Explain {
            role_model,
            role_effort,
            dry_run,
            ..
        } => (!role_model.is_empty() || !role_effort.is_empty()) && !*dry_run,
    }
}

pub fn report_error(error: &Error, json: bool) {
    if json && !matches!(error, Error::Output) {
        let mut value = serde_json::json!({
            "state": "FAIL",
            "error": error.to_string()
        });
        if let (Some(code), Some(object)) = (error.code(), value.as_object_mut()) {
            object.insert("error_code".to_owned(), serde_json::Value::from(code));
        }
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
    // Only commands that can observe a Profile read the selection file.
    // Everything else keeps its pre-existing behaviour and blocker bytes.
    // When an override is present without the dry-run latch, fail before any
    // selection or Profile I/O: the latch rejection is the only answer.
    let selection = if override_latch_missing(args.command.as_ref()) {
        Ok(Selection::none())
    } else {
        match &args.command {
            Some(Command::Config { .. })
            | Some(Command::Gate { .. })
            | Some(Command::Start { .. })
            | Some(Command::Resume { .. })
            | Some(Command::Profiles { .. })
            | Some(Command::Doctor { .. }) => selection::resolve(&config, &project, initialized),
            _ => Ok(Selection::none()),
        }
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
            role_model,
            role_effort,
            profile,
        }) => {
            let role = role.as_deref().unwrap_or("developer");
            let revision = revision
                .as_deref()
                .or(project.revision.as_deref())
                .unwrap_or("");
            let mut decision = gate::evaluate(
                &policy,
                &project,
                initialized,
                role,
                revision,
                &runtime_adapter::DeployedRuntime::from_root(policy.runtime.root.clone()),
            );
            let overrides_present = !role_model.is_empty() || !role_effort.is_empty();
            for blocker in authorization_profile_blockers(
                &config,
                &policy,
                &project,
                &selection,
                profile.as_deref(),
                overrides_present,
            ) {
                if !decision.blockers.iter().any(|existing| existing == blocker) {
                    decision.blockers.push(blocker.to_owned());
                }
            }
            if !decision.blockers.is_empty() {
                decision.decision = "DENY";
            }
            let code = if decision.decision == "ALLOW" { 0 } else { 2 };
            emit(&decision, json, code)
        }
        Some(Command::Contract { json }) => emit(&contract::document(), json, 0),
        Some(Command::Config { command }) => match command {
            ConfigCommand::Validate {
                profile,
                role_model,
                role_effort,
                dry_run,
                json,
            } => validate(
                &config,
                &policy,
                &project,
                &selection,
                profile.as_deref(),
                &role_model,
                &role_effort,
                dry_run,
                json,
            ),
            ConfigCommand::Show {
                profile,
                role_model,
                role_effort,
                dry_run,
                json,
            } => show(
                &config,
                &policy,
                &project,
                &selection,
                profile.as_deref(),
                &role_model,
                &role_effort,
                dry_run,
                json,
            ),
            ConfigCommand::Explain {
                profile,
                field,
                role_model,
                role_effort,
                dry_run,
                json,
            } => explain(
                &config,
                &policy,
                &project,
                &selection,
                profile.as_deref(),
                &field,
                &role_model,
                &role_effort,
                dry_run,
                json,
            ),
        },
        Some(Command::Profiles {
            command: ListCommand::List { json },
        }) => profiles_list(&config, &policy, &project, &selection, json),
        Some(Command::Roles {
            command: ListCommand::List { json },
        }) => roles_list(json),
        Some(Command::Agents {
            command: ListCommand::List { json },
        }) => agents_list(&config, &project, json),
        Some(Command::Models {
            command: ModelsCommand::List { role, json },
        }) => models_list(&policy, role.as_deref(), json),
        Some(Command::Doctor { json, profile }) => {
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
            let (profile_binding, effective_fingerprint, authorization) = match profile.as_deref() {
                Some(name) => {
                    let (report, _) = pipeline(
                        &config,
                        &policy,
                        &project,
                        "doctor",
                        &selection,
                        Some(name),
                        &Overrides::default(),
                    );
                    // A Profile that could not be resolved has no diagnostic
                    // fingerprint to offer; claiming `DIAGNOSTIC_ONLY` without
                    // one would overstate what was verified.
                    (
                        Some(if report.fingerprint.is_some() {
                            "DIAGNOSTIC_ONLY"
                        } else {
                            "UNRESOLVED"
                        }),
                        report.fingerprint,
                        Some(report.authorization),
                    )
                }
                None => (None, None, None),
            };
            // Asking for a Profile makes its authorization part of the
            // diagnostic, so an unauthorized Profile is a failing doctor run
            // even when the CLI probes are healthy.
            let fail = policy.validation() != "PASS"
                || policy.runtime.binding != "PASS"
                || cli.iter().any(|probe| probe.state == "FAIL")
                || authorization == Some("NOT_AUTHORIZED");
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
                    profile_binding,
                    effective_fingerprint,
                    authorization,
                },
                json,
                if fail { 2 } else { 0 },
            )
        }
        Some(Command::Start {
            dry_run,
            role_model,
            role_effort,
            profile,
        }) => {
            let overrides_present = !role_model.is_empty() || !role_effort.is_empty();
            let blockers = authorization_profile_blockers(
                &config,
                &policy,
                &project,
                &selection,
                profile.as_deref(),
                overrides_present,
            );
            launch(status, &config, "start", dry_run, blockers)
        }
        Some(Command::Resume {
            dry_run,
            role_model,
            role_effort,
            profile,
        }) => {
            let overrides_present = !role_model.is_empty() || !role_effort.is_empty();
            let blockers = authorization_profile_blockers(
                &config,
                &policy,
                &project,
                &selection,
                profile.as_deref(),
                overrides_present,
            );
            launch(status, &config, "resume", dry_run, blockers)
        }
    }
}

type SelectionResult = Result<Selection, Vec<profile::Violation>>;

/// Adds only the Profile-related blockers the CLI contract allows. With no
/// selection and no override flag the result is empty, so `gate`/`start`/
/// `resume` output is byte-for-byte unchanged.
fn authorization_profile_blockers(
    config: &Config,
    policy: &Policy,
    project: &Project,
    selection: &SelectionResult,
    explicit: Option<&str>,
    overrides_present: bool,
) -> Vec<&'static str> {
    let mut blockers = Vec::new();
    if overrides_present {
        add_blocker(&mut blockers, "OVERRIDE_NOT_ALLOWED_FOR_AUTHORIZATION");
    }
    let selected = match selection {
        // A selection defect is not "nothing selected": the gate keeps its
        // documented Profile blocker rather than extending the gate vocabulary
        // with every parsing code. `config validate` reports the detail.
        Err(_) => {
            add_blocker(&mut blockers, "PROFILE_NOT_AUTHORIZED");
            return blockers;
        }
        Ok(selection) => selection,
    };
    let mut restated = false;
    if let Some(name) = explicit {
        match &selected.name {
            None => add_blocker(&mut blockers, "PROFILE_NOT_RESOLVED"),
            Some(selected) if selected != name => {
                add_blocker(&mut blockers, "PROFILE_OVERRIDE_NOT_ALLOWED");
            }
            Some(_) => restated = true,
        }
    }
    let name = explicit
        .map(str::to_owned)
        .or_else(|| selected.name.clone());
    if let Some(name) = name.as_deref().filter(|_| restated || explicit.is_none()) {
        let (report, _) = pipeline(
            config,
            policy,
            project,
            "authorization",
            selection,
            Some(name),
            &Overrides::default(),
        );
        add_blocker(
            &mut blockers,
            if report.authorization == "AUTHORIZED" {
                "PROFILE_UNBOUND"
            } else {
                "PROFILE_NOT_AUTHORIZED"
            },
        );
    } else {
        // No Profile was resolved (or the restated name did not match), but a
        // structurally invalid record set is still a global authorization
        // failure and must be folded into the closed gate vocabulary.
        let context = authorization::Context::load(&config.authorizations, project);
        if context.snapshot.has_structural_failure() {
            add_blocker(&mut blockers, "PROFILE_NOT_AUTHORIZED");
        }
    }
    blockers
}

fn add_blocker(blockers: &mut Vec<&'static str>, code: &'static str) {
    if !blockers.contains(&code) {
        blockers.push(code);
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
        authorization_record: None,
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

fn record_supplemented_violations(
    context: &authorization::Context,
    code: &'static str,
    path: &str,
) -> Vec<profile::Violation> {
    let mut violations = vec![profile::Violation {
        code,
        path: path.to_owned(),
    }];
    for item in context.snapshot.sorted_structural_violations() {
        if !violations
            .iter()
            .any(|existing| existing.code == item.code && existing.path == item.path)
        {
            violations.push(item);
        }
    }
    effective::sort_violations(&mut violations);
    violations
}

fn extend_record_violations(report: &mut ConfigReport, context: &authorization::Context) {
    for item in context.snapshot.sorted_structural_violations() {
        if !report
            .violations
            .iter()
            .any(|existing| existing.code == item.code && existing.path == item.path)
        {
            report.violations.push(item);
        }
    }
    effective::sort_violations(&mut report.violations);
}

fn policy_summary(policy: &Policy) -> PolicySummary {
    PolicySummary {
        version: policy.version(),
        fingerprint: policy.fingerprint().map(str::to_owned),
        source: policy.source(),
        validation: policy.validation(),
    }
}

enum ProfileLoadFailure {
    Invalid(Vec<profile::Violation>),
    Unknown,
    Path,
}

/// Reuses the exact Profile loaded and pin-checked by project selection instead
/// of reopening the file; an explicit restatement goes through the same cache
/// when the names match. Only an explicit name different from the selection, a
/// global default, or an unselected invocation opens the Profile from disk.
fn load_selected_profile(
    config: &Config,
    selection: &SelectionResult,
    name: &str,
) -> Result<(profile::Profile, String), ProfileLoadFailure> {
    let cached = match selection {
        Ok(selected) if selected.name.as_deref() == Some(name) => selected.checked_profile.clone(),
        _ => None,
    };
    if let Some(loaded) = cached {
        return Ok(loaded);
    }
    match profile::load_in(&config.profiles, name) {
        Ok(loaded) => Ok(loaded),
        Err(profile::LoadError::Invalid(violations)) => {
            Err(ProfileLoadFailure::Invalid(violations))
        }
        Err(profile::LoadError::Unknown) => Err(ProfileLoadFailure::Unknown),
        Err(profile::LoadError::Path) => Err(ProfileLoadFailure::Path),
    }
}

/// Runs STRUCTURE, RESOLVE and AUTHORIZE for one selected Profile. BIND stays
/// pending because the Runtime contract has no verified handoff yet.
fn pipeline(
    config: &Config,
    policy: &Policy,
    project: &Project,
    command: &'static str,
    selection: &SelectionResult,
    explicit: Option<&str>,
    overrides: &Overrides,
) -> (ConfigReport, Option<EffectiveConfig>) {
    let mut report = empty_report(command);
    let authorization_context = authorization::Context::load(&config.authorizations, project);
    if let Some((path, sha256)) = &config.global_source {
        report.sources.push(profile::Source {
            kind: "GLOBAL",
            id: None,
            path: path.to_string_lossy().into_owned(),
            sha256: sha256.clone(),
        });
    }
    report.policy = Some(policy_summary(policy));
    // The project selection is only an input when it produced the name; an
    // explicit `--profile` supersedes it, so its bytes are not claimed.
    if explicit.is_none()
        && let Ok(selection) = selection
        && selection.source == selection::Origin::Project
        && let Some(project) = &selection.project
    {
        report.sources.push(profile::Source {
            kind: "PROJECT",
            id: None,
            path: project.path.clone(),
            sha256: project.sha256.clone(),
        });
    }
    let name = match explicit {
        // An explicit name replaces the *name*, never the audit of a defective
        // selection: a malformed `.agyflow/profile.toml` stays visible instead
        // of being masked by the flag.
        Some(name) => match selection {
            Ok(_) => Some(name.to_owned()),
            Err(violations) => {
                report.state = "FAIL";
                report.validation = "FAIL";
                report.violations = violations.clone();
                extend_record_violations(&mut report, &authorization_context);
                return (report, None);
            }
        },
        None => match selection {
            Ok(selection) => selection.name.clone(),
            Err(violations) => {
                report.state = "FAIL";
                report.validation = "FAIL";
                report.violations = violations.clone();
                extend_record_violations(&mut report, &authorization_context);
                return (report, None);
            }
        },
    };
    let Some(name) = name else {
        // Nothing was read, so nothing can be reported as valid.
        fail(&mut report, "PROFILE_NOT_RESOLVED", "profile");
        extend_record_violations(&mut report, &authorization_context);
        return (report, None);
    };
    let (mut parsed, path) = match load_selected_profile(config, selection, &name) {
        Ok(loaded) => loaded,
        Err(ProfileLoadFailure::Invalid(violations)) => {
            report.state = "FAIL";
            report.validation = "FAIL";
            report.violations = violations;
            extend_record_violations(&mut report, &authorization_context);
            return (report, None);
        }
        Err(ProfileLoadFailure::Unknown) => {
            fail(&mut report, "PROFILE_UNKNOWN", "profile");
            extend_record_violations(&mut report, &authorization_context);
            return (report, None);
        }
        Err(ProfileLoadFailure::Path) => {
            fail(&mut report, "PROFILE_PATH_INVALID", "profile");
            extend_record_violations(&mut report, &authorization_context);
            return (report, None);
        }
    };
    // The Profile fingerprint covers the file document; CLI overrides must not
    // change it (CLI contract §5).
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
    let Some(registry) = policy.checked_registry() else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "registry");
        extend_record_violations(&mut report, &authorization_context);
        return (report, None);
    };
    let Ok(constraints) = constraints::load() else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "constraints");
        extend_record_violations(&mut report, &authorization_context);
        return (report, None);
    };
    report.constraints = Some(ConstraintSummary {
        version: constraints::version().to_string(),
        fingerprint: constraints::fingerprint().to_string(),
    });
    let Some(policy_ref) = PolicyRef::new(policy) else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "policy");
        extend_record_violations(&mut report, &authorization_context);
        return (report, None);
    };
    let applied = overrides.apply(&mut parsed, registry);
    let origin = if applied.changed.is_empty() {
        EffectiveOrigin::File
    } else {
        EffectiveOrigin::CliOverride
    };
    let Ok(resolved) = effective::resolve_with_context(
        &parsed,
        registry,
        &constraints,
        policy_ref,
        origin,
        &applied.changed,
        &applied.original_declared,
        Some(&authorization_context),
    ) else {
        fail(&mut report, "PROFILE_NOT_AUTHORIZED", "authorization");
        extend_record_violations(&mut report, &authorization_context);
        return (report, None);
    };
    report.validation = if resolved.validation_pass {
        "PASS"
    } else {
        "FAIL"
    };
    stage(&mut report, "AUTHORIZE", &["BIND"]);
    report.authorization = resolved.authorization;
    report.authorization_record = resolved.authorization_record.clone();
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

/// Parses diagnostic overrides and enforces the `--dry-run` latch. A failure
/// returns a complete report at the STRUCTURE stage so the caller can emit it
/// with exit code 2 without reading a Profile.
// A failed override parse returns a complete STRUCTURE report; boxing it keeps
// the common success path small.
fn diagnostic_overrides(
    config: &Config,
    policy: &Policy,
    command: &'static str,
    models: &[String],
    efforts: &[String],
    dry_run: bool,
) -> Result<Overrides, Box<ConfigReport>> {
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
    // Without an override the command is the unchanged read-only diagnostic and
    // keeps reporting `dry_run = true`. With one, the envelope reports the
    // declared latch instead, because that latch is what makes the output
    // non-consumable as a stable configuration.
    let overrides_requested = !models.is_empty() || !efforts.is_empty();
    if overrides_requested {
        report.dry_run = dry_run;
    }
    // The latch is checked before parsing override values: a malformed value
    // without `--dry-run` must not displace the latch rejection and leak a
    // syntax diagnostic (or echo pathological input) ahead of it.
    if overrides_requested && !dry_run {
        report.dry_run = false;
        fail(&mut report, "DRY_RUN_REQUIRED_FOR_OVERRIDE", "dry_run");
        return Err(Box::new(report));
    }
    match Overrides::parse(models, efforts) {
        Ok(overrides) => Ok(overrides),
        Err(violations) => {
            report.state = "FAIL";
            report.validation = "FAIL";
            report.violations = violations;
            Err(Box::new(report))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate(
    config: &Config,
    policy: &Policy,
    project: &Project,
    selection: &SelectionResult,
    name: Option<&str>,
    models: &[String],
    efforts: &[String],
    dry_run: bool,
    json: bool,
) -> Result<u8, Error> {
    let overrides =
        match diagnostic_overrides(config, policy, "config.validate", models, efforts, dry_run) {
            Ok(overrides) => overrides,
            Err(report) => return emit(&report, json, 2),
        };
    let (report, _) = pipeline(
        config,
        policy,
        project,
        "config.validate",
        selection,
        name,
        &overrides,
    );
    let code = u8::from(report.validation != "PASS" || report.authorization != "AUTHORIZED") * 2;
    emit(&report, json, code)
}

#[allow(clippy::too_many_arguments)]
fn show(
    config: &Config,
    policy: &Policy,
    project: &Project,
    selection: &SelectionResult,
    name: Option<&str>,
    models: &[String],
    efforts: &[String],
    dry_run: bool,
    json: bool,
) -> Result<u8, Error> {
    let overrides =
        match diagnostic_overrides(config, policy, "config.show", models, efforts, dry_run) {
            Ok(overrides) => overrides,
            Err(report) => return emit(&report, json, 2),
        };
    let (mut report, resolved) = pipeline(
        config,
        policy,
        project,
        "config.show",
        selection,
        name,
        &overrides,
    );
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

#[allow(clippy::too_many_arguments)]
fn explain(
    config: &Config,
    policy: &Policy,
    project: &Project,
    selection: &SelectionResult,
    name: Option<&str>,
    field: &str,
    models: &[String],
    efforts: &[String],
    dry_run: bool,
    json: bool,
) -> Result<u8, Error> {
    let overrides =
        match diagnostic_overrides(config, policy, "config.explain", models, efforts, dry_run) {
            Ok(overrides) => overrides,
            Err(report) => return emit(&report, json, 2),
        };
    let (mut report, resolved) = pipeline(
        config,
        policy,
        project,
        "config.explain",
        selection,
        name,
        &overrides,
    );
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
        report.effective = None;
        report.fingerprint = None;
        report.fingerprint_input = None;
        report.authorization_record = None;
        report.provenance = None;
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

/// Builds one `profiles list` entry. The selected row reuses the Profile that
/// selection already loaded and pin-checked, so replacing or deleting the file
/// after selection cannot split the row's fingerprint from the `PROJECT`
/// source bytes.
#[allow(clippy::too_many_arguments)]
fn listed_profile_entry(
    config: &Config,
    selection: &SelectionResult,
    registry: Option<&registry::Registry>,
    constraints: Option<&constraints::Constraints>,
    policy_ref: Option<PolicyRef<'_>>,
    authorization_context: &authorization::Context,
    name: String,
    path: String,
) -> ProfileEntry {
    let allowed_for_project = selection::allowed_for_project(config, &name);
    let is_selected = matches!(
        selection,
        Ok(selected) if selected.name.as_deref() == Some(name.as_str())
    );
    match load_selected_profile(config, selection, &name) {
        Ok((parsed, cached_path)) => {
            let mut entry = ProfileEntry {
                name,
                path: if is_selected { cached_path } else { path },
                fingerprint: Some(profile::fingerprint(&parsed)),
                selected: is_selected,
                allowed_for_project,
                validation: "PASS",
                authorization: "NOT_AUTHORIZED",
                violations: Vec::new(),
            };
            match (registry, constraints, policy_ref) {
                (Some(registry), Some(constraints), Some(policy_ref)) => {
                    match effective::resolve_authorized(
                        &parsed,
                        registry,
                        constraints,
                        policy_ref,
                        authorization_context,
                    ) {
                        Ok(resolved) => {
                            entry.validation = if resolved.validation_pass {
                                "PASS"
                            } else {
                                "FAIL"
                            };
                            entry.authorization = resolved.authorization;
                            entry.violations = resolved.violations;
                        }
                        Err(_) => {
                            entry.validation = "FAIL";
                            entry.violations = record_supplemented_violations(
                                authorization_context,
                                "PROFILE_NOT_AUTHORIZED",
                                "authorization",
                            );
                        }
                    }
                }
                (None, _, _) => {
                    entry.validation = "FAIL";
                    entry.violations = record_supplemented_violations(
                        authorization_context,
                        "PROFILE_NOT_AUTHORIZED",
                        "registry",
                    );
                }
                (_, None, _) => {
                    entry.validation = "FAIL";
                    entry.violations = record_supplemented_violations(
                        authorization_context,
                        "PROFILE_NOT_AUTHORIZED",
                        "constraints",
                    );
                }
                (_, _, None) => {
                    entry.validation = "FAIL";
                    entry.violations = record_supplemented_violations(
                        authorization_context,
                        "PROFILE_NOT_AUTHORIZED",
                        "policy",
                    );
                }
            }
            entry
        }
        Err(ProfileLoadFailure::Invalid(violations)) => ProfileEntry {
            name,
            path,
            fingerprint: None,
            selected: is_selected,
            allowed_for_project,
            validation: "FAIL",
            authorization: "NOT_AUTHORIZED",
            violations,
        },
        Err(ProfileLoadFailure::Unknown) => ProfileEntry {
            name,
            path,
            fingerprint: None,
            selected: is_selected,
            allowed_for_project,
            validation: "FAIL",
            authorization: "NOT_AUTHORIZED",
            violations: vec![profile::Violation {
                code: "PROFILE_UNKNOWN",
                path: "profile".to_owned(),
            }],
        },
        Err(ProfileLoadFailure::Path) => ProfileEntry {
            name,
            path,
            fingerprint: None,
            selected: is_selected,
            allowed_for_project,
            validation: "FAIL",
            authorization: "NOT_AUTHORIZED",
            violations: vec![profile::Violation {
                code: "PROFILE_PATH_INVALID",
                path: "profile".to_owned(),
            }],
        },
    }
}

fn profiles_list(
    config: &Config,
    policy: &Policy,
    project: &Project,
    selection: &SelectionResult,
    json: bool,
) -> Result<u8, Error> {
    let (report, code) = profiles_report(config, policy, project, selection)?;
    emit(&report, json, code)
}

/// Builds the `profiles list` report without writing it, so the cached-row
/// contract can be verified against the production listing path.
fn profiles_report(
    config: &Config,
    policy: &Policy,
    project: &Project,
    selection: &SelectionResult,
) -> Result<(ConfigReport, u8), Error> {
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
    if let Ok(selection) = selection
        && let Some(project) = &selection.project
    {
        report.sources.push(profile::Source {
            kind: "PROJECT",
            id: None,
            path: project.path.clone(),
            sha256: project.sha256.clone(),
        });
    }
    if let Err(violations) = selection {
        report.state = "FAIL";
        report.validation = "FAIL";
        report.violations = violations.clone();
    }
    let names = match profile::list_in(&config.profiles) {
        Ok(names) => names,
        // Enumeration is all-or-nothing: any failure would otherwise read as
        // "no Profiles" and pass.
        Err(_) => {
            fail(&mut report, "PROFILE_PATH_INVALID", "profiles");
            return Ok((report, 2));
        }
    };
    // Resolve every parseable Profile so `authorization` is the resolver's
    // answer, not a placeholder. Reuse the Registry inspected with the policy
    // so the listing cannot pair older policy bytes with newer Registry bytes.
    let registry = policy.checked_registry();
    let constraints = constraints::load().ok();
    if constraints.is_some() {
        report.constraints = Some(ConstraintSummary {
            version: constraints::version().to_string(),
            fingerprint: constraints::fingerprint().to_string(),
        });
    }
    let policy_ref = PolicyRef::new(policy);
    let authorization_context = authorization::Context::load(&config.authorizations, project);
    let mut profiles = Vec::new();
    // A selected Profile loaded before enumeration must still appear in the
    // enumerated set. If it was deleted in between, fail closed instead of
    // returning a successful list whose PROJECT source has no selected row.
    if let Ok(selected) = selection
        && let Some(selected_name) = &selected.name
        && !names.iter().any(|(name, _)| name == selected_name)
    {
        fail(&mut report, "PROFILE_UNKNOWN", "profile");
        return Ok((report, 2));
    }
    for (name, path) in names {
        profiles.push(listed_profile_entry(
            config,
            selection,
            registry,
            constraints.as_ref(),
            policy_ref,
            &authorization_context,
            name,
            path,
        ));
    }
    report.profiles = Some(profiles);
    let code = if report.validation == "PASS" { 0 } else { 2 };
    Ok((report, code))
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
    let (entries, violations) = agent_entries(config, project, agents::all());
    report.agents = Some(entries);
    report.violations = violations;
    emit(&report, json, 0)
}

/// Builds the `agents.list` report from the supplied table, keeping the
/// unregistered-agent branch testable without weakening the frozen table.
fn agent_entries(
    config: &Config,
    project: &Project,
    table: &[agents::Agent],
) -> (Vec<AgentEntry>, Vec<profile::Violation>) {
    let mut violations = Vec::new();
    let mut entries = Vec::new();
    for agent in table {
        let Some(tool) = cli_tool(agent.cli) else {
            // The frozen table only holds reviewed CLIs; if it grows, report
            // the gap instead of probing another tool's configured path.
            violations.push(unregistered_agent(agent.cli));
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
    (entries, violations)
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

fn unregistered_agent(cli: &str) -> profile::Violation {
    profile::Violation {
        code: "AGENT_UNREGISTERED",
        path: format!("agents.{cli}"),
    }
}

fn capability_state(capability: Capability) -> &'static str {
    match capability {
        Capability::Verified => "VERIFIED",
        Capability::Declared => "DECLARED",
        Capability::Unverified => "UNVERIFIED",
    }
}

fn models_list(policy: &Policy, role: Option<&str>, json: bool) -> Result<u8, Error> {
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
    let Some(registry) = policy.checked_registry() else {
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
    profile_blockers: Vec<&'static str>,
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
    blockers.extend(profile_blockers);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unregistered_agents_are_reported_with_their_symbolic_path() {
        assert!(cli_tool("mystery").is_none());
        let violation = unregistered_agent("mystery");
        assert_eq!(violation.code, "AGENT_UNREGISTERED");
        assert_eq!(violation.path, "agents.mystery");
    }

    #[test]
    fn agents_list_reports_an_unregistered_table_member_without_probing_it() {
        use std::fs;
        let temp = tempfile::tempdir().expect("tempdir");
        let project_root = temp.path().join("project");
        fs::create_dir_all(&project_root).expect("project");
        let config = Config {
            home: temp.path().join("home"),
            cli: config::Executables::default(),
            policy_dir: temp.path().join("policy"),
            policy_source: "AUTHORITATIVE",
            runtime_dir: None,
            expected_policy_fingerprint: None,
            profiles: config::ProfileSettings {
                dir: temp.path().join("profiles"),
                xdg: None,
                xdg_missing: false,
                default: None,
                project_selection: config::ProjectSelection::Deny,
                allowed: Vec::new(),
                require_project_fingerprint: true,
            },
            authorizations: config::AuthorizationSettings {
                dir: temp.path().join("authorizations"),
                xdg: None,
                xdg_missing: false,
            },
            global_source: None,
        };
        let project = Project {
            id: "a".repeat(64),
            worktree_id: Project::derive_worktree_id(&project_root),
            root: project_root,
            git_common_dir: None,
            revision: None,
        };
        let table = [agents::Agent {
            cli: "mystery",
            effort_control: Capability::Unverified,
        }];
        let (entries, violations) = agent_entries(&config, &project, &table);
        assert!(entries.is_empty(), "an unregistered agent is not probed");
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].code, "AGENT_UNREGISTERED");
        assert_eq!(violations[0].path, "agents.mystery");
    }

    #[test]
    fn project_selection_profile_is_reused_without_reopening_the_file() {
        use std::fs;
        let temp = tempfile::tempdir().expect("tempdir");
        let xdg = temp.path().join("xdg");
        let profiles = xdg.join("agyflow/profiles");
        fs::create_dir_all(&profiles).expect("profiles");
        let profile_path = profiles.join("standard.toml");
        fs::write(&profile_path, crate::profile::tests::DOC).expect("profile");
        let config = Config {
            home: temp.path().join("home"),
            cli: config::Executables::default(),
            policy_dir: temp.path().join("policy"),
            policy_source: "AUTHORITATIVE",
            runtime_dir: None,
            expected_policy_fingerprint: None,
            profiles: config::ProfileSettings {
                dir: profiles.clone(),
                xdg: Some(xdg.clone()),
                xdg_missing: false,
                default: None,
                project_selection: config::ProjectSelection::Allowlist,
                allowed: vec!["standard".to_owned()],
                require_project_fingerprint: true,
            },
            authorizations: config::AuthorizationSettings {
                dir: temp.path().join("authorizations"),
                xdg: None,
                xdg_missing: false,
            },
            global_source: None,
        };
        let (parsed, _) = profile::load_in(&config.profiles, "standard").expect("load");
        let expected_fingerprint = profile::fingerprint(&parsed);
        let expected_sha = parsed.source_sha256.clone();
        let project_root = temp.path().join("project");
        let metadata_dir = project_root.join(".agyflow");
        fs::create_dir_all(&metadata_dir).expect("metadata");
        let selection_text = format!(
            "schema = \"agyflow.project-profile\"\nversion = 1\nprofile = \"standard\"\nexpected_profile_fingerprint = \"{expected_fingerprint}\"\n"
        );
        fs::write(metadata_dir.join("profile.toml"), selection_text).expect("selection");
        let project_root = fs::canonicalize(&project_root).expect("canonical project");
        let project = Project {
            id: "b".repeat(64),
            worktree_id: Project::derive_worktree_id(&project_root),
            root: project_root,
            git_common_dir: None,
            revision: None,
        };
        let selection = selection::resolve(&config, &project, true).expect("selection");
        assert!(selection.checked_profile.is_some());

        // Replace the Profile with a semantically different document after
        // selection: the resolver and the production `profiles list` report
        // path must both use the checked bytes, not reopen the file.
        let changed_doc = crate::profile::tests::DOC.replace("timeout_s = 1800", "timeout_s = 999");
        let changed = profile::parse(&changed_doc, Some("standard"))
            .unwrap_or_else(|_| panic!("changed fixture must parse"));
        let changed_fingerprint = profile::fingerprint(&changed);
        assert_ne!(changed_fingerprint, expected_fingerprint);
        fs::write(&profile_path, changed_doc).expect("replace profile");
        let (reused, _) = load_selected_profile(&config, &Ok(selection.clone()), "standard")
            .unwrap_or_else(|_| panic!("cached profile must be reused"));
        assert_eq!(profile::fingerprint(&reused), expected_fingerprint);
        assert_eq!(reused.source_sha256, expected_sha);

        let policy = Policy::inspect(&config);
        let (report, code) = profiles_report(
            &config,
            &policy,
            &Project {
                id: "project".to_owned(),
                worktree_id: Project::derive_worktree_id(&config.policy_dir),
                root: config.policy_dir.clone(),
                git_common_dir: None,
                revision: None,
            },
            &Ok(selection.clone()),
        )
        .unwrap_or_else(|_| panic!("listing report must build"));
        assert_eq!(code, 0);
        let listed = report
            .profiles
            .as_ref()
            .and_then(|entries| entries.iter().find(|entry| entry.name == "standard"))
            .unwrap_or_else(|| panic!("selected row must be listed"));
        assert!(listed.selected);
        assert_eq!(
            listed.fingerprint.as_deref(),
            Some(expected_fingerprint.as_str())
        );
        assert_ne!(
            listed.fingerprint.as_deref(),
            Some(changed_fingerprint.as_str())
        );
        assert_eq!(listed.validation, "FAIL");
        assert!(listed.violations.iter().any(|violation| {
            violation.code == "PROFILE_NOT_AUTHORIZED" && violation.path == "registry"
        }));

        fs::remove_file(&profile_path).expect("remove profile");
        let (reused, _) = load_selected_profile(&config, &Ok(selection.clone()), "standard")
            .unwrap_or_else(|_| panic!("cached profile must survive removal"));
        assert_eq!(profile::fingerprint(&reused), expected_fingerprint);
        assert_eq!(reused.source_sha256, expected_sha);

        // Control: without the cached selection the same call would fail.
        assert!(matches!(
            load_selected_profile(&config, &Ok(Selection::none()), "standard"),
            Err(ProfileLoadFailure::Unknown)
        ));

        // Deletion before enumeration must not produce a successful listing
        // with a PROJECT source and no selected row.
        let (report, code) = profiles_report(
            &config,
            &policy,
            &Project {
                id: "project".to_owned(),
                worktree_id: Project::derive_worktree_id(&config.policy_dir),
                root: config.policy_dir.clone(),
                git_common_dir: None,
                revision: None,
            },
            &Ok(selection),
        )
        .unwrap_or_else(|_| panic!("listing report must report disappearance"));
        assert_eq!(code, 2);
        assert_eq!(report.state, "FAIL");
        assert_eq!(report.validation, "FAIL");
        assert!(report.profiles.is_none());
        assert!(report.violations.iter().any(|violation| {
            violation.code == "PROFILE_UNKNOWN" && violation.path == "profile"
        }));
        assert!(report.sources.iter().any(|source| source.kind == "PROJECT"));
    }

    #[test]
    fn resolution_and_listing_reuse_the_inspected_registry() {
        use std::fs;
        let temp = tempfile::tempdir().expect("tempdir");
        let profiles = temp.path().join("profiles");
        fs::create_dir_all(&profiles).expect("profiles");
        fs::write(profiles.join("standard.toml"), crate::profile::tests::DOC).expect("profile");
        let config = Config {
            home: temp.path().join("home"),
            cli: config::Executables::default(),
            policy_dir: temp.path().join("policy"),
            policy_source: "AUTHORITATIVE",
            runtime_dir: None,
            expected_policy_fingerprint: None,
            profiles: config::ProfileSettings {
                dir: profiles,
                xdg: None,
                xdg_missing: false,
                default: None,
                project_selection: config::ProjectSelection::Deny,
                allowed: Vec::new(),
                require_project_fingerprint: true,
            },
            authorizations: config::AuthorizationSettings {
                dir: temp.path().join("authorizations"),
                xdg: None,
                xdg_missing: false,
            },
            global_source: None,
        };
        let project = Project {
            id: "project".to_owned(),
            worktree_id: Project::derive_worktree_id(&config.policy_dir),
            root: config.policy_dir.clone(),
            git_common_dir: None,
            revision: None,
        };
        fs::create_dir_all(&config.policy_dir).expect("policy");
        let registry_doc = "schema: v4.model-registry\nversion: 2\nmodels: {}\n";
        fs::write(config.policy_dir.join("MODEL_REGISTRY.yaml"), registry_doc)
            .expect("registry file");
        let minimal = crate::registry::parse(registry_doc).expect("registry parses");
        let selection = Ok(Selection::none());
        let mut policy = Policy::fixture();

        // A physical Registry exists, but the inspected Policy carries none:
        // both resolution and listing must fail closed without rereading it.
        policy.set_checked_registry(None);
        let (report, _) = pipeline(
            &config,
            &policy,
            &project,
            "config.validate",
            &selection,
            Some("standard"),
            &Overrides::default(),
        );
        assert!(report.violations.iter().any(|violation| {
            violation.code == "PROFILE_NOT_AUTHORIZED" && violation.path == "registry"
        }));
        let (listing, _) = profiles_report(&config, &policy, &project, &selection)
            .unwrap_or_else(|_| panic!("listing"));
        let entry = listing
            .profiles
            .as_ref()
            .and_then(|entries| entries.iter().find(|entry| entry.name == "standard"))
            .unwrap_or_else(|| panic!("standard entry"));
        assert_eq!(entry.validation, "FAIL");
        assert_eq!(entry.authorization, "NOT_AUTHORIZED");
        assert!(entry.violations.iter().any(|violation| {
            violation.code == "PROFILE_NOT_AUTHORIZED" && violation.path == "registry"
        }));

        // Conversely a Registry carried by inspection is used even if the
        // on-disk copy is replaced: both callers reach authorization instead
        // of stopping at the Registry stage.
        fs::write(
            config.policy_dir.join("MODEL_REGISTRY.yaml"),
            "schema: v4.model-registry\nversion: 999\n",
        )
        .expect("replace registry");
        policy.set_checked_registry(Some(minimal));
        let (report, _) = pipeline(
            &config,
            &policy,
            &project,
            "config.validate",
            &selection,
            Some("standard"),
            &Overrides::default(),
        );
        assert!(!report.violations.iter().any(|violation| {
            violation.code == "PROFILE_NOT_AUTHORIZED" && violation.path == "registry"
        }));
        assert_eq!(report.authorization, "NOT_AUTHORIZED");
        assert!(!report.violations.is_empty());
        let (listing, _) = profiles_report(&config, &policy, &project, &selection)
            .unwrap_or_else(|_| panic!("listing"));
        let entry = listing
            .profiles
            .as_ref()
            .and_then(|entries| entries.iter().find(|entry| entry.name == "standard"))
            .unwrap_or_else(|| panic!("standard entry"));
        assert_eq!(entry.authorization, "NOT_AUTHORIZED");
        assert!(!entry.violations.is_empty());
    }
}
