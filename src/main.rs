mod cli;
mod config;
mod contract;
mod gate;
mod policy;
mod probe;
mod project;
mod project_metadata;
mod runtime;
mod runtime_adapter;

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let args = cli::Args::parse();
    let json = args.json();
    match cli::run(args) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            cli::report_error(&error, json);
            ExitCode::from(2)
        }
    }
}
