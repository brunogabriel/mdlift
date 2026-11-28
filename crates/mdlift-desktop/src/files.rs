use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

const MAX_PREVIEW_BYTES: u64 = 5_000_000;

#[derive(Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
    pub children: Vec<Entry>,
}

pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

/// List a workspace one level at a time; never follow symlinks.
pub fn list_directory(root: &Path) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(root).with_context(|| format!("Cannot read {}", root.display()))? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if kind.is_file() || kind.is_dir() {
            entries.push(Entry {
                path: entry.path(),
                directory: kind.is_dir(),
                children: vec![],
            });
        }
    }
    entries.sort_by_key(|entry| (!entry.directory, entry.path.clone()));
    Ok(entries)
}

/// Only walk output directories when explicitly loading or refreshing results.
pub fn markdown_tree(root: &Path) -> Result<Vec<Entry>> {
    if !root.try_exists()? {
        return Ok(vec![]);
    }
    let mut results = Vec::new();
    for mut entry in list_directory(root)? {
        if entry.directory {
            entry.children = markdown_tree(&entry.path)?;
            if !entry.children.is_empty() {
                results.push(entry);
            }
        } else if is_markdown(&entry.path) {
            results.push(entry);
        }
    }
    Ok(results)
}

pub fn markdown_count(entries: &[Entry]) -> usize {
    entries
        .iter()
        .map(|entry| {
            if entry.directory {
                markdown_count(&entry.children)
            } else {
                1
            }
        })
        .sum()
}

pub fn read_markdown(path: &Path) -> Result<String> {
    ensure!(is_markdown(path), "Select a Markdown (.md) file to preview");
    let file = fs::File::open(path).context("Failed to open Markdown file")?;
    ensure!(
        file.metadata()?.len() <= MAX_PREVIEW_BYTES,
        "Preview is limited to 5 MB; open this file in an external editor"
    );
    let mut bytes = Vec::new();
    file.take(MAX_PREVIEW_BYTES + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_PREVIEW_BYTES,
        "Preview is limited to 5 MB"
    );
    String::from_utf8(bytes).context("Markdown preview requires UTF-8 text")
}

pub fn default_output(input: &Path) -> PathBuf {
    if let Some((_, output)) = mdlift_core::workspace::discover(input) {
        return output;
    }
    let base = if input.is_file() {
        input.parent().unwrap_or(input)
    } else {
        input
    };
    base.join(".mdlift")
}

pub fn inspect(
    input: &Path,
    output: &Path,
    recursive: bool,
    force: bool,
) -> Result<Option<mdlift_core::batch::Batch>> {
    if !input.is_dir() && !mdlift_core::converter::firecrawl::Firecrawl::supports_path(input) {
        return Ok(None);
    }
    let inspection = mdlift_core::batch::inspect(
        input,
        Some(output),
        recursive,
        force,
        mdlift_core::converter::firecrawl::Firecrawl::supports_path,
    );
    match inspection {
        Ok(batch) => Ok(Some(batch)),
        Err(error) if error.to_string() == "No supported files found" => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_tree_preserves_subdirectories_and_filters_files() -> Result<()> {
        let root = tempfile::tempdir()?;
        fs::create_dir(root.path().join("sub"))?;
        fs::create_dir(root.path().join("empty"))?;
        fs::write(root.path().join("sub/result.MD"), "# Result")?;
        fs::write(root.path().join("ignored.pdf"), "input")?;
        fs::write(root.path().join(".hidden.md"), "secret")?;
        let entries = markdown_tree(root.path())?;
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].children[0].path,
            root.path().join("sub/result.MD")
        );
        assert_eq!(read_markdown(&entries[0].children[0].path)?, "# Result");
        assert!(markdown_tree(&root.path().join("missing"))?.is_empty());
        Ok(())
    }

    #[test]
    fn preview_rejects_binary_and_oversized_files() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("invalid.md");
        fs::write(&path, [0xff, 0xfe])?;
        assert!(read_markdown(&path).is_err());
        fs::File::create(&path)?.set_len(MAX_PREVIEW_BYTES + 1)?;
        assert!(
            read_markdown(&path)
                .unwrap_err()
                .to_string()
                .contains("5 MB")
        );
        assert!(read_markdown(&root.path().join("input.pdf")).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn listing_does_not_follow_symlinks() -> Result<()> {
        let root = tempfile::tempdir()?;
        std::os::unix::fs::symlink(root.path(), root.path().join("loop"))?;
        assert!(markdown_tree(root.path())?.is_empty());
        Ok(())
    }
}
