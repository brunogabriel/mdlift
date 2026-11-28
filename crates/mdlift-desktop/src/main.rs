mod app;
mod files;
mod settings;
mod theme;
mod worker;

use std::{cell::RefCell, io, path::PathBuf, process::ExitCode, rc::Rc, sync::Arc};

use anyhow::{Result, bail};
use clap::Parser;
use gpui_kit::*;

#[derive(Parser)]
#[command(
    version,
    about = "Convert documents and browse Markdown in a desktop window"
)]
struct Args {
    /// Initial file or directory
    #[arg(env = "MDLIFT_PATH")]
    path: Option<PathBuf>,
    /// Output directory (default: .mdlift inside the input directory)
    #[arg(short, long, env = "MDLIFT_OUTPUT")]
    output: Option<PathBuf>,
    /// Include subdirectories during conversion
    #[arg(short, long, env = "MDLIFT_RECURSIVE")]
    recursive: bool,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    match dotenvy::dotenv() {
        Ok(_) => (),
        Err(dotenvy::Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => (),
        Err(_) => bail!("Failed to load .env; check its format and permissions"),
    }
    let args = Args::parse();
    let path = args
        .path
        .or_else(|| {
            settings::load_last_input()
                .ok()
                .flatten()
                .filter(|path| path.is_dir())
        })
        .unwrap_or(std::env::current_dir()?)
        .canonicalize()?;
    let api_key = settings::load_api_key()
        .ok()
        .flatten()
        .or_else(|| {
            std::env::var("FIRECRAWL_API_KEY")
                .ok()
                .filter(|key| !key.trim().is_empty())
        })
        .unwrap_or_default();
    let icon = Arc::new(
        image::load_from_memory(include_bytes!("../assets/mdlift-icon.png"))?.into_rgba8(),
    );
    let startup_error = Rc::new(RefCell::new(None));
    let application_error = startup_error.clone();
    application().with_assets(assets::Assets).run(move |cx| {
        theme::init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1380.), px(900.)),
                cx,
            ))),
            window_min_size: Some(size(px(1000.), px(700.))),
            app_id: Some("mdlift".into()),
            icon: Some(icon.clone()),
            titlebar: None,
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        };
        if let Err(error) = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| app::Desktop::new(path, args.output, args.recursive, api_key, window, cx))
        }) {
            *application_error.borrow_mut() = Some(error);
            cx.quit();
        }
        cx.activate(true);
    });
    match startup_error.take() {
        Some(error) => Err(error.context("Failed to open mdlift window")),
        None => Ok(()),
    }
}
