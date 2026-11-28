use std::{fs, process::Command};

use anyhow::Result;

fn command(directory: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mdlift"));
    command.current_dir(directory);
    for name in [
        "FIRECRAWL_API_KEY",
        "MDLIFT_PATH",
        "MDLIFT_OUTPUT",
        "MDLIFT_RECURSIVE",
    ] {
        command.env_remove(name);
    }
    command
}

#[test]
fn help_and_missing_key_do_not_display_secrets() -> Result<()> {
    let root = tempfile::tempdir()?;
    let help = command(root.path())
        .arg("--help")
        .env("FIRECRAWL_API_KEY", "never-display-this")
        .output()?;
    assert!(help.status.success());
    let text = String::from_utf8(help.stdout)?;
    assert!(text.contains("--recursive"));
    assert!(text.contains("MDLIFT_PATH"));
    assert!(!text.contains("never-display-this"));
    fs::write(root.path().join("document.pdf"), "input")?;
    let missing = command(root.path()).arg("document.pdf").output()?;
    assert!(!missing.status.success());
    assert!(String::from_utf8(missing.stderr)?.contains("FIRECRAWL_API_KEY is not set"));
    Ok(())
}

#[test]
fn dotenv_environment_and_argument_precedence() -> Result<()> {
    let root = tempfile::tempdir()?;
    fs::create_dir(root.path().join("documents"))?;
    fs::write(
        root.path().join(".env"),
        "FIRECRAWL_API_KEY=dotenv-secret\nMDLIFT_PATH=missing-from-dotenv\nMDLIFT_OUTPUT=from-dotenv\nMDLIFT_RECURSIVE=true\n",
    )?;
    // An existing (even empty) environment variable must override .env.
    fs::write(root.path().join("key-test.pdf"), "input")?;
    let empty_key = command(root.path())
        .env("FIRECRAWL_API_KEY", "")
        .arg("key-test.pdf")
        .output()?;
    assert!(String::from_utf8(empty_key.stderr)?.contains("FIRECRAWL_API_KEY is not set"));
    // Environment path wins over .env. Empty directory produces no network request.
    let environment = command(root.path())
        .env("MDLIFT_PATH", "documents")
        .env("MDLIFT_OUTPUT", "from-environment")
        .output()?;
    assert!(String::from_utf8(environment.stderr)?.contains("No supported files found"));
    assert!(!root.path().join("from-environment").exists());
    // Explicit path/output win over environment and .env.
    let arguments = command(root.path())
        .env("MDLIFT_PATH", "missing-from-environment")
        .env("MDLIFT_OUTPUT", "unused")
        .args(["documents", "-o", "from-arguments"])
        .output()?;
    assert!(String::from_utf8(arguments.stderr)?.contains("No supported files found"));
    assert!(!root.path().join("from-arguments").exists());
    assert!(!root.path().join("unused").exists());
    Ok(())
}

#[test]
fn dry_run_and_completed_workspaces_need_no_key_or_network() -> Result<()> {
    let root = tempfile::tempdir()?;
    fs::write(root.path().join("one.pdf"), "input")?;
    let inspect = command(root.path()).args([".", "--dry-run"]).output()?;
    assert!(inspect.status.success());
    assert!(String::from_utf8(inspect.stdout)?.contains("1 pending"));
    assert!(!root.path().join(".mdlift").exists());
    fs::create_dir(root.path().join(".mdlift"))?;
    fs::write(root.path().join(".mdlift/one.md"), "# Existing")?;
    let complete = command(root.path()).arg(".").output()?;
    assert!(complete.status.success());
    assert!(String::from_utf8(complete.stdout)?.contains("0 pending; 1 available"));
    let forced = command(root.path())
        .args([".", "--dry-run", "--force"])
        .output()?;
    assert!(forced.status.success());
    assert!(String::from_utf8(forced.stdout)?.contains("1 pending; 1 available"));
    let alias = command(root.path())
        .args([".", "--dry-run", "--overwrite"])
        .output()?;
    assert!(alias.status.success());
    Ok(())
}
