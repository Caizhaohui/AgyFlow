use std::process::Command;

fn binary() -> &'static str {
    option_env!("CARGO_BIN_EXE_agyflow")
        .or(option_env!("CARGO_BIN_EXE_agy-collab"))
        .expect("Cargo must provide the package binary path")
}

#[cfg(target_os = "linux")]
#[test]
fn help_and_version_output_fail_when_stdout_cannot_be_written()
-> Result<(), Box<dyn std::error::Error>> {
    use std::{fs::OpenOptions, process::Stdio};

    for argument in ["--help", "--version"] {
        let output = OpenOptions::new().write(true).open("/dev/full")?;
        let status = Command::new(binary())
            .arg(argument)
            .stdout(Stdio::from(output))
            .stderr(Stdio::null())
            .status()?;
        assert_eq!(status.code(), Some(2), "{argument} output must fail");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn json_parse_errors_fail_when_stdout_cannot_be_written()
-> Result<(), Box<dyn std::error::Error>> {
    use std::{fs::OpenOptions, process::Stdio};

    let output = OpenOptions::new().write(true).open("/dev/full")?;
    let status = Command::new(binary())
        .args(["--version", "--json"])
        .stdout(Stdio::from(output))
        .stderr(Stdio::null())
        .status()?;
    assert_eq!(status.code(), Some(2));
    Ok(())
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
