mod agents;
mod authorization;
mod cli;
mod config;
mod constraints;
mod contract;
mod effective;
mod gate;
mod overrides;
mod platform;
mod policy;
mod probe;
mod process;
mod profile;
mod project;
mod project_metadata;
mod registry;
mod runtime;
mod runtime_adapter;
mod selection;

use std::{ffi::OsStr, io::Write, process::ExitCode};

use clap::Parser;

fn main() -> ExitCode {
    let raw: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let json_requested = raw
        .iter()
        .any(|arg| arg.as_os_str() == OsStr::new("--json"));
    let args = match cli::Args::try_parse_from(raw.clone()) {
        Ok(args) => args,
        Err(error) => {
            let exit_code = if json_requested {
                2
            } else {
                match error.kind() {
                    clap::error::ErrorKind::DisplayHelp
                    | clap::error::ErrorKind::DisplayVersion => 0,
                    _ => 2,
                }
            };
            if json_requested {
                let value = serde_json::json!({
                    "state": "FAIL",
                    "error": "invalid command line"
                });
                let mut output = std::io::stdout().lock();
                if writeln!(output, "{value}").is_err() {
                    return ExitCode::from(2);
                }
            } else if matches!(
                error.kind(),
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
            ) {
                if error.print().is_err() || std::io::stdout().flush().is_err() {
                    return ExitCode::from(2);
                }
            } else {
                // Parser diagnostics can echo raw argument values, including
                // override strings, control characters and paths. Text-mode
                // parse failures use one fixed message instead.
                let mut output = std::io::stderr().lock();
                if writeln!(output, "error: invalid command line").is_err() {
                    return ExitCode::from(2);
                }
            }
            return ExitCode::from(exit_code);
        }
    };
    let json = args.json();
    match cli::run(args) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            cli::report_error(&error, json);
            ExitCode::from(2)
        }
    }
}
