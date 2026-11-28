use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    layout::{Constraint, Layout},
    style::{Color, Style},
    widgets::{Block, List, ListItem, ListState, Paragraph},
};

pub struct Selection {
    pub path: PathBuf,
    pub recursive: bool,
}

struct Browser {
    directory: PathBuf,
    entries: Vec<PathBuf>,
    state: ListState,
    recursive: bool,
    message: String,
}

impl Browser {
    fn new(path: Option<PathBuf>, recursive: bool) -> Result<Self> {
        let path = path
            .unwrap_or(std::env::current_dir()?)
            .canonicalize()
            .context("Input not found")?;
        let directory = if path.is_dir() {
            path.clone()
        } else {
            path.parent()
                .context("Input has no parent directory")?
                .to_path_buf()
        };
        let mut browser = Self {
            directory,
            entries: vec![],
            state: ListState::default(),
            recursive,
            message: String::new(),
        };
        browser.reload()?;
        if path.is_file() {
            browser
                .state
                .select(browser.entries.iter().position(|entry| entry == &path));
        }
        Ok(browser)
    }

    fn reload(&mut self) -> Result<()> {
        self.entries = fs::read_dir(&self.directory)?
            .map(|entry| {
                let entry = entry?;
                Ok((entry.path(), entry.file_type()?))
            })
            .collect::<std::io::Result<Vec<_>>>()?
            .into_iter()
            .filter(|(path, kind)| {
                !kind.is_symlink()
                    && (kind.is_file() || kind.is_dir())
                    && !path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .starts_with('.')
            })
            .map(|(path, _)| path)
            .collect();
        self.entries
            .sort_by_key(|path| (!path.is_dir(), path.clone()));
        self.state.select(if self.entries.is_empty() {
            None
        } else {
            Some(0)
        });
        Ok(())
    }

    fn navigate(&mut self, directory: PathBuf) {
        let previous = std::mem::replace(&mut self.directory, directory);
        if let Err(error) = self.reload() {
            self.directory = previous;
            self.message = format!("Failed to open directory: {error}");
        } else {
            self.message.clear();
        }
    }

    fn selected(&self) -> Option<&PathBuf> {
        self.state
            .selected()
            .and_then(|index| self.entries.get(index))
    }
}

pub fn browse(
    path: Option<PathBuf>,
    recursive: bool,
    output: Option<&Path>,
    key_available: bool,
) -> Result<Option<Selection>> {
    let mut browser = Browser::new(path, recursive)?;
    let mut terminal = ratatui::try_init()?;
    let result = (|| -> Result<Option<Selection>> {
        loop {
            terminal.draw(|frame| {
                let areas = Layout::vertical([Constraint::Length(5), Constraint::Min(1), Constraint::Length(4)]).split(frame.area());
                let key = if key_available { "set" } else { "NOT SET - configure FIRECRAWL_API_KEY in the environment or .env" };
                let output = output.map(|p| p.display().to_string()).unwrap_or_else(|| ".mdlift inside the chosen directory".into());
                frame.render_widget(Paragraph::new(format!("{}\nAPI key: {key}\nOutput: {output} | Recursive: {}", browser.directory.display(), browser.recursive)).block(Block::bordered().title("mdlift")), areas[0]);
                let items: Vec<_> = browser.entries.iter().map(|path| ListItem::new(format!("{} {}", if path.is_dir() { "[dir]" } else { "[file]" }, path.file_name().unwrap_or_default().to_string_lossy()))).collect();
                frame.render_stateful_widget(List::new(items).block(Block::bordered().title("Files and directories")).highlight_style(Style::default().bg(Color::Blue)).highlight_symbol("> "), areas[1], &mut browser.state);
                frame.render_widget(Paragraph::new(format!("Up/Down select | Enter open directory/convert file | Left/Backspace go back\nc convert current directory | r toggle recursion | q/Esc quit\n{}", browser.message)), areas[2]);
            })?;
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Ok(None);
                }
                KeyCode::Up => {
                    if let Some(index) = browser.state.selected() {
                        browser.state.select(Some(index.saturating_sub(1)));
                    }
                }
                KeyCode::Down => {
                    if let Some(index) = browser.state.selected() {
                        browser.state.select(Some(
                            (index + 1).min(browser.entries.len().saturating_sub(1)),
                        ));
                    }
                }
                KeyCode::Left | KeyCode::Backspace => {
                    if let Some(parent) = browser.directory.parent() {
                        browser.navigate(parent.to_path_buf());
                    }
                }
                KeyCode::Char('r') => browser.recursive = !browser.recursive,
                KeyCode::Enter | KeyCode::Right => {
                    if let Some(path) = browser.selected().cloned() {
                        if path.is_dir() {
                            browser.navigate(path);
                        } else if key.code == KeyCode::Enter {
                            if key_available {
                                return Ok(Some(Selection {
                                    path,
                                    recursive: browser.recursive,
                                }));
                            }
                            browser.message = "Set FIRECRAWL_API_KEY before converting.".into();
                        }
                    }
                }
                KeyCode::Char('c') => {
                    if key_available {
                        return Ok(Some(Selection {
                            path: browser.directory.clone(),
                            recursive: browser.recursive,
                        }));
                    }
                    browser.message = "Set FIRECRAWL_API_KEY before converting.".into();
                }
                _ => (),
            }
        }
    })();
    ratatui::restore();
    ensure!(
        !crossterm::terminal::is_raw_mode_enabled()?,
        "Failed to restore terminal"
    );
    result
}
