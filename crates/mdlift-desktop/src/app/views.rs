use std::{path::PathBuf, rc::Rc};

use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Icon, IconName, Selectable, Sizable,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        input::Input,
        label::Label,
        list::ListItem,
        progress::Progress,
        resizable::{h_resizable, resizable_panel},
        text::{TextView, TextViewStyle},
        tooltip::Tooltip,
        tree::tree,
    },
    prelude::FluentBuilder,
    *,
};

use super::Desktop;
use crate::{files, theme};

impl Desktop {
    fn settings_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let key_status = if self.api_key.is_empty() {
            "No API key configured"
        } else {
            "API key configured for this session"
        };
        div()
            .absolute()
            .inset_0()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(rgb(theme::CANVAS))
                    .opacity(0.78),
            )
            .child(
                div()
                    .w(px(520.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_5()
                    .bg(rgb(theme::PANEL))
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded_lg()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0()
                                    .child(
                                        Label::new("Firecrawl")
                                            .text_size(px(20.))
                                            .font_weight(FontWeight::SEMIBOLD),
                                    )
                                    .child(
                                        Label::new("Markdown provider")
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground),
                                    ),
                            )
                            .child(
                                Button::new("settings-close")
                                    .ghost()
                                    .icon(IconName::Close)
                                    .tooltip("Close settings")
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.settings_open = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        Label::new("API key")
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.api_key_input)),
                            )
                            .child(
                                Button::new("save-api-key")
                                    .primary()
                                    .icon(IconName::Check)
                                    .label("Save")
                                    .on_click(cx.listener(|view, _, window, cx| {
                                        view.save_settings(window, cx)
                                    })),
                            ),
                    )
                    .child(
                        Label::new(key_status)
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .when(!self.settings_message.is_empty(), |panel| {
                        panel.child(
                            Label::new(self.settings_message.clone())
                                .text_sm()
                                .text_color(cx.theme().muted_foreground),
                        )
                    })
                    .child(
                        Label::new("The key is stored locally and hidden after saving.")
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py_2()
            .bg(rgb(theme::PANEL))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                window.start_window_move();
                            })
                            .child(
                                svg()
                                    .data(include_bytes!("../../assets/mdlift-glyph.svg"))
                                    .size(px(24.))
                                    .text_color(cx.theme().primary),
                            )
                            .child(
                                Label::new("mdlift")
                                    .text_size(px(18.))
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                Label::new("Document workspace")
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground),
                            ),
                    )
                    .child(div().flex_1().h(px(30.)).on_mouse_down(
                        MouseButton::Left,
                        |_, window, _| {
                            window.start_window_move();
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                Checkbox::new("recursive")
                                    .label("Recursive")
                                    .checked(self.recursive)
                                    .disabled(self.busy)
                                    .on_change(cx.listener(|view, value, _, cx| {
                                        view.recursive = *value;
                                        view.refresh(cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Checkbox::new("force")
                                    .label("Force")
                                    .checked(self.force)
                                    .disabled(self.busy)
                                    .on_change(cx.listener(|view, value, _, cx| {
                                        view.force = *value;
                                        view.refresh(cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("convert")
                                    .primary()
                                    .icon(IconName::Play)
                                    .label(if self.busy {
                                        "Converting..."
                                    } else if self.force {
                                        "Reconvert"
                                    } else {
                                        "Convert pending"
                                    })
                                    .disabled(
                                        self.busy
                                            || self.api_key.trim().is_empty()
                                            || self.pending.is_empty(),
                                    )
                                    .on_click(cx.listener(|view, _, _, cx| view.convert(cx))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .pl_2()
                            .border_l_1()
                            .border_color(cx.theme().border)
                            .child(
                                Button::new("minimize-window")
                                    .small()
                                    .ghost()
                                    .icon(IconName::Minus)
                                    .tooltip("Minimize window")
                                    .on_click(cx.listener(|_, _, window, _| {
                                        window.minimize_window();
                                    })),
                            )
                            .child(
                                Button::new("maximize-window")
                                    .small()
                                    .ghost()
                                    .icon(IconName::Maximize)
                                    .tooltip("Maximize or restore window")
                                    .on_click(cx.listener(|_, _, window, _| {
                                        window.zoom_window();
                                    })),
                            )
                            .child(
                                Button::new("close-window")
                                    .small()
                                    .ghost()
                                    .icon(IconName::Close)
                                    .tooltip("Close window")
                                    .on_click(cx.listener(|_, _, window, _| {
                                        window.remove_window();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Label::new("Input")
                            .w(px(64.))
                            .flex_shrink_0()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.input).disabled(self.busy)),
                    )
                    .child(
                        Button::new("load-input")
                            .ghost()
                            .icon(IconName::ArrowRight)
                            .tooltip("Open the input path")
                            .disabled(self.busy)
                            .on_click(cx.listener(|view, _, window, cx| {
                                let path = PathBuf::from(view.input.read(cx).value().as_str());
                                view.set_input(path, window, cx);
                            })),
                    )
                    .child(
                        Button::new("open-file")
                            .icon(IconName::File)
                            .label("File")
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|view, _, _, cx| view.choose_path(false, false, cx)),
                            ),
                    )
                    .child(
                        Button::new("open-folder")
                            .icon(IconName::Folder)
                            .label("Folder")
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
                    .child(
                        Label::new("Output")
                            .w(px(64.))
                            .flex_shrink_0()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.output).disabled(self.busy)),
                    )
                    .child(
                        Button::new("output-folder")
                            .icon(IconName::FolderOpen)
                            .label("Choose")
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(|view, _, _, cx| view.choose_path(true, true, cx)),
                            ),
                    ),
            )
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let root = if self.show_results {
            &self.output_root
        } else {
            &self.directory
        };
        let full_path = root.display().to_string();
        let tooltip = full_path.clone();
        let mut sidebar = div()
            .flex()
            .flex_col()
            .w_full()
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .min_w_0()
            .rounded_lg()
            .border_1()
            .border_color(rgb(theme::CARD_BORDER))
            .bg(rgb(theme::PANEL))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .p_2()
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                Button::new("workspace-tab")
                                    .ghost()
                                    .label("Workspace")
                                    .selected(!self.show_results && !self.show_pending)
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.show_results = false;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("results-tab")
                                    .ghost()
                                    .label("Generated")
                                    .selected(self.show_results && !self.show_pending)
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.show_results = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        Button::new("refresh")
                            .small()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .tooltip("Refresh files")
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
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .pb_2()
                    .min_w_0()
                    .child(
                        Button::new("parent")
                            .small()
                            .ghost()
                            .icon(IconName::ArrowUp)
                            .tooltip("Parent directory")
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
                        div()
                            .id("browser-root")
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .tooltip(move |window, cx| {
                                Tooltip::new(tooltip.clone()).build(window, cx)
                            })
                            .child(
                                Label::new(full_path)
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate(),
                            ),
                    ),
            )
            .child(div().h(px(1.)).flex_shrink_0().bg(cx.theme().border));
        sidebar = sidebar.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_3()
                .py_2()
                .child(
                    Label::new(format!("{} available", self.available))
                        .text_sm()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    Button::new("pending-tab")
                        .small()
                        .ghost()
                        .icon(IconName::CircleAlert)
                        .label(format!(
                            "{} {}",
                            self.pending.len(),
                            if self.force { "selected" } else { "pending" }
                        ))
                        .selected(self.show_pending)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.show_pending = !view.show_pending;
                            cx.notify();
                        })),
                ),
        );
        if self.show_pending {
            sidebar = sidebar.child(
                div()
                    .id("pending-files")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .children(self.pending.iter().enumerate().map(|(index, job)| {
                        let path = job
                            .output
                            .strip_prefix(&self.output_root)
                            .unwrap_or(&job.output)
                            .display()
                            .to_string();
                        let detail = format!("{} -> {}", job.input.display(), job.output.display());
                        ListItem::new(("pending-entry", index))
                            .h(px(theme::ROW_HEIGHT))
                            .w_full()
                            .min_w_0()
                            .overflow_hidden()
                            .tooltip(move |window, cx| {
                                Tooltip::new(detail.clone()).build(window, cx)
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .w_full()
                                    .min_w_0()
                                    .child(
                                        Icon::new(IconName::FileText)
                                            .size(px(18.))
                                            .flex_shrink_0()
                                            .text_color(cx.theme().muted_foreground),
                                    )
                                    .child(
                                        Label::new(path)
                                            .id(("pending-label", index))
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_sm(),
                                    ),
                            )
                    })),
            );
        } else if self.show_results {
            let paths = self.result_paths.clone();
            let view = cx.entity().downgrade();
            sidebar = sidebar.child(div().flex_1().min_h_0().min_w_0().p_1().child(tree(
                &self.results,
                move |index, entry, selected, _, _| {
                    let path = paths.get(&entry.item().id).cloned();
                    let is_file = !entry.is_folder();
                    let view = view.clone();
                    let full_path = path
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| entry.item().label.to_string());
                    let chevron = if entry.is_expanded() {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    };
                    let icon = if is_file {
                        IconName::FileText
                    } else if entry.is_expanded() {
                        IconName::FolderOpen
                    } else {
                        IconName::Folder
                    };
                    ListItem::new(("generated-entry", index))
                        .selected(selected)
                        .w_full()
                        .min_w_0()
                        .h(px(theme::ROW_HEIGHT))
                        .py_0()
                        .pr_2()
                        .pl(px(14.) * entry.depth() as f32 + px(4.))
                        .rounded_md()
                        .overflow_hidden()
                        .tooltip(move |window, cx| {
                            Tooltip::new(full_path.clone()).build(window, cx)
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .w_full()
                                .min_w_0()
                                .child(div().w(px(12.)).flex_shrink_0().when(!is_file, |row| {
                                    row.child(Icon::new(chevron).size(px(14.)))
                                }))
                                .child(Icon::new(icon).size(px(18.)).flex_shrink_0().text_color(
                                    if is_file {
                                        rgb(theme::MUTED)
                                    } else {
                                        rgb(theme::BLUE)
                                    },
                                ))
                                .child(
                                    Label::new(entry.item().label.clone())
                                        .id(("generated-label", index))
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(16.))
                                        .line_height(px(26.))
                                        .h(px(26.)),
                                ),
                        )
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
                sidebar = sidebar.child(
                    div()
                        .p_3()
                        .text_color(cx.theme().muted_foreground)
                        .child(Label::new("No Markdown generated yet.").text_sm()),
                );
            }
        } else {
            sidebar = sidebar.child(
                div()
                    .id("workspace-files")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_y_scroll()
                    .p_1()
                    .children(self.entries.iter().enumerate().map(|(index, entry)| {
                        let path = entry.path.clone();
                        let full_path = path.display().to_string();
                        let icon = if entry.directory {
                            IconName::Folder
                        } else if files::is_markdown(&path) {
                            IconName::FileText
                        } else {
                            IconName::File
                        };
                        ListItem::new(("entry", index))
                            .disabled(self.busy)
                            .selected(
                                self.input.read(cx).value().as_str()
                                    == path.to_string_lossy().as_ref(),
                            )
                            .w_full()
                            .min_w_0()
                            .h(px(theme::ROW_HEIGHT))
                            .py_0()
                            .px_2()
                            .rounded_md()
                            .overflow_hidden()
                            .tooltip(move |window, cx| {
                                Tooltip::new(full_path.clone()).build(window, cx)
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .w_full()
                                    .min_w_0()
                                    .child(
                                        Icon::new(icon).size(px(18.)).flex_shrink_0().text_color(
                                            if entry.directory {
                                                rgb(theme::BLUE)
                                            } else {
                                                rgb(theme::MUTED)
                                            },
                                        ),
                                    )
                                    .child(
                                        Label::new(
                                            entry
                                                .path
                                                .file_name()
                                                .unwrap_or_default()
                                                .to_string_lossy()
                                                .to_string(),
                                        )
                                        .id(("workspace-label", index))
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(16.))
                                        .line_height(px(26.))
                                        .h(px(26.)),
                                    ),
                            )
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.set_input(path.clone(), window, cx)
                            }))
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
        let full_path = self
            .preview_path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "Open a Markdown file".into());
        let content = if self.preview_path.is_none() {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    Icon::new(IconName::FileText)
                        .size(px(32.))
                        .text_color(cx.theme().muted_foreground),
                )
                .child(Label::new("A quieter place for your documents").text_size(px(18.)))
                .child(
                    Label::new("Open a Markdown file or convert documents to get started.")
                        .text_sm()
                        .text_color(cx.theme().muted_foreground),
                )
                .into_any_element()
        } else if self.source {
            div()
                .id("markdown-source")
                .size_full()
                .overflow_y_scroll()
                .p_5()
                .font_family(cx.theme().mono_font_family.clone())
                .text_sm()
                .child(self.markdown.clone())
                .into_any_element()
        } else {
            div()
                .size_full()
                .child(
                    TextView::markdown("markdown-preview", self.markdown.clone())
                        .size_full()
                        .px_5()
                        .py_4()
                        .text_size(px(17.))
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
            .rounded_lg()
            .border_1()
            .border_color(rgb(theme::CARD_BORDER))
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .justify_between()
                    .px_3()
                    .h(px(48.))
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .id("preview-title")
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .min_w_0()
                            .tooltip(move |window, cx| {
                                Tooltip::new(full_path.clone()).build(window, cx)
                            })
                            .child(
                                Icon::new(IconName::FileText)
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(Label::new(title).flex_1().min_w_0().truncate().text_sm()),
                    )
                    .child(
                        Button::new("toggle-source")
                            .ghost()
                            .icon(if self.source {
                                IconName::Eye
                            } else {
                                IconName::SquareTerminal
                            })
                            .label(if self.source { "Preview" } else { "Source" })
                            .disabled(self.preview_path.is_none())
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.source = !view.source;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().min_w_0().child(content))
    }

    fn activity_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let escaped = self
            .diagnostics()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        div()
            .id("activity-panel")
            .h(px(200.))
            .flex_shrink_0()
            .mx_2()
            .mb_2()
            .rounded_lg()
            .border_1()
            .border_color(rgb(theme::CARD_BORDER))
            .bg(rgb(theme::PANEL))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .h(px(30.))
                    .child(
                        Label::new("ACTIVITY")
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        Button::new("close-activity")
                            .small()
                            .ghost()
                            .icon(IconName::ChevronDown)
                            .tooltip("Hide activity")
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.show_activity = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .h(px(155.))
                    .px_3()
                    .pb_2()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_sm()
                    .child(
                        TextView::html("activity-log", format!("<pre>{escaped}</pre>"))
                            .selectable(true)
                            .scrollable(true),
                    ),
            )
    }
}

impl Render for Desktop {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.status.clone();
        let firecrawl_configured = !self.api_key.trim().is_empty();
        let provider_status = if firecrawl_configured {
            "Firecrawl is configured"
        } else {
            "Firecrawl is not configured"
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
            .bg(rgb(theme::CANVAS))
            .text_color(cx.theme().foreground)
            .child(self.toolbar(cx))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(
                        div().flex().flex_1().min_h_0().min_w_0().p_3().child(
                            h_resizable("workspace-panels")
                                .with_handle_appearance(Rc::new(|_, _, _| {
                                    Some(div().into_any_element())
                                }))
                                .child(
                                    resizable_panel()
                                        .size(px(360.))
                                        .size_range(px(280.)..px(600.))
                                        .fixed()
                                        .pr(px(4.))
                                        .child(self.sidebar(cx)),
                                )
                                .child(
                                    resizable_panel()
                                        .size_range(px(360.)..px(3000.))
                                        .pl(px(4.))
                                        .child(self.preview_panel(cx)),
                                ),
                        ),
                    )
                    .when(self.settings_open, |area| {
                        area.child(self.settings_panel(cx))
                    }),
            )
            .when(self.show_activity, |view| {
                view.child(self.activity_panel(cx))
            })
            .when(self.busy, |view| {
                view.child(
                    Progress::new("batch-progress")
                        .h(px(2.))
                        .value(progress)
                        .loading(self.total == 0),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(40.))
                    .flex_shrink_0()
                    .px_3()
                    .bg(rgb(theme::PANEL))
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        Icon::new(IconName::Info)
                            .size(px(16.))
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .id("status-message")
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .tooltip(move |window, cx| {
                                Tooltip::new(status.clone()).build(window, cx)
                            })
                            .child(Label::new(self.status.clone()).text_sm().truncate()),
                    )
                    .child(
                        Button::new("provider-status-settings")
                            .small()
                            .ghost()
                            .icon(
                                Icon::default()
                                    .data(
                                        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="currentColor"/></svg>"#,
                                    )
                                    .text_color(rgb(if firecrawl_configured {
                                        theme::SUCCESS
                                    } else {
                                        theme::ERROR
                                    })),
                            )
                            .label("Status")
                            .tooltip(provider_status)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.settings_open = true;
                                view.settings_message.clear();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("activity-toggle")
                            .small()
                            .ghost()
                            .icon(IconName::PanelBottom)
                            .label(format!("Activity ({})", self.activity.len()))
                            .selected(self.show_activity)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.show_activity = !view.show_activity;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("copy-log")
                            .small()
                            .ghost()
                            .icon(IconName::Copy)
                            .label("Copy log")
                            .tooltip("Copy status and activity as plain text")
                            .on_click(cx.listener(|view, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(view.diagnostics()))
                            })),
                    )
                    .child(
                        Button::new("settings-toggle")
                            .small()
                            .ghost()
                            .icon(IconName::Settings)
                            .label("Settings")
                            .selected(self.settings_open)
                            .tooltip("Configure conversion providers")
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.settings_open = !view.settings_open;
                                view.settings_message.clear();
                                cx.notify();
                            })),
                    ),
            )
    }
}
