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
    let summary = batch::run(&batch, &converter, false, |_, _| {}).await;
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
fn rejects_collisions_existing_output_empty_and_unsupported_inputs() -> Result<()> {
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
    fs::write(root.path().join(".mdlift/one.md"), "existing")?;
    assert!(batch::plan(&root.path().join("one.pdf"), None, false, false, &converter).is_err());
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
    let summary = batch::run(&batch, &converter, true, |_, _| {}).await;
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
    assert_eq!(fs::read_dir(root.path().join(".mdlift"))?.count(), 2);
    Ok(())
}

#[tokio::test]
async fn output_created_after_planning_is_not_overwritten() -> Result<()> {
    let root = tempdir()?;
    fs::write(root.path().join("one.pdf"), "input")?;
    let converter = FakeConverter::default();
    let batch = batch::plan(root.path(), None, false, false, &converter)?;
    fs::write(&batch.jobs[0].output, "existing")?;
    let summary = batch::run(&batch, &converter, false, |_, _| {}).await;
    assert_eq!(summary.failed, 1);
    assert!(converter.calls.borrow().is_empty());
    assert_eq!(fs::read_to_string(&batch.jobs[0].output)?, "existing");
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
    symlink(outside.path(), batch.output.join("sub"))?;
    let summary = batch::run(&batch, &converter, false, |_, _| {}).await;
    assert_eq!(summary.failed, 1);
    assert!(!outside.path().join("one.md").exists());
    assert!(converter.calls.borrow().is_empty());
    Ok(())
}
