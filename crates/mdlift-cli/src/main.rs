mod tui;

use std::{
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
};

use anyhow::{Context, Result, bail};
use clap::Parser;
use mdlift_core::{batch, converter::firecrawl::Firecrawl};

#[derive(Parser)]
#[command(version, about = "Convert local documents to Markdown")]
struct Args {
    /// File or directory; opens the interactive browser when omitted
    #[arg(env = "MDLIFT_PATH")]
    path: Option<PathBuf>,
    /// Output directory (default: .mdlift inside the input directory)
    #[arg(short, long, env = "MDLIFT_OUTPUT")]
    output: Option<PathBuf>,
    /// Include subdirectories
    #[arg(short, long, env = "MDLIFT_RECURSIVE")]
    recursive: bool,
    /// Open the interactive browser at the given path
    #[arg(long)]
    tui: bool,
    /// Reconvert all selected files, including existing Markdown
    #[arg(short, long, alias = "overwrite")]
    force: bool,
    /// List pending documents without uploading them
    #[arg(long)]
    dry_run: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    match execute().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn execute() -> Result<()> {
    match dotenvy::dotenv() {
        Ok(_) => (),
        Err(dotenvy::Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => (),
        Err(_) => bail!("Failed to load .env; check its format and permissions"),
    }
    let args = Args::parse();
    let api_key = std::env::var("FIRECRAWL_API_KEY").unwrap_or_default();
    let key_available = !api_key.trim().is_empty();
    let (path, recursive) = if args.tui || args.path.is_none() {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            bail!(
                "The browser requires an interactive terminal. Provide a file or directory (mdlift --help)"
            );
        }
        let Some(selection) = tui::browse(
            args.path,
            args.recursive,
            args.output.as_deref(),
            key_available,
        )?
        else {
            return Ok(());
        };
        (selection.path, selection.recursive)
    } else {
        (
            args.path.context("Provide a file or directory")?,
            args.recursive,
        )
    };
    let batch = batch::inspect(
        &path,
        args.output.as_deref(),
        recursive,
        args.force,
        Firecrawl::supports_path,
    )?;
    println!(
        "{} pending; {} available; {} unsupported. Output: {}",
        batch.jobs.len(),
        batch.completed.len(),
        batch.skipped,
        batch.output.display()
    );
    for job in &batch.jobs {
        println!(
            "PENDING {} -> {}",
            job.input.display(),
            job.output.display()
        );
    }
    if args.dry_run || batch.jobs.is_empty() {
        return Ok(());
    }
    let converter = Firecrawl::new(&api_key)?;
    let summary = batch::run(&batch, &converter, args.force, |job, result| match result {
        Ok(()) => println!("OK {} -> {}", job.input.display(), job.output.display()),
        Err(error) => eprintln!("FAILED {}: {error:#}", job.input.display()),
    })
    .await?;
    println!(
        "{} converted; {} failed.",
        summary.converted, summary.failed
    );
    if summary.failed > 0 {
        bail!("Batch completed with failures");
    }
    Ok(())
}
