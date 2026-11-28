use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use walkdir::WalkDir;

use crate::converter::Converter;
use crate::workspace::{self, State, Status};

#[derive(Clone, Debug)]
pub struct Job {
    pub input: PathBuf,
    pub output: PathBuf,
}

pub struct Batch {
    pub jobs: Vec<Job>,
    pub output: PathBuf,
    pub skipped: usize,
    pub completed: Vec<PathBuf>,
    pub state: State,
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
    force: bool,
    converter: &impl Converter,
) -> Result<Batch> {
    inspect(input, output, recursive, force, |path| {
        converter.supports(path)
    })
}

pub fn inspect(
    input: &Path,
    output: Option<&Path>,
    recursive: bool,
    force: bool,
    supports: impl Fn(&Path) -> bool,
) -> Result<Batch> {
    ensure!(
        !fs::symlink_metadata(input)?.file_type().is_symlink(),
        "Input cannot be a symbolic link"
    );
    let mut input = input.canonicalize().context("Input not found")?;
    ensure!(
        input.is_file() || input.is_dir(),
        "Input must be a file or directory"
    );
    let mut base = if input.is_dir() {
        input.clone()
    } else {
        input
            .parent()
            .context("Input has no parent directory")?
            .to_path_buf()
    };
    let discovered = if output.is_none() {
        workspace::discover(&input)
    } else {
        None
    };
    if let Some((root, _)) = &discovered {
        base = root.clone();
    }
    let output = output
        .map(Path::to_path_buf)
        .unwrap_or_else(|| discovered.map_or_else(|| base.join(".mdlift"), |(_, output)| output));
    let output = workspace::resolve_output(&output)?;
    if output.file_name().is_some_and(|name| name == ".mdlift")
        && let Some(parent) = output.parent().filter(|parent| input.starts_with(parent))
    {
        base = parent.to_path_buf();
    }
    let state = workspace::load(&output)?;
    if let Some(state) = &state {
        base = state.source_root.clone();
    }
    if input == output && output.file_name().is_some_and(|name| name == ".mdlift") {
        input = base.clone();
    }
    ensure!(
        input.starts_with(&base),
        "Output belongs to a different source workspace: {}",
        base.display()
    );
    ensure!(
        !input.starts_with(&output),
        "Output cannot be the input or one of its ancestors"
    );
    let mut skipped = 0;
    let paths = if input.is_file() {
        ensure!(supports(&input), "Unsupported file format");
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
                if supports(entry.path()) {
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
    let mut completed = Vec::new();
    for path in paths {
        let destination = output.join(path.strip_prefix(&base)?).with_extension("md");
        ensure!(
            destinations.insert(destination.clone()),
            "Output collision at {}: files have the same stem and different extensions",
            destination.display()
        );
        let exists = match fs::symlink_metadata(&destination) {
            Ok(metadata) => {
                ensure!(
                    metadata.is_file() && !metadata.file_type().is_symlink(),
                    "Output must be a regular file: {}",
                    destination.display()
                );
                true
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(error.into()),
        };
        if exists {
            completed.push(path.clone());
        }
        if exists && !force {
            continue;
        }
        jobs.push(Job {
            input: path,
            output: destination,
        });
    }
    let mut state = state.unwrap_or_else(|| State::new(base));
    state.recursive = recursive;
    Ok(Batch {
        jobs,
        output,
        skipped,
        completed,
        state,
    })
}

pub async fn run(
    batch: &Batch,
    converter: &impl Converter,
    overwrite: bool,
    mut progress: impl FnMut(&Job, &Result<()>),
) -> Result<Summary> {
    let mut summary = Summary::default();
    fs::create_dir_all(&batch.output).context("Failed to create output directory")?;
    ensure!(
        batch.output.canonicalize()? == batch.output,
        "Output directory changed after planning"
    );
    let mut state = batch.state.clone();
    for source in &batch.completed {
        let relative = source.strip_prefix(&state.source_root)?.to_path_buf();
        if !state.files.contains_key(&relative) {
            state.record(&relative, Status::Succeeded, None);
        }
    }
    workspace::save(&batch.output, &state)?;
    for job in &batch.jobs {
        let relative = job.input.strip_prefix(&state.source_root)?.to_path_buf();
        state.record(&relative, Status::Running, None);
        workspace::save(&batch.output, &state)?;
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
        state.record(
            &relative,
            if result.is_ok() {
                Status::Succeeded
            } else {
                Status::Failed
            },
            result.as_ref().err().map(|error| format!("{error:#}")),
        );
        workspace::save(&batch.output, &state)?;
        progress(job, &result);
    }
    Ok(summary)
}
