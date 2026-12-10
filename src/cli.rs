use std::{
    io::{self, Write},
    path::PathBuf,
};

use clap::{Parser, Subcommand};
use serde::Serialize;

use crate::{
    config::{self, Config},
    contract, gate,
    policy::Policy,
    probe::{self, Probe, Tool},
    project::{self, Project},
    runtime_adapter,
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
            Some(
                Command::Doctor { json: true }
                    | Command::Status { json: true }
                    | Command::Policy { json: true }
                    | Command::Gate { json: true, .. }
                    | Command::Contract { json: true }
            )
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
        if report(&value, true, 2).is_ok() {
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
    if matches!(args.policy_dir, Some(_))
        && matches!(
            args.command,
            Some(Command::Gate { .. }) | Some(Command::Start { .. }) | Some(Command::Resume { .. })
        )
    {
        return Err(Error::PolicyOverride);
    }
    let config = Config::load(args.policy_dir.as_deref())?;
    let policy = Policy::inspect(&config);
    let blocked_reason = if policy.validation != "PASS" {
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
        None | Some(Command::Status { json: false }) => report(&status, false, 0),
        Some(Command::Status { json: true }) => report(&status, true, 0),
        Some(Command::Init) => Ok(0),
        Some(Command::Policy { json }) => report(
            &policy,
            json,
            u8::from(policy.validation != "PASS" || policy.runtime.binding != "PASS") * 2,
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
            report(&decision, json, code)
        }
        Some(Command::Contract { json }) => report(&contract::document(), json, 0),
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
            let fail = policy.validation != "PASS"
                || policy.runtime.binding != "PASS"
                || cli.iter().any(|probe| probe.state == "FAIL");
            report(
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
    if status.policy.validation != "PASS" {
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
    report(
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

fn report<T: Serialize>(value: &T, json: bool, code: u8) -> Result<u8, Error> {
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
