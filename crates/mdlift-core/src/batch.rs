use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use walkdir::WalkDir;

use crate::converter::Converter;

#[derive(Debug)]
pub struct Job {
    pub input: PathBuf,
    pub output: PathBuf,
}

pub struct Batch {
    pub jobs: Vec<Job>,
    pub output: PathBuf,
    pub skipped: usize,
}

#[derive(Default, Debug)]
pub struct Summary {
    pub converted: usize,
    pub failed: usize,
}

/// Plan the entire batch before sending documents or replacing output files.
pub fn plan(
    input: &Path,
    output: Option<&Path>,
    recursive: bool,
    overwrite: bool,
    converter: &impl Converter,
) -> Result<Batch> {
    ensure!(
        !fs::symlink_metadata(input)?.file_type().is_symlink(),
        "Input cannot be a symbolic link"
    );
    let input = input.canonicalize().context("Input not found")?;
    ensure!(
        input.is_file() || input.is_dir(),
        "Input must be a file or directory"
    );
    let base = if input.is_dir() {
        input.as_path()
    } else {
        input.parent().context("Input has no parent directory")?
    };
    let output = output
        .map(Path::to_path_buf)
        .unwrap_or_else(|| base.join(".mdlift"));
    fs::create_dir_all(&output).context("Failed to create output directory")?;
    let output = output.canonicalize()?;
    ensure!(
        !input.starts_with(&output),
        "Output cannot be the input or one of its ancestors"
    );
    let mut skipped = 0;
    let paths = if input.is_file() {
        ensure!(converter.supports(&input), "Unsupported file format");
        vec![input.clone()]
    } else {
        let mut paths = Vec::new();
        let walker = WalkDir::new(&input)
            .follow_links(false)
            .max_depth(if recursive { usize::MAX } else { 1 })
            .into_iter()
            .filter_entry(|entry| {
                entry.depth() == 0
                    || (entry.path() != output
                        && !entry.file_name().to_string_lossy().starts_with('.'))
            });
        for entry in walker {
            let entry = entry.context("Failed to list input directory")?;
            if entry.file_type().is_file() {
                if converter.supports(entry.path()) {
                    paths.push(entry.into_path());
                } else {
                    skipped += 1;
                }
            }
        }
        paths.sort();
        paths
    };
    ensure!(!paths.is_empty(), "No supported files found");
    let mut destinations = HashSet::new();
    let mut jobs = Vec::new();
    for path in paths {
        let destination = output.join(path.strip_prefix(base)?).with_extension("md");
        ensure!(
            destinations.insert(destination.clone()),
            "Output collision at {}: files have the same stem and different extensions",
            destination.display()
        );
        ensure!(
            !destination.try_exists()? || overwrite,
            "Output already exists: {} (use --overwrite to replace it)",
            destination.display()
        );
        jobs.push(Job {
            input: path,
            output: destination,
        });
    }
    Ok(Batch {
        jobs,
        output,
        skipped,
    })
}

pub async fn run(
    batch: &Batch,
    converter: &impl Converter,
    overwrite: bool,
    mut progress: impl FnMut(&Job, &Result<()>),
) -> Summary {
    let mut summary = Summary::default();
    for job in &batch.jobs {
        let result = async {
            // Verify writability before paying for the conversion.
            let parent = job
                .output
                .parent()
                .context("Output has no parent directory")?;
            fs::create_dir_all(parent)?;
            ensure!(
                parent.canonicalize()?.starts_with(&batch.output),
                "Output directory contains a link outside the destination"
            );
            ensure!(
                !job.output.try_exists()? || overwrite,
                "Output already exists"
            );
            let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
            let markdown = converter.convert(&job.input).await?;
            temporary.write_all(markdown.as_bytes())?;
            if overwrite {
                temporary.persist(&job.output)?;
            } else {
                temporary.persist_noclobber(&job.output)?;
            }
            Ok(())
        }
        .await;
        if result.is_ok() {
            summary.converted += 1;
        } else {
            summary.failed += 1;
        }
        progress(job, &result);
    }
    summary
}
