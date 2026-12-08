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
    let raw: Vec<String> = std::env::args().collect();
    let json_requested = raw.iter().any(|arg| arg == "--json");
    let args = match cli::Args::try_parse_from(raw.clone()) {
        Ok(args) => args,
        Err(error) => {
            if json_requested {
                let value = serde_json::json!({
                    "state": "FAIL",
                    "error": "invalid command line"
                });
                println!("{value}");
            } else {
                let _ = error.print();
            }
            return ExitCode::from(2);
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
