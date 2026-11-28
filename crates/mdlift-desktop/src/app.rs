use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
};

mod views;

use gpui_kit::{
    component::{
        input::InputState,
        tree::{TreeItem, TreeState},
    },
    *,
};

use crate::{
    files::{self, Entry},
    worker::{self, Event, Request},
};

pub struct Desktop {
    input: Entity<InputState>,
    output: Entity<InputState>,
    api_key_input: Entity<InputState>,
    directory: PathBuf,
    output_root: PathBuf,
    entries: Vec<Entry>,
    results: Entity<TreeState>,
    result_paths: HashMap<SharedString, PathBuf>,
    show_results: bool,
    show_pending: bool,
    pending: Vec<mdlift_core::batch::Job>,
    available: usize,
    recovered_output: Option<PathBuf>,
    preview_path: Option<PathBuf>,
    markdown: SharedString,
    source: bool,
    recursive: bool,
    force: bool,
    api_key: String,
    settings_open: bool,
    settings_message: String,
    busy: bool,
    completed: usize,
    total: usize,
    opened_result: bool,
    status: String,
    activity: VecDeque<String>,
    show_activity: bool,
    files_task: Option<Task<()>>,
    preview_task: Option<Task<()>>,
    conversion_task: Option<Task<()>>,
}

impl Desktop {
    pub fn new(
        path: PathBuf,
        output: Option<PathBuf>,
        recursive: bool,
        api_key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let output_root = output
            .clone()
            .unwrap_or_else(|| files::default_output(&path));
        let show_results = path.starts_with(&output_root);
        let selected = if show_results
            && output_root
                .file_name()
                .is_some_and(|name| name == ".mdlift")
        {
            output_root.parent().unwrap().to_path_buf()
        } else {
            path.clone()
        };
        let directory = if selected.is_dir() {
            selected.clone()
        } else {
            selected.parent().unwrap().to_path_buf()
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx).default_value(selected.to_string_lossy().to_string())
        });
        let output = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Default: .mdlift inside the input directory")
                .default_value(
                    output
                        .map(|path| path.to_string_lossy().to_string())
                        .unwrap_or_default(),
                )
        });
        let api_key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Enter your Firecrawl API key")
                .masked(true)
        });
        let results = cx.new(|cx| TreeState::new(cx));
        let mut view = Self {
            input,
            output,
            api_key_input,
            directory,
            output_root,
            entries: vec![],
            results,
            result_paths: HashMap::new(),
            show_results,
            show_pending: false,
            pending: vec![],
            available: 0,
            recovered_output: None,
            preview_path: None,
            markdown: "".into(),
            source: false,
            recursive,
            force: false,
            api_key,
            settings_open: false,
            settings_message: String::new(),
            busy: false,
            completed: 0,
            total: 0,
            opened_result: false,
            status: "Ready. Open a Markdown file or choose documents to convert.".into(),
            activity: VecDeque::new(),
            show_activity: false,
            files_task: None,
            preview_task: None,
            conversion_task: None,
        };
        view.refresh(cx);
        if files::is_markdown(&path) {
            view.preview(path, cx);
        }
        view
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let directory = self.directory.clone();
        let output = self.output_root.clone();
        let input = PathBuf::from(self.input.read(cx).value().as_str());
        let recursive = self.recursive;
        let force = self.force;
        let opening = self.recovered_output.as_ref() != Some(&output);
        self.files_task =
            Some(cx.spawn(async move |view, cx| {
                let (workspace, results, inspection, state) = cx
                    .background_executor()
                    .spawn(async move {
                        let state = mdlift_core::workspace::load(&output);
                        let recursive = recursive
                            || opening
                                && state
                                    .as_ref()
                                    .ok()
                                    .and_then(|state| state.as_ref())
                                    .is_some_and(|state| state.recursive);
                        (
                            files::list_directory(&directory),
                            files::markdown_tree(&output),
                            files::inspect(&input, &output, recursive, force),
                            state,
                        )
                    })
                    .await;
                let _ = view.update(cx, |view, cx| {
                match workspace {
                    Ok(entries) => view.entries = entries,
                    Err(error) => view.status = format!("{error:#}"),
                }
                let opening_workspace = view.recovered_output.as_ref() != Some(&view.output_root);
                let has_source_scope = inspection.as_ref().is_ok_and(|batch| batch.is_some());
                match inspection {
                    Ok(Some(batch)) => {
                        view.pending = batch.jobs;
                        view.available = batch.completed.len();
                    }
                    Ok(None) => {
                        view.pending.clear();
                        view.available = 0;
                    }
                    Err(error) => {
                        view.pending.clear();
                        view.available = 0;
                        if !view.busy {
                            view.status = format!("{error:#}");
                        }
                    }
                }
                match state {
                    Ok(state) => {
                        if view.recovered_output.as_ref() != Some(&view.output_root) {
                            view.recovered_output = Some(view.output_root.clone());
                            view.activity.clear();
                            if let Some(state) = state {
                                view.recursive |= state.recursive;
                                for (source, record) in state.files {
                                    let message = match record.status {
                                        mdlift_core::workspace::Status::Failed => Some(format!(
                                            "FAILED {}: {}",
                                            source.display(),
                                            record.error.unwrap_or_default()
                                        )),
                                        mdlift_core::workspace::Status::Running => Some(format!(
                                            "INTERRUPTED {}: previous attempt did not finish",
                                            source.display()
                                        )),
                                        mdlift_core::workspace::Status::Succeeded => None,
                                    };
                                    if let Some(message) = message {
                                        view.activity.push_back(message);
                                    }
                                }
                                while view.activity.len() > 100 {
                                    view.activity.pop_front();
                                }
                                view.show_activity = !view.activity.is_empty();
                            }
                        }
                    }
                    Err(error) => {
                        view.status = format!("{error:#}");
                    }
                }
                match results {
                    Ok(entries) => {
                        if !has_source_scope { view.available = files::markdown_count(&entries); }
                        if opening_workspace && !entries.is_empty() {
                            view.show_results = true;
                        }
                        view.result_paths.clear();
                        let items = tree_items(entries, &mut view.result_paths);
                        view.results
                            .update(cx, |state, cx| state.set_items(items, cx));
                    }
                    Err(error) => view.status = format!("Failed to read output: {error:#}"),
                }
                cx.notify();
            });
            }));
    }

    fn preview(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.preview_path = Some(path.clone());
        self.markdown = "Loading Markdown...".into();
        self.preview_task = Some(cx.spawn(async move |view, cx| {
            let content = cx
                .background_executor()
                .spawn(async move { files::read_markdown(&path) })
                .await;
            let _ = view.update(cx, |view, cx| {
                match content {
                    Ok(content) => view.markdown = content.into(),
                    Err(error) => {
                        view.markdown = "".into();
                        view.status = format!("{error:#}");
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn set_input(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match path.canonicalize() {
            Ok(path) if path.is_file() || path.is_dir() => {
                let persistence_error = path
                    .is_dir()
                    .then(|| crate::settings::save_last_input(&path).err())
                    .flatten();
                self.input.update(cx, |state, cx| {
                    state.set_value(path.to_string_lossy().to_string(), window, cx)
                });
                self.directory = if path.is_dir() {
                    path.clone()
                } else {
                    path.parent().unwrap().to_path_buf()
                };
                if self.output.read(cx).value().is_empty() {
                    self.output_root = files::default_output(&path);
                }
                self.show_pending = false;
                self.status = match persistence_error {
                    Some(error) => format!(
                        "Selected {} but could not save it as the default folder: {error}",
                        path.display()
                    ),
                    None => format!("Selected {}", path.display()),
                };
                if files::is_markdown(&path) {
                    self.preview(path, cx);
                }
                self.refresh(cx);
            }
            Ok(_) => self.status = "Select a regular file or directory.".into(),
            Err(error) => self.status = format!("Cannot open input: {error}"),
        }
        cx.notify();
    }

    fn choose_path(&mut self, output: bool, directory: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: !directory,
            directories: directory,
            multiple: false,
            prompt: Some(
                if output {
                    "Choose output directory"
                } else if directory {
                    "Open directory"
                } else {
                    "Open file"
                }
                .into(),
            ),
        });
        cx.spawn(async move |view, cx| {
            let result = picker.await;
            cx.update(|cx| {
                let Some(view) = view.upgrade() else {
                    return;
                };
                // InputState needs the window when replacing its text.
                let Some(handle) = cx.windows().first().copied() else {
                    return;
                };
                let _ = handle.update(cx, |_, window, cx| {
                    view.update(cx, |view, cx| match result {
                        Ok(Ok(Some(paths))) => {
                            if view.busy {
                                return;
                            }
                            if let Some(path) = paths.into_iter().next() {
                                if output {
                                    view.output.update(cx, |state, cx| {
                                        state.set_value(
                                            path.to_string_lossy().to_string(),
                                            window,
                                            cx,
                                        )
                                    });
                                    view.output_root = path;
                                    view.show_results = true;
                                    view.refresh(cx);
                                } else {
                                    view.set_input(path, window, cx);
                                }
                                cx.notify();
                            }
                        }
                        Ok(Ok(None)) => (),
                        Ok(Err(error)) => {
                            view.status = format!("Cannot open file picker: {error:#}");
                            cx.notify();
                        }
                        Err(_) => {
                            view.status = "The file picker closed unexpectedly.".into();
                            cx.notify();
                        }
                    });
                });
            });
        })
        .detach();
    }

    fn convert(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.api_key.trim().is_empty() {
            return;
        }
        let output = self.output.read(cx).value();
        let request = Request {
            input: PathBuf::from(self.input.read(cx).value().as_str()),
            output: if output.is_empty() {
                None
            } else {
                Some(output.as_str().into())
            },
            recursive: self.recursive,
            force: self.force,
        };
        let receiver = match worker::start(request, self.api_key.clone()) {
            Ok(receiver) => receiver,
            Err(error) => {
                self.status = format!("{error:#}");
                cx.notify();
                return;
            }
        };
        self.busy = true;
        self.completed = 0;
        self.total = 0;
        self.opened_result = false;
        self.activity.clear();
        self.status = "Planning conversion...".into();
        self.conversion_task = Some(cx.spawn(async move |view, cx| {
            while let Ok(event) = receiver.recv().await {
                if view
                    .update(cx, |view, cx| view.handle_event(event, cx))
                    .is_err()
                {
                    return;
                }
            }
            let _ = view.update(cx, |view, cx| {
                if view.busy {
                    view.busy = false;
                    view.status = "The conversion worker stopped unexpectedly.".into();
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn save_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.api_key_input.read(cx).value().to_string();
        if key.trim().is_empty() {
            self.settings_message = "Enter an API key before saving.".into();
            cx.notify();
            return;
        }
        match crate::settings::save_api_key(&key) {
            Ok(()) => {
                self.api_key = key.trim().to_owned();
                self.api_key_input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                });
                self.settings_message = "Firecrawl API key saved on this device.".into();
                self.status = "Firecrawl API key updated.".into();
            }
            Err(error) => {
                self.settings_message = format!("Could not save API key: {error}");
            }
        }
        cx.notify();
    }

    fn handle_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Planned { total, output } => {
                self.total = total;
                self.output_root = output;
                self.show_results = true;
                self.status = format!("Converting {total} file(s)...");
            }
            Event::FileFinished {
                input,
                output,
                error,
            } => {
                self.completed += 1;
                let message = match error {
                    Some(error) => {
                        self.show_activity = true;
                        format!("FAILED {}: {error}", input.display())
                    }
                    None => {
                        if !self.opened_result {
                            self.opened_result = true;
                            self.preview(output.clone(), cx);
                        }
                        self.refresh(cx);
                        format!("OK {}", output.display())
                    }
                };
                self.status = format!("Processed {} of {} files", self.completed, self.total);
                self.activity.push_back(message);
                if self.activity.len() > 100 {
                    self.activity.pop_front();
                }
            }
            Event::Finished(summary) => {
                self.busy = false;
                self.status = format!(
                    "Done: {} converted; {} failed.",
                    summary.converted, summary.failed
                );
                self.refresh(cx);
            }
            Event::Failed(error) => {
                self.busy = false;
                self.show_activity = true;
                self.activity.push_back(format!("ERROR {error}"));
                if self.activity.len() > 100 {
                    self.activity.pop_front();
                }
                self.status = error;
            }
        }
        cx.notify();
    }

    fn diagnostics(&self) -> String {
        let mut report = format!("mdlift activity\n{}\n", self.status);
        for line in &self.activity {
            report.push('\n');
            report.push_str(line);
        }
        report
    }
}

fn tree_items(entries: Vec<Entry>, paths: &mut HashMap<SharedString, PathBuf>) -> Vec<TreeItem> {
    entries
        .into_iter()
        .map(|entry| {
            let id: SharedString = paths.len().to_string().into();
            let label = entry
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            paths.insert(id.clone(), entry.path);
            TreeItem::new(id, label)
                .expanded(true)
                .children(tree_items(entry.children, paths))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{
        AppContext, Bounds, Entity, TestAppContext, WindowBounds, WindowOptions, px, size,
    };
    use mdlift_core::batch::Summary;

    use super::Desktop;
    use crate::worker::Event;

    fn open(
        cx: &mut TestAppContext,
        path: PathBuf,
        key: &str,
    ) -> (gpui_kit::AnyWindowHandle, Entity<Desktop>) {
        cx.update(crate::theme::init);
        cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None,
                        size(px(1180.), px(800.)),
                        cx,
                    ))),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Desktop::new(path, None, false, key.into(), window, cx)),
            )
            .unwrap()
        })
    }

    #[gpui_kit::test]
    fn preview_and_source_work_without_credentials(cx: &mut TestAppContext) {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("result.md");
        fs::write(&path, "# Result\n\n**Readable** Markdown.").unwrap();
        let (handle, view) = open(cx, path.clone(), "");
        cx.run_until_parked();
        cx.update(|cx| {
            assert_eq!(view.read(cx).preview_path, Some(path));
            assert!(view.read(cx).markdown.contains("Readable"));
            assert!(!view.read(cx).busy);
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("convert").disabled(), Some(true));
            assert!(window.find("toggle-source").visible());
            window.click("toggle-source", cx);
            assert!(view.read(cx).source);
            window.click("toggle-source", cx);
            assert!(!view.read(cx).source);
            assert!(
                window.find("toggle-source").bounds().top()
                    > window.find("output-folder").bounds().bottom()
            );
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn generated_tree_opens_files_and_does_not_preview_directories(cx: &mut TestAppContext) {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join(".mdlift/chapter.md");
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("result.md");
        fs::write(&path, "# Generated result").unwrap();
        let (handle, view) = open(cx, root.path().to_path_buf(), "");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("results-tab", cx);
            window.click(("generated-entry", 1_usize), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| {
            assert_eq!(view.read(cx).preview_path.as_ref(), Some(&path));
            assert!(view.read(cx).markdown.contains("Generated result"));
        });
        cx.update_window(handle, |_, window, cx| {
            window.click(("generated-entry", 0_usize), cx);
            assert_eq!(view.read(cx).preview_path.as_ref(), Some(&path));
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn long_tree_rows_fit_without_overlap_at_minimum_window_size(cx: &mut TestAppContext) {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join(".mdlift/Papers and Works/Book Chapters");
        fs::create_dir_all(&directory).unwrap();
        for name in [
            "Hypotheses Engineering in Software Startups - from Business to Architecture.md",
            "Software Architecture Research - a very long document name with spaces.md",
        ] {
            fs::write(directory.join(name), "# Sample").unwrap();
        }
        let (handle, _) = open(cx, root.path().to_path_buf(), "");
        cx.run_until_parked();
        cx.simulate_window_resize(handle, size(px(1000.), px(700.)));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("results-tab", cx);
            let first = window.find(("generated-entry", 2_usize)).bounds();
            let second = window.find(("generated-entry", 3_usize)).bounds();
            assert_eq!(first.size.height, px(crate::theme::ROW_HEIGHT));
            assert!(second.top() >= first.bottom());
            let label = window.find(("generated-label", 2_usize)).bounds();
            assert!(label.right() <= first.right());
            assert!(label.size.height <= first.size.height);
            assert!(window.find("toggle-source").bounds().right() <= px(1000.));
            assert!(window.find("copy-log").bounds().right() <= px(1000.));
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn failures_open_activity_and_copy_exact_plain_text(cx: &mut TestAppContext) {
        let root = tempfile::tempdir().unwrap();
        let (handle, view) = open(cx, root.path().to_path_buf(), "test-secret");
        cx.run_until_parked();
        let error = "Firecrawl HTTP 429: rate limit reached; try again later <report&draft>";
        cx.update(|cx| {
            view.update(cx, |view, cx| {
                view.handle_event(Event::Failed(error.into()), cx)
            })
        });
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(view.read(cx).show_activity);
            assert!(window.find("close-activity").visible());
            assert!(
                gpui_kit::base::test_support::texts(window)
                    .iter()
                    .any(|text| { text.visible() && text.text().contains("Firecrawl HTTP 429") })
            );
            window.click("copy-log", cx);
            let copied = cx.read_from_clipboard().unwrap().text().unwrap();
            assert_eq!(copied, format!("mdlift activity\n{error}\n\nERROR {error}"));
            assert!(!copied.contains("test-secret"));
            window.click("close-activity", cx);
            assert!(!view.read(cx).show_activity);
            window.click("activity-toggle", cx);
            assert!(view.read(cx).show_activity);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn reopening_workspace_restores_recursive_scope_errors_and_pending_files(
        cx: &mut TestAppContext,
    ) {
        use mdlift_core::workspace::{self, State, Status};
        let root = tempfile::tempdir().unwrap();
        let output = root.path().join(".mdlift");
        fs::create_dir(&output).unwrap();
        fs::create_dir(root.path().join("sub")).unwrap();
        for source in ["good.pdf", "bad.pdf", "sub/remaining.pdf"] {
            fs::write(root.path().join(source), "input").unwrap();
        }
        fs::write(output.join("good.md"), "# Available").unwrap();
        let mut state = State::new(root.path().to_path_buf());
        state.recursive = true;
        state.record(
            std::path::Path::new("bad.pdf"),
            Status::Failed,
            Some("Firecrawl HTTP 429".into()),
        );
        state.record(
            std::path::Path::new("sub/remaining.pdf"),
            Status::Running,
            None,
        );
        workspace::save(&output, &state).unwrap();
        let (handle, view) = open(cx, root.path().to_path_buf(), "");
        cx.run_until_parked();
        cx.update(|cx| {
            let view = view.read(cx);
            assert!(view.recursive);
            assert!(view.show_results);
            assert!(view.show_activity);
            assert_eq!(view.available, 1);
            assert_eq!(view.pending.len(), 2);
            assert!(view.activity.iter().any(|line| line.contains("HTTP 429")));
            assert!(
                view.activity
                    .iter()
                    .any(|line| line.contains("INTERRUPTED"))
            );
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("pending-tab", cx);
            assert!(window.find(("pending-entry", 0_usize)).visible());
            assert_eq!(window.find("convert").disabled(), Some(true));
            window.click("force", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert_eq!(view.read(cx).pending.len(), 3));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("force", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert_eq!(view.read(cx).pending.len(), 2));
    }

    #[gpui_kit::test]
    fn workspace_recognizes_legacy_output_and_keeps_descenders_inside_labels(
        cx: &mut TestAppContext,
    ) {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join(".mdlift")).unwrap();
        fs::create_dir(root.path().join("target")).unwrap();
        fs::write(root.path().join("gypq.pdf"), "input").unwrap();
        fs::write(root.path().join(".mdlift/gypq.md"), "# Available").unwrap();
        let (handle, view) = open(cx, root.path().to_path_buf(), "");
        cx.run_until_parked();
        cx.update(|cx| {
            assert_eq!(view.read(cx).available, 1);
            assert!(view.read(cx).pending.is_empty());
            assert!(view.read(cx).show_results);
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let label = window.find(("generated-label", 0_usize)).bounds();
            assert!(label.size.height >= px(26.));
            assert!(label.bottom() <= window.find(("generated-entry", 0_usize)).bounds().bottom());
            window.click("workspace-tab", cx);
            assert!(
                window
                    .find(("workspace-label", 0_usize))
                    .bounds()
                    .size
                    .height
                    >= px(26.)
            );
        })
        .unwrap();
        assert!(
            !root.path().join(".mdlift/state.json").exists(),
            "Browsing must not mutate persistent state"
        );
    }

    #[gpui_kit::test]
    fn progress_disables_configuration_and_opens_first_success_after_failure(
        cx: &mut TestAppContext,
    ) {
        let root = tempfile::tempdir().unwrap();
        let output = root.path().join(".mdlift");
        fs::create_dir(&output).unwrap();
        let generated = output.join("good.md");
        fs::write(root.path().join("bad.pdf"), "input").unwrap();
        fs::write(root.path().join("good.pdf"), "input").unwrap();
        fs::write(&generated, "# Converted").unwrap();
        let (handle, view) = open(cx, root.path().to_path_buf(), "test-secret");
        cx.run_until_parked();
        cx.update(|cx| {
            view.update(cx, |view, cx| {
                view.busy = true;
                view.handle_event(
                    Event::Planned {
                        total: 2,
                        output: output.clone(),
                    },
                    cx,
                );
                view.handle_event(
                    Event::FileFinished {
                        input: root.path().join("bad.pdf"),
                        output: output.join("bad.md"),
                        error: Some("Invalid document".into()),
                    },
                    cx,
                );
                view.handle_event(
                    Event::FileFinished {
                        input: root.path().join("good.pdf"),
                        output: generated.clone(),
                        error: None,
                    },
                    cx,
                );
            })
        });
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("convert").disabled(), Some(true));
            assert_eq!(window.find("open-file").disabled(), Some(true));
            assert_eq!(window.find("recursive").disabled(), Some(true));
            let before = view.read(cx).recursive;
            window.click("recursive", cx);
            assert_eq!(view.read(cx).recursive, before);
            assert_eq!(view.read(cx).preview_path.as_ref(), Some(&generated));
            assert!(view.read(cx).markdown.contains("Converted"));
        })
        .unwrap();
        cx.update(|cx| {
            view.update(cx, |view, cx| {
                view.handle_event(
                    Event::Finished(Summary {
                        converted: 1,
                        failed: 1,
                    }),
                    cx,
                )
            })
        });
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(!window.find("convert").disabled().unwrap_or(false));
            assert!(!view.read(cx).busy);
            assert!(view.read(cx).status.contains("1 converted; 1 failed"));
            assert!(
                view.read(cx)
                    .result_paths
                    .values()
                    .any(|path| path == &generated)
            );
        })
        .unwrap();
    }
}
