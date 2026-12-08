use std::process::Command;

fn binary() -> &'static str {
    option_env!("CARGO_BIN_EXE_agyflow")
        .or(option_env!("CARGO_BIN_EXE_agy-collab"))
        .expect("Cargo must provide the package binary path")
}

#[test]
fn help_and_version_are_successful_and_json_parse_errors_remain_failures()
-> Result<(), Box<dyn std::error::Error>> {
    let package_name = env!("CARGO_PKG_NAME");
    for arg in ["--help", "--version"] {
        let output = Command::new(binary()).arg(arg).output()?;
        assert!(output.status.success());
        let text = format!(
            "{}{}",
            String::from_utf8(output.stdout)?,
            String::from_utf8(output.stderr)?
        );
        assert!(text.contains(package_name));
    }

    let output = Command::new(binary())
        .args(["--version", "--json"])
        .output()?;
    assert_eq!(output.status.code(), Some(2));
    Ok(())
}
