use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
};

use gpui_kit::prelude::FluentBuilder;

use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Selectable,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        input::{Input, InputState},
        label::Label,
        list::ListItem,
        progress::Progress,
        text::{TextView, TextViewStyle},
        tree::{TreeItem, TreeState, tree},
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
    directory: PathBuf,
    output_root: PathBuf,
    entries: Vec<Entry>,
    results: Entity<TreeState>,
    result_paths: HashMap<SharedString, PathBuf>,
    show_results: bool,
    preview_path: Option<PathBuf>,
    markdown: SharedString,
    source: bool,
    recursive: bool,
    overwrite: bool,
    api_key: String,
    busy: bool,
    completed: usize,
    total: usize,
    opened_result: bool,
    status: String,
    activity: VecDeque<String>,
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
        let directory = if path.is_dir() {
            path.clone()
        } else {
            path.parent().unwrap().to_path_buf()
        };
        let output_root = output
            .clone()
            .unwrap_or_else(|| files::default_output(&path));
        let input = cx.new(|cx| {
            InputState::new(window, cx).default_value(path.to_string_lossy().to_string())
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
        let results = cx.new(|cx| TreeState::new(cx));
        let mut view = Self {
            input,
            output,
            directory,
            output_root,
            entries: vec![],
            results,
            result_paths: HashMap::new(),
            show_results: false,
            preview_path: None,
            markdown: "".into(),
            source: false,
            recursive,
            overwrite: false,
            api_key,
            busy: false,
            completed: 0,
            total: 0,
            opened_result: false,
            status: "Ready. Open a Markdown file or choose documents to convert.".into(),
            activity: VecDeque::new(),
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
        self.files_task = Some(cx.spawn(async move |view, cx| {
            let (workspace, results) = cx
                .background_executor()
                .spawn(async move {
                    (
                        files::list_directory(&directory),
                        files::markdown_tree(&output),
                    )
                })
                .await;
            let _ = view.update(cx, |view, cx| {
                match workspace {
                    Ok(entries) => view.entries = entries,
                    Err(error) => view.status = format!("{error:#}"),
                }
                match results {
                    Ok(entries) => {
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
                self.status = format!("Selected {}", path.display());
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
            overwrite: self.overwrite,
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
                    Some(error) => format!("FAILED {}: {error}", input.display()),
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
                self.status = error;
            }
        }
        cx.notify();
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(Label::new("mdlift").text_xl())
                            .child(
                                Label::new("Documents to Markdown")
                                    .text_color(cx.theme().muted_foreground),
                            ),
                    )
                    .child(
                        Button::new("convert")
                            .primary()
                            .label(if self.busy {
                                "Converting..."
                            } else {
                                "Convert"
                            })
                            .disabled(self.busy || self.api_key.trim().is_empty())
                            .on_click(cx.listener(|view, _, _, cx| view.convert(cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Label::new("Input").w_16())
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.input).disabled(self.busy)),
                    )
                    .child(
                        Button::new("load-input")
                            .label("Open")
                            .disabled(self.busy)
                            .on_click(cx.listener(|view, _, window, cx| {
                                let path = PathBuf::from(view.input.read(cx).value().as_str());
                                view.set_input(path, window, cx);
                            })),
                    )
                    .child(
                        Button::new("open-file")
                            .label("File...")
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|view, _, _, cx| view.choose_path(false, false, cx)),
                            ),
                    )
                    .child(
                        Button::new("open-folder")
                            .label("Folder...")
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|view, _, _, cx| view.choose_path(false, true, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Label::new("Output").w_16())
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.output).disabled(self.busy)),
                    )
                    .child(
                        Button::new("output-folder")
                            .label("Choose...")
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|view, _, _, cx| view.choose_path(true, true, cx)),
                            ),
                    )
                    .child(
                        Checkbox::new("recursive")
                            .label("Recursive")
                            .checked(self.recursive)
                            .disabled(self.busy)
                            .on_change(cx.listener(|view, value, _, cx| {
                                view.recursive = *value;
                                cx.notify();
                            })),
                    )
                    .child(
                        Checkbox::new("overwrite")
                            .label("Overwrite")
                            .checked(self.overwrite)
                            .disabled(self.busy)
                            .on_change(cx.listener(|view, value, _, cx| {
                                view.overwrite = *value;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut sidebar = div()
            .flex()
            .flex_col()
            .w(px(290.))
            .h_full()
            .min_h_0()
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .gap_2()
                    .p_3()
                    .child(
                        Button::new("workspace-tab")
                            .label("Workspace")
                            .selected(!self.show_results)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.show_results = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("results-tab")
                            .label("Generated")
                            .selected(self.show_results)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.show_results = true;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(Label::new(if self.show_results {
                        self.output_root.display().to_string()
                    } else {
                        self.directory.display().to_string()
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .px_3()
                    .pb_2()
                    .child(
                        Button::new("parent")
                            .label("Parent")
                            .disabled(
                                self.busy || self.show_results || self.directory.parent().is_none(),
                            )
                            .on_click(cx.listener(|view, _, window, cx| {
                                if let Some(parent) = view.directory.parent() {
                                    view.set_input(parent.to_path_buf(), window, cx);
                                }
                            })),
                    )
                    .child(
                        Button::new("refresh")
                            .label("Refresh")
                            .on_click(cx.listener(|view, _, _, cx| {
                                let output = view.output.read(cx).value();
                                view.output_root = if output.is_empty() {
                                    files::default_output(&PathBuf::from(
                                        view.input.read(cx).value().as_str(),
                                    ))
                                } else {
                                    output.as_str().into()
                                };
                                view.refresh(cx);
                            })),
                    ),
            );
        if self.show_results {
            let paths = self.result_paths.clone();
            let view = cx.entity().downgrade();
            sidebar = sidebar.child(div().flex_1().min_h_0().child(tree(
                &self.results,
                move |index, entry, selected, _, _| {
                    let path = paths.get(&entry.item().id).cloned();
                    let is_file = !entry.is_folder();
                    let view = view.clone();
                    ListItem::new(("generated-entry", index))
                        .selected(selected)
                        .pl(px(14.) * entry.depth() as f32 + px(8.))
                        .child(Label::new(format!(
                            "{} {}",
                            if entry.is_folder() {
                                if entry.is_expanded() { "▾" } else { "▸" }
                            } else {
                                "·"
                            },
                            entry.item().label
                        )))
                        .on_click(move |_, _, cx| {
                            if let Some(path) = path
                                .as_ref()
                                .filter(|path| is_file && files::is_markdown(path))
                            {
                                let _ = view.update(cx, |view, cx| view.preview(path.clone(), cx));
                            }
                        })
                },
            )));
            if self.result_paths.is_empty() {
                sidebar =
                    sidebar.child(div().p_3().child(Label::new("No generated Markdown yet.")));
            }
        } else {
            sidebar = sidebar.child(
                div()
                    .id("workspace-files")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .children(self.entries.iter().enumerate().map(|(index, entry)| {
                        let path = entry.path.clone();
                        div().mb_1().child(
                            Button::new(("entry", index))
                                .ghost()
                                .w_full()
                                .label(format!(
                                    "{} {}",
                                    if entry.directory { "Folder" } else { "File" },
                                    entry.path.file_name().unwrap_or_default().to_string_lossy()
                                ))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    view.set_input(path.clone(), window, cx)
                                })),
                        )
                    })),
            );
        }
        sidebar
    }

    fn preview_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self
            .preview_path
            .as_ref()
            .map(|path| {
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string()
            })
            .unwrap_or_else(|| "Markdown preview".into());
        let content = if self.preview_path.is_none() {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(Label::new("Your documents, in Markdown").text_xl())
                .child(
                    Label::new(
                        "Select a .md file to preview, or convert a document to get started.",
                    )
                    .text_color(cx.theme().muted_foreground),
                )
                .into_any_element()
        } else if self.source {
            div()
                .id("markdown-source")
                .size_full()
                .overflow_y_scroll()
                .p_5()
                .font_family("monospace")
                .text_sm()
                .child(self.markdown.clone())
                .into_any_element()
        } else {
            div()
                .size_full()
                .p_5()
                .child(
                    TextView::markdown("markdown-preview", self.markdown.clone())
                        .style(TextViewStyle::default().table_head(
                            StyleRefinement::default().text_color(cx.theme().foreground),
                        ))
                        .scrollable(true),
                )
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(Label::new(title))
                    .child(
                        Button::new("toggle-source")
                            .label(if self.source {
                                "Show preview"
                            } else {
                                "Show source"
                            })
                            .disabled(self.preview_path.is_none())
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.source = !view.source;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().child(content))
    }
}

impl Render for Desktop {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key_status = if self.api_key.trim().is_empty() {
            "API key not set. Set FIRECRAWL_API_KEY in the environment or .env to convert."
        } else {
            "Firecrawl API key is set"
        };
        let progress = if self.total == 0 {
            0.
        } else {
            100. * self.completed as f32 / self.total as f32
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.toolbar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .child(self.preview_panel(cx)),
            )
            .child(
                Progress::new("batch-progress")
                    .value(progress)
                    .loading(self.busy && self.total == 0),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_4()
                    .py_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(Label::new(self.status.clone()).text_sm())
                    .child(
                        Label::new(key_status)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
            .when(!self.activity.is_empty(), |view| {
                view.child(
                    div()
                        .id("activity")
                        .h(px(90.))
                        .overflow_y_scroll()
                        .px_4()
                        .py_2()
                        .text_xs()
                        .children(
                            self.activity
                                .iter()
                                .rev()
                                .map(|line| div().child(Label::new(line.clone()))),
                        ),
                )
            })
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
        cx.update(gpui_kit::init);
        cx.update(|cx| {
            gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx)
        });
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
    fn progress_disables_configuration_and_opens_first_success_after_failure(
        cx: &mut TestAppContext,
    ) {
        let root = tempfile::tempdir().unwrap();
        let output = root.path().join(".mdlift");
        fs::create_dir(&output).unwrap();
        let generated = output.join("good.md");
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
