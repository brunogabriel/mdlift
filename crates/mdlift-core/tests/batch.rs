use std::{cell::RefCell, fs, path::Path};

use anyhow::{Result, bail};
use mdlift_core::{batch, converter::Converter};
use tempfile::tempdir;

#[derive(Default)]
struct FakeConverter {
    calls: RefCell<Vec<String>>,
}

impl Converter for FakeConverter {
    fn supports(&self, path: &Path) -> bool {
        matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("pdf" | "docx")
        )
    }

    async fn convert(&self, path: &Path) -> Result<String> {
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        self.calls.borrow_mut().push(name.clone());
        if name == "bad.pdf" {
            bail!("invalid document");
        }
        Ok(format!("# {name}\n"))
    }
}

#[tokio::test]
async fn recursive_batch_preserves_tree_and_excludes_hidden_output_and_unsupported() -> Result<()> {
    let root = tempdir()?;
    fs::create_dir_all(root.path().join("sub"))?;
    fs::create_dir_all(root.path().join(".git"))?;
    fs::create_dir_all(root.path().join("result"))?;
    for path in [
        "top.pdf",
        "sub/nested.docx",
        ".secret.pdf",
        ".git/private.pdf",
        "notes.txt",
        "result/old.pdf",
    ] {
        fs::write(root.path().join(path), "input")?;
    }
    let converter = FakeConverter::default();
    let output = root.path().join("result");
    let batch = batch::plan(root.path(), Some(&output), true, false, &converter)?;
    assert_eq!(batch.jobs.len(), 2);
    assert_eq!(batch.skipped, 1);
    let summary = batch::run(&batch, &converter, false, |_, _| {}).await?;
    assert_eq!(summary.converted, 2);
    assert_eq!(summary.failed, 0);
    assert_eq!(
        fs::read_to_string(output.join("sub/nested.md"))?,
        "# nested.docx\n"
    );
    assert!(output.join("top.md").exists());
    assert!(!output.join(".secret.md").exists());
    Ok(())
}

#[test]
fn non_recursive_batch_and_single_file_default_output() -> Result<()> {
    let root = tempdir()?;
    fs::create_dir(root.path().join("sub"))?;
    fs::write(root.path().join("one.pdf"), "input")?;
    fs::write(root.path().join("sub/two.pdf"), "input")?;
    let converter = FakeConverter::default();
    let batch = batch::plan(root.path(), None, false, false, &converter)?;
    assert_eq!(batch.jobs.len(), 1);
    assert_eq!(batch.jobs[0].output, root.path().join(".mdlift/one.md"));
    let single = batch::plan(
        &root.path().join("sub/two.pdf"),
        None,
        true,
        false,
        &converter,
    )?;
    assert_eq!(
        single.jobs[0].output,
        root.path().join("sub/.mdlift/two.md")
    );
    Ok(())
}

#[test]
fn rejects_collisions_and_unsupported_inputs_but_skips_existing_output() -> Result<()> {
    let root = tempdir()?;
    let converter = FakeConverter::default();
    assert!(batch::plan(root.path(), None, true, false, &converter).is_err());
    fs::write(root.path().join("one.pdf"), "input")?;
    fs::write(root.path().join("one.docx"), "input")?;
    assert!(
        batch::plan(root.path(), None, true, true, &converter)
            .err()
            .unwrap()
            .to_string()
            .contains("Output collision")
    );
    fs::create_dir_all(root.path().join(".mdlift"))?;
    fs::write(root.path().join(".mdlift/one.md"), "existing")?;
    let existing = batch::plan(&root.path().join("one.pdf"), None, false, false, &converter)?;
    assert!(existing.jobs.is_empty());
    assert_eq!(existing.completed.len(), 1);
    assert!(batch::plan(&root.path().join("one.pdf"), None, false, true, &converter).is_ok());
    fs::write(root.path().join("notes.txt"), "input")?;
    assert!(
        batch::plan(
            &root.path().join("notes.txt"),
            None,
            false,
            false,
            &converter
        )
        .is_err()
    );
    assert!(converter.calls.borrow().is_empty());
    Ok(())
}

#[tokio::test]
async fn failures_continue_and_failed_conversion_preserves_existing_markdown() -> Result<()> {
    let root = tempdir()?;
    fs::write(root.path().join("bad.pdf"), "input")?;
    fs::write(root.path().join("good.pdf"), "input")?;
    fs::create_dir(root.path().join(".mdlift"))?;
    fs::write(root.path().join(".mdlift/bad.md"), "keep me")?;
    fs::write(root.path().join(".mdlift/good.md"), "replace me")?;
    let converter = FakeConverter::default();
    let batch = batch::plan(root.path(), None, false, true, &converter)?;
    let summary = batch::run(&batch, &converter, true, |_, _| {}).await?;
    assert_eq!(summary.failed, 1);
    assert_eq!(summary.converted, 1);
    assert_eq!(
        fs::read_to_string(root.path().join(".mdlift/bad.md"))?,
        "keep me"
    );
    assert_eq!(
        fs::read_to_string(root.path().join(".mdlift/good.md"))?,
        "# good.pdf\n"
    );
    assert_eq!(fs::read_dir(root.path().join(".mdlift"))?.count(), 3);
    Ok(())
}

#[tokio::test]
async fn output_created_after_planning_is_not_overwritten() -> Result<()> {
    let root = tempdir()?;
    fs::write(root.path().join("one.pdf"), "input")?;
    let converter = FakeConverter::default();
    let batch = batch::plan(root.path(), None, false, false, &converter)?;
    fs::create_dir_all(&batch.output)?;
    fs::write(&batch.jobs[0].output, "existing")?;
    let summary = batch::run(&batch, &converter, false, |_, _| {}).await?;
    assert_eq!(summary.failed, 1);
    assert!(converter.calls.borrow().is_empty());
    assert_eq!(fs::read_to_string(&batch.jobs[0].output)?, "existing");
    Ok(())
}

#[tokio::test]
async fn incremental_runs_recover_errors_and_only_convert_missing_artifacts() -> Result<()> {
    use mdlift_core::workspace::{self, Status};
    let root = tempdir()?;
    fs::create_dir(root.path().join("sub"))?;
    for name in ["good.pdf", "sub/nested.pdf", "bad.pdf"] {
        fs::write(root.path().join(name), "input")?;
    }
    let converter = FakeConverter::default();
    let first = batch::plan(root.path(), None, true, false, &converter)?;
    assert!(
        !first.output.exists(),
        "Inspection must not create a workspace"
    );
    let summary = batch::run(&first, &converter, false, |_, _| {}).await?;
    assert_eq!(summary.converted, 2);
    assert_eq!(summary.failed, 1);
    let state = workspace::load(&first.output)?.unwrap();
    assert!(state.recursive);
    assert!(matches!(
        state.files[Path::new("bad.pdf")].status,
        Status::Failed
    ));
    assert_eq!(
        state.files[Path::new("bad.pdf")].error.as_deref(),
        Some("invalid document")
    );
    assert_eq!(state.files[Path::new("good.pdf")].attempts, 1);
    let remaining = batch::plan(root.path(), None, true, false, &converter)?;
    assert_eq!(remaining.jobs.len(), 1);
    assert!(remaining.jobs[0].input.ends_with("bad.pdf"));
    assert_eq!(
        batch::run(&remaining, &converter, false, |_, _| {})
            .await?
            .failed,
        1
    );
    let retried = workspace::load(&first.output)?.unwrap();
    assert_eq!(retried.files[Path::new("bad.pdf")].attempts, 2);
    assert_eq!(retried.files[Path::new("good.pdf")].attempts, 1);
    fs::remove_file(first.output.join("sub/nested.md"))?;
    let deleted = batch::plan(root.path(), None, true, false, &converter)?;
    assert_eq!(deleted.jobs.len(), 2);
    let forced = batch::plan(root.path(), None, true, true, &converter)?;
    assert_eq!(forced.jobs.len(), 3);
    let nested = batch::plan(&root.path().join("sub"), None, true, false, &converter)?;
    assert_eq!(nested.jobs[0].output, first.output.join("sub/nested.md"));
    let reopened = batch::plan(&first.output, None, true, false, &converter)?;
    assert_eq!(reopened.jobs.len(), 2);
    Ok(())
}

#[tokio::test]
async fn forced_failure_preserves_old_artifact_and_metadata_records_error() -> Result<()> {
    use mdlift_core::workspace::{self, Status};
    let root = tempdir()?;
    fs::write(root.path().join("bad.pdf"), "input")?;
    fs::create_dir(root.path().join(".mdlift"))?;
    fs::write(root.path().join(".mdlift/bad.md"), "previous result")?;
    let converter = FakeConverter::default();
    let forced = batch::plan(root.path(), None, false, true, &converter)?;
    assert_eq!(
        batch::run(&forced, &converter, true, |_, _| {})
            .await?
            .failed,
        1
    );
    let state = workspace::load(&forced.output)?.unwrap();
    assert!(matches!(
        state.files[Path::new("bad.pdf")].status,
        Status::Failed
    ));
    assert_eq!(
        fs::read_to_string(forced.output.join("bad.md"))?,
        "previous result"
    );
    assert!(
        batch::plan(root.path(), None, false, false, &converter)?
            .jobs
            .is_empty()
    );
    Ok(())
}

#[test]
fn corrupt_or_unsupported_metadata_is_rejected_without_uploads() -> Result<()> {
    let root = tempdir()?;
    let output = root.path().join(".mdlift");
    fs::create_dir(&output)?;
    fs::write(root.path().join("one.pdf"), "input")?;
    let converter = FakeConverter::default();
    fs::write(output.join("state.json"), "invalid JSON")?;
    assert!(batch::plan(root.path(), None, true, false, &converter).is_err());
    fs::write(
        output.join("state.json"),
        format!(
            r#"{{"version":2,"source_root":{},"files":{{}}}}"#,
            serde_json::to_string(root.path())?
        ),
    )?;
    assert!(batch::plan(root.path(), None, true, false, &converter).is_err());
    assert!(converter.calls.borrow().is_empty());
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn skips_input_symlinks_and_rejects_output_escape() -> Result<()> {
    use std::os::unix::fs::symlink;
    let root = tempdir()?;
    let outside = tempdir()?;
    fs::write(outside.path().join("secret.pdf"), "secret")?;
    symlink(
        outside.path().join("secret.pdf"),
        root.path().join("link.pdf"),
    )?;
    symlink(outside.path(), root.path().join("linked"))?;
    fs::create_dir(root.path().join("sub"))?;
    fs::write(root.path().join("sub/one.pdf"), "input")?;
    let converter = FakeConverter::default();
    let batch = batch::plan(root.path(), None, true, false, &converter)?;
    assert_eq!(batch.jobs.len(), 1);
    fs::create_dir_all(&batch.output)?;
    symlink(outside.path(), batch.output.join("sub"))?;
    let summary = batch::run(&batch, &converter, false, |_, _| {}).await?;
    assert_eq!(summary.failed, 1);
    assert!(!outside.path().join("one.md").exists());
    assert!(converter.calls.borrow().is_empty());
    Ok(())
}
