use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

pub const STATE_FILE: &str = "state.json";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    Succeeded,
    Failed,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Record {
    pub status: Status,
    pub attempts: usize,
    pub updated_at: u64,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct State {
    pub version: u32,
    pub source_root: PathBuf,
    #[serde(default)]
    pub recursive: bool,
    pub files: BTreeMap<PathBuf, Record>,
}

impl State {
    pub fn new(source_root: PathBuf) -> Self {
        Self {
            version: 1,
            source_root,
            recursive: false,
            files: BTreeMap::new(),
        }
    }

    pub fn record(&mut self, source: &Path, status: Status, error: Option<String>) {
        let previous = self.files.get(source).map_or(0, |record| record.attempts);
        let attempts = if matches!(status, Status::Running) {
            previous.saturating_add(1)
        } else {
            previous
        };
        self.files.insert(
            source.to_path_buf(),
            Record {
                status,
                attempts,
                error,
                updated_at: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            },
        );
    }
}

pub fn load(output: &Path) -> Result<Option<State>> {
    let path = output.join(STATE_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        metadata.is_file() && !metadata.file_type().is_symlink(),
        "Workspace state must be a regular file"
    );
    let state: State = serde_json::from_reader(fs::File::open(&path)?)
        .with_context(|| format!("Cannot read workspace state: {}", path.display()))?;
    ensure!(
        state.version == 1,
        "Unsupported workspace state version: {}",
        state.version
    );
    ensure!(
        state.source_root.is_absolute(),
        "Workspace source root must be absolute"
    );
    for source in state.files.keys() {
        ensure!(
            !source.as_os_str().is_empty()
                && source
                    .components()
                    .all(|part| matches!(part, Component::Normal(_))),
            "Invalid relative source path in workspace state"
        );
    }
    Ok(Some(state))
}

pub fn save(output: &Path, state: &State) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(output)?;
    serde_json::to_writer_pretty(&mut file, state)?;
    file.write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.persist(output.join(STATE_FILE))
        .context("Failed to publish workspace state")?;
    Ok(())
}

/// Resolve an output path without creating a workspace during inspection.
pub fn resolve_output(path: &Path) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    if path.try_exists()? {
        ensure!(path.is_dir(), "Output must be a directory");
        return path
            .canonicalize()
            .context("Cannot resolve output directory");
    }
    let parent = resolve_output(path.parent().context("Output has no parent")?)?;
    if matches!(path.components().next_back(), Some(Component::ParentDir)) {
        return Ok(parent.parent().unwrap_or(&parent).to_path_buf());
    }
    Ok(parent.join(path.file_name().context("Invalid output directory")?))
}

/// Keep nested selections attached to the closest existing workspace.
pub fn discover(input: &Path) -> Option<(PathBuf, PathBuf)> {
    let base = if input.is_file() {
        input.parent()?
    } else {
        input
    };
    for ancestor in base.ancestors() {
        if ancestor.file_name().is_some_and(|name| name == ".mdlift") {
            return Some((ancestor.parent()?.to_path_buf(), ancestor.to_path_buf()));
        }
        let output = ancestor.join(".mdlift");
        if output.is_dir() {
            return Some((ancestor.to_path_buf(), output));
        }
    }
    None
}
