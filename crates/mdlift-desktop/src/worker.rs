use std::{path::PathBuf, thread};

use anyhow::{Context, Result};
use async_channel::{Receiver, Sender};
use mdlift_core::{
    batch::{self, Summary},
    converter::{Converter, firecrawl::Firecrawl},
};

pub struct Request {
    pub input: PathBuf,
    pub output: Option<PathBuf>,
    pub recursive: bool,
    pub overwrite: bool,
}

#[derive(Debug)]
pub enum Event {
    Planned {
        total: usize,
        output: PathBuf,
    },
    FileFinished {
        input: PathBuf,
        output: PathBuf,
        error: Option<String>,
    },
    Finished(Summary),
    Failed(String),
}

pub fn start(request: Request, api_key: String) -> Result<Receiver<Event>> {
    let (sender, receiver) = async_channel::unbounded();
    thread::Builder::new()
        .name("mdlift-conversion".into())
        .spawn(move || {
            let result = execute(request, &sender, || Firecrawl::new(&api_key));
            if let Err(error) = result {
                let _ = sender.send_blocking(Event::Failed(format!("{error:#}")));
            }
            // Dropping the sender also wakes the UI if the worker exits unexpectedly.
        })
        .context("Failed to start conversion worker")?;
    Ok(receiver)
}

fn execute<C: Converter>(
    request: Request,
    sender: &Sender<Event>,
    converter: impl FnOnce() -> Result<C>,
) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let converter = converter()?;
        let batch = batch::plan(
            &request.input,
            request.output.as_deref(),
            request.recursive,
            request.overwrite,
            &converter,
        )?;
        sender.try_send(Event::Planned {
            total: batch.jobs.len(),
            output: batch.output.clone(),
        })?;
        let summary = batch::run(&batch, &converter, request.overwrite, |job, result| {
            let _ = sender.try_send(Event::FileFinished {
                input: job.input.clone(),
                output: job.output.clone(),
                error: result.as_ref().err().map(|error| format!("{error:#}")),
            });
        })
        .await;
        let _ = sender.try_send(Event::Finished(summary));
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    struct FakeConverter;
    impl Converter for FakeConverter {
        fn supports(&self, path: &Path) -> bool {
            path.extension().is_some_and(|ext| ext == "pdf")
        }
        async fn convert(&self, path: &Path) -> Result<String> {
            anyhow::ensure!(path.file_name().unwrap() != "bad.pdf", "Invalid document");
            Ok("# Converted\n".into())
        }
    }

    #[test]
    fn worker_reports_progress_and_keeps_going_after_failure() -> Result<()> {
        let root = tempfile::tempdir()?;
        fs::write(root.path().join("bad.pdf"), "input")?;
        fs::write(root.path().join("good.pdf"), "input")?;
        let (sender, receiver) = async_channel::unbounded();
        execute(
            Request {
                input: root.path().to_path_buf(),
                output: None,
                recursive: false,
                overwrite: false,
            },
            &sender,
            || Ok(FakeConverter),
        )?;
        assert!(matches!(
            receiver.try_recv()?,
            Event::Planned { total: 2, .. }
        ));
        assert!(matches!(
            receiver.try_recv()?,
            Event::FileFinished { error: Some(_), .. }
        ));
        assert!(matches!(
            receiver.try_recv()?,
            Event::FileFinished { error: None, .. }
        ));
        assert!(matches!(
            receiver.try_recv()?,
            Event::Finished(Summary {
                converted: 1,
                failed: 1
            })
        ));
        assert_eq!(
            fs::read_to_string(root.path().join(".mdlift/good.md"))?,
            "# Converted\n"
        );
        Ok(())
    }

    #[test]
    fn missing_key_returns_an_error_event_without_network() -> Result<()> {
        let events = start(
            Request {
                input: "unused.pdf".into(),
                output: None,
                recursive: false,
                overwrite: false,
            },
            String::new(),
        )?;
        assert!(
            matches!(events.recv_blocking()?, Event::Failed(message) if message.contains("FIRECRAWL_API_KEY"))
        );
        assert!(events.recv_blocking().is_err());
        Ok(())
    }
}
