//! Interactive `ratatui` live-preview TUI configurator (`omniline edit`).
//!
//! 3-Pane ASCII Wireframe:
//! ```text
//! ┌─ Live Preview [CLI: agy | Width: 100 | Theme: catppuccin | Style: plain | NF: off] ───┐
//! │ Gemini 3.8 Flash (High) | auto · sandbox | ⎇ feat/v1 ↑2 ↓1 | (+42,-7) | ↓412k ↑18k    │
//! │ G 5h 27% ↻4h01m | G wk 11% ↻4d23h | 3P 5h 6% ↻4h41m | Context: [██████░░░░] 38%       │
//! │ omniline › worktree: wt-v1                                                            │
//! ├─ Lines & Widgets ──────────────────────┬─ Inspector (Theme / Style / Widget / Preset) ┤
//! │ > Line 1                               │ Theme  : < catppuccin >   (t)                │
//! │     [1] model                          │ Style  : < plain >        (y)                │
//! │     [2] mode                           │ NerdFt : [ ] off          (n)                │
//! │     [3] git_branch                     │ Preset : < default >      (p)                │
//! │   Line 2                               │ CLI    : < agy >          (c)                │
//! │     [1] quota                          │ Width  : < 100 >          (-/+)              │
//! │     [2] context_bar                    │                                              │
//! │   Line 3                               │ Selected widget: model                       │
//! │     [1] repo                           │   enabled: yes  (Space toggles)              │
//! └────────────────────────────────────────┴──────────────────────────────────────────────┘
//!  [s] Save [q] Quit [p] Preset [c] CLI [-+] Width
//!  [↑↓] Select [a] Add [d] Delete [KJ] Move [tyn] Look
//!  [saved] Ready
//! ```

use std::collections::BTreeSet;
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph};
use ratatui::{Frame, Terminal};
use toml_edit::{Array, DocumentMut, Item, Table, value};

use crate::config::{
    Config, LayoutStyle, load_config, resolve_config_path, write_file_preserving_target,
};
use crate::env::RuntimeEnv;
use crate::model::CliKind;
use crate::presets::BUILTIN_PRESETS;
use crate::preview::{ALL_CLIS, render_preview_for_cli};
use crate::theme::ThemeName;
use crate::time_util::system_time_to_unix;

mod draw;

const AVAILABLE_WIDGETS: [&str; 14] = crate::widgets::BUILTIN_WIDGETS;

pub struct EditorApp {
    pub config: Config,
    pub config_path: PathBuf,
    raw_doc: DocumentMut,
    toggled_widgets: BTreeSet<String>,
    preset_applied: bool,
    pub selected_line: usize,
    pub selected_widget: usize,
    pub preview_cli: CliKind,
    pub preview_width: u16,
    auto_preview_width: bool,
    pub preview_scroll_x: u16,
    pub preview_scroll_y: u16,
    pub preset_idx: usize,
    pub dirty: bool,
    pub status_message: String,
    pub add_picker: Option<usize>,
    pub should_quit: bool,
}

impl EditorApp {
    pub fn load(explicit_config: Option<&Path>, env: &dyn RuntimeEnv) -> Result<Self, String> {
        let config_path = resolve_config_path(explicit_config, env)?;
        let config = load_config(explicit_config, env)?;
        let raw_doc = if config_path.exists() {
            let raw = std::fs::read_to_string(&config_path)
                .map_err(|err| format!("failed to read {}: {err}", config_path.display()))?;
            raw.parse::<DocumentMut>()
                .map_err(|err| format!("failed to parse TOML {}: {err}", config_path.display()))?
        } else {
            "# omniline configuration\n"
                .parse::<DocumentMut>()
                .unwrap_or_default()
        };
        let mut app = Self {
            config,
            config_path,
            raw_doc,
            toggled_widgets: BTreeSet::new(),
            preset_applied: false,
            selected_line: 0,
            selected_widget: 0,
            preview_cli: CliKind::Agy,
            preview_width: 100,
            auto_preview_width: true,
            preview_scroll_x: 0,
            preview_scroll_y: 0,
            preset_idx: 0,
            dirty: false,
            status_message: "Ready".to_string(),
            add_picker: None,
            should_quit: false,
        };
        app.normalize_selection();
        Ok(app)
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('s') {
            self.save();
            return;
        }

        if let Some(picker_idx) = self.add_picker {
            self.handle_picker_key(key, picker_idx);
            return;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                self.should_quit = true;
            }
            KeyCode::Char('s') => {
                self.save();
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.move_selection_down();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.move_selection_up();
            }
            KeyCode::Right | KeyCode::Char('l') => {
                self.preview_scroll_x = self.preview_scroll_x.saturating_add(4);
            }
            KeyCode::Left | KeyCode::Char('h') => {
                self.preview_scroll_x = self.preview_scroll_x.saturating_sub(4);
            }
            KeyCode::PageDown => {
                self.preview_scroll_y = self.preview_scroll_y.saturating_add(1);
            }
            KeyCode::PageUp => {
                self.preview_scroll_y = self.preview_scroll_y.saturating_sub(1);
            }
            KeyCode::Char('J') => {
                self.reorder_selected(1);
            }
            KeyCode::Char('K') => {
                self.reorder_selected(-1);
            }
            KeyCode::Char('a') => {
                self.add_picker = Some(0);
                self.status_message = "Pick widget to add (Enter=add, Esc=cancel)".to_string();
            }
            KeyCode::Char('d') | KeyCode::Delete => {
                self.delete_selected();
            }
            KeyCode::Char('L') => {
                self.config.lines.push(Vec::new());
                self.selected_line = self.config.lines.len() - 1;
                self.selected_widget = 0;
                self.dirty = true;
                self.status_message = format!("Added Line {}", self.selected_line + 1);
            }
            KeyCode::Char(' ') => {
                self.toggle_selected_widget_enabled();
            }
            KeyCode::Char('c') => {
                let idx = ALL_CLIS
                    .iter()
                    .position(|&c| c == self.preview_cli)
                    .unwrap_or(0);
                self.preview_cli = ALL_CLIS[(idx + 1) % ALL_CLIS.len()];
                self.preview_scroll_x = 0;
                self.preview_scroll_y = 0;
                self.status_message = format!("Preview CLI: {}", self.preview_cli);
            }
            KeyCode::Char('-') | KeyCode::Char('[') => {
                self.set_preview_width(self.preview_width.saturating_sub(10));
            }
            KeyCode::Char('+') | KeyCode::Char('=') | KeyCode::Char(']') => {
                self.set_preview_width(self.preview_width.saturating_add(10));
            }
            KeyCode::Char('0') => {
                self.auto_preview_width = true;
                self.preview_scroll_x = 0;
                self.status_message = "Preview matches the pane".to_string();
            }
            KeyCode::Char('t') => {
                let idx = ThemeName::ALL
                    .iter()
                    .position(|&t| t == self.config.theme)
                    .unwrap_or(0);
                self.config.theme = ThemeName::ALL[(idx + 1) % ThemeName::ALL.len()];
                self.dirty = true;
                self.status_message = format!("Theme: {}", self.config.theme.as_str());
            }
            KeyCode::Char('y') => {
                self.config.style = match self.config.style {
                    LayoutStyle::Plain => LayoutStyle::Powerline,
                    LayoutStyle::Powerline => LayoutStyle::Pills,
                    LayoutStyle::Pills => LayoutStyle::Plain,
                };
                self.dirty = true;
                self.status_message = format!("Style: {}", self.config.style.as_str());
            }
            KeyCode::Char('n') => {
                self.config.nerd_fonts = !self.config.nerd_fonts;
                self.dirty = true;
                self.status_message = format!(
                    "Nerd Fonts: {}",
                    if self.config.nerd_fonts { "on" } else { "off" }
                );
            }
            KeyCode::Char('p') => {
                self.preset_idx = (self.preset_idx + 1) % BUILTIN_PRESETS.len();
                let preset = BUILTIN_PRESETS[self.preset_idx];
                if let Ok(mut new_cfg) = toml::from_str::<Config>(preset.toml) {
                    new_cfg.color_depth = self.config.color_depth;
                    new_cfg.widgets = self.config.widgets.clone();
                    new_cfg.custom = self.config.custom.clone();
                    new_cfg.overrides = self.config.overrides.clone();
                    self.config = new_cfg;
                    self.preset_applied = true;
                    self.selected_line = 0;
                    self.selected_widget = 0;
                    self.normalize_selection();
                    self.dirty = true;
                    self.status_message = format!("Preset: {}", preset.name);
                }
            }
            _ => {}
        }
    }

    fn set_preview_width(&mut self, width: u16) {
        self.auto_preview_width = false;
        self.preview_width = width.clamp(30, 200);
        self.preview_scroll_x = 0;
        self.status_message = format!("Preview width: {}", self.preview_width);
    }

    fn handle_picker_key(&mut self, key: KeyEvent, picker_idx: usize) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.add_picker = None;
                self.status_message = "Add cancelled".to_string();
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.add_picker = Some((picker_idx + 1) % AVAILABLE_WIDGETS.len());
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.add_picker = Some(
                    picker_idx
                        .checked_sub(1)
                        .unwrap_or(AVAILABLE_WIDGETS.len() - 1),
                );
            }
            KeyCode::Enter => {
                let widget_name = AVAILABLE_WIDGETS[picker_idx].to_string();
                if self.config.lines.is_empty() {
                    self.config.lines.push(Vec::new());
                    self.selected_line = 0;
                }
                let line = &mut self.config.lines[self.selected_line];
                line.push(widget_name.clone());
                self.selected_widget = line.len() - 1;
                self.add_picker = None;
                self.dirty = true;
                self.status_message =
                    format!("Added '{widget_name}' to Line {}", self.selected_line + 1);
            }
            _ => {}
        }
    }

    fn normalize_selection(&mut self) {
        if self.config.lines.is_empty() {
            self.selected_line = 0;
            self.selected_widget = 0;
            return;
        }
        if self.selected_line >= self.config.lines.len() {
            self.selected_line = self.config.lines.len() - 1;
        }
        let len = self.config.lines[self.selected_line].len();
        if len == 0 {
            self.selected_widget = 0;
        } else if self.selected_widget >= len {
            self.selected_widget = len - 1;
        }
    }

    fn selected_widget_name(&self) -> Option<&str> {
        self.config
            .lines
            .get(self.selected_line)
            .and_then(|line| line.get(self.selected_widget))
            .map(String::as_str)
    }

    fn move_selection_down(&mut self) {
        if self.config.lines.is_empty() {
            return;
        }
        let cur_len = self.config.lines[self.selected_line].len();
        if self.selected_widget + 1 < cur_len {
            self.selected_widget += 1;
        } else if self.selected_line + 1 < self.config.lines.len() {
            self.selected_line += 1;
            self.selected_widget = 0;
        }
    }

    fn move_selection_up(&mut self) {
        if self.config.lines.is_empty() {
            return;
        }
        if self.selected_widget > 0 {
            self.selected_widget -= 1;
        } else if self.selected_line > 0 {
            self.selected_line -= 1;
            let prev_len = self.config.lines[self.selected_line].len();
            self.selected_widget = prev_len.saturating_sub(1);
        }
    }

    fn reorder_selected(&mut self, delta: isize) {
        let Some(line) = self.config.lines.get_mut(self.selected_line) else {
            return;
        };
        if line.is_empty() || self.selected_widget >= line.len() {
            return;
        }
        let target = if delta < 0 {
            if self.selected_widget == 0 {
                return;
            }
            self.selected_widget - 1
        } else {
            if self.selected_widget + 1 >= line.len() {
                return;
            }
            self.selected_widget + 1
        };
        line.swap(self.selected_widget, target);
        self.selected_widget = target;
        self.dirty = true;
        self.status_message = "Reordered widget".to_string();
    }

    fn delete_selected(&mut self) {
        let Some(line) = self.config.lines.get_mut(self.selected_line) else {
            return;
        };
        if self.selected_widget < line.len() {
            let removed = line.remove(self.selected_widget);
            self.dirty = true;
            self.status_message = format!("Removed '{removed}'");
            if line.is_empty() && self.config.lines.len() > 1 {
                self.config.lines.remove(self.selected_line);
            }
            self.normalize_selection();
        }
    }

    fn toggle_selected_widget_enabled(&mut self) {
        let Some(name) = self.selected_widget_name().map(ToOwned::to_owned) else {
            return;
        };
        let slot = match name.as_str() {
            "model" => &mut self.config.widgets.model.disabled,
            "context_bar" => &mut self.config.widgets.context_bar.disabled,
            "tokens" => &mut self.config.widgets.tokens.disabled,
            "quota" => &mut self.config.widgets.quota.disabled,
            "cost" => &mut self.config.widgets.cost.disabled,
            "session_clock" => &mut self.config.widgets.session_clock.disabled,
            "cli" => &mut self.config.widgets.cli.disabled,
            "git_branch" => &mut self.config.widgets.git_branch.disabled,
            "git_diff" => &mut self.config.widgets.git_diff.disabled,
            "repo" => &mut self.config.widgets.repo.disabled,
            "worktree" => &mut self.config.widgets.worktree.disabled,
            "cwd" => &mut self.config.widgets.cwd.disabled,
            "agent_state" => &mut self.config.widgets.agent_state.disabled,
            "mode" => &mut self.config.widgets.mode.disabled,
            other => {
                let custom_key = other.strip_prefix("custom.").unwrap_or(other);
                if let Some(c) = self.config.custom.get_mut(custom_key) {
                    c.disabled = !c.disabled;
                    self.toggled_widgets.insert(format!("custom.{custom_key}"));
                    self.dirty = true;
                    self.status_message = format!("Toggled custom.{custom_key}");
                }
                return;
            }
        };
        *slot = !*slot;
        self.toggled_widgets.insert(name.clone());
        self.dirty = true;
        self.status_message = format!("{}: {}", name, if *slot { "disabled" } else { "enabled" });
    }

    fn is_widget_disabled_in(cfg: &Config, name: &str) -> bool {
        match name {
            "model" => cfg.widgets.model.disabled,
            "context_bar" => cfg.widgets.context_bar.disabled,
            "tokens" => cfg.widgets.tokens.disabled,
            "quota" => cfg.widgets.quota.disabled,
            "cost" => cfg.widgets.cost.disabled,
            "session_clock" => cfg.widgets.session_clock.disabled,
            "cli" => cfg.widgets.cli.disabled,
            "git_branch" => cfg.widgets.git_branch.disabled,
            "git_diff" => cfg.widgets.git_diff.disabled,
            "repo" => cfg.widgets.repo.disabled,
            "worktree" => cfg.widgets.worktree.disabled,
            "cwd" => cfg.widgets.cwd.disabled,
            "agent_state" => cfg.widgets.agent_state.disabled,
            "mode" => cfg.widgets.mode.disabled,
            other => {
                let custom_key = other.strip_prefix("custom.").unwrap_or(other);
                cfg.custom.get(custom_key).is_some_and(|c| c.disabled)
            }
        }
    }

    fn active_override_note(&self) -> Option<String> {
        let resolved = self.config.resolve_for_cli(Some(self.preview_cli)).ok()?;
        let mut masked = Vec::new();
        if resolved.theme != self.config.theme {
            masked.push("theme".to_string());
        }
        if resolved.style != self.config.style {
            masked.push("style".to_string());
        }
        if resolved.nerd_fonts != self.config.nerd_fonts {
            masked.push("nerd_fonts".to_string());
        }
        if resolved.lines != self.config.lines {
            masked.push("lines".to_string());
        }
        for w in AVAILABLE_WIDGETS {
            if Self::is_widget_disabled_in(&resolved, w)
                != Self::is_widget_disabled_in(&self.config, w)
            {
                masked.push(format!("{w}.disabled"));
            }
        }
        if masked.is_empty() {
            None
        } else {
            Some(format!(
                "[overrides.{}] masks: {}",
                self.preview_cli,
                masked.join(", ")
            ))
        }
    }

    fn sync_doc_from_config(&mut self) {
        self.raw_doc["theme"] = value(self.config.theme.as_str());
        self.raw_doc["style"] = value(self.config.style.as_str());
        self.raw_doc["nerd_fonts"] = value(self.config.nerd_fonts);

        let mut lines_arr = Array::new();
        for line in &self.config.lines {
            let mut inner = Array::new();
            for w in line {
                inner.push(w.as_str());
            }
            lines_arr.push(inner);
        }
        self.raw_doc["lines"] = value(lines_arr);

        if self.preset_applied {
            self.raw_doc["separator"] = value(self.config.separator.as_str());
            self.raw_doc["git_cache_ttl_seconds"] = value(self.config.git_cache_ttl_seconds as i64);
        }

        for name in &self.toggled_widgets {
            let disabled = Self::is_widget_disabled_in(&self.config, name);
            if let Some(custom_key) = name.strip_prefix("custom.") {
                if let Some(custom_tbl) = self
                    .raw_doc
                    .get_mut("custom")
                    .and_then(Item::as_table_like_mut)
                    && let Some(entry) = custom_tbl
                        .get_mut(custom_key)
                        .and_then(Item::as_table_like_mut)
                {
                    entry.insert("disabled", value(disabled));
                }
            } else {
                ensure_subtable(&mut self.raw_doc, "widgets");
                if let Some(widgets_tbl) =
                    self.raw_doc.get_mut("widgets").and_then(Item::as_table_mut)
                {
                    ensure_subtable_in_table(widgets_tbl, name);
                    if let Some(w_tbl) = widgets_tbl.get_mut(name).and_then(Item::as_table_mut) {
                        w_tbl["disabled"] = value(disabled);
                    }
                }
            }
        }
    }

    fn save(&mut self) {
        self.sync_doc_from_config();
        let content = self.raw_doc.to_string();
        match write_file_preserving_target(&self.config_path, &content, false) {
            Ok(()) => {
                self.dirty = false;
                self.status_message = format!("Saved to {}", self.config_path.display());
            }
            Err(msg) => {
                self.status_message = format!("Save failed: {msg}");
            }
        }
    }
}

fn ensure_subtable(doc: &mut DocumentMut, key: &str) {
    if !doc.contains_key(key) {
        let mut tbl = Table::new();
        tbl.set_implicit(true);
        doc[key] = Item::Table(tbl);
    } else if let Some(inline) = doc[key].as_inline_table().cloned() {
        let mut tbl = inline.into_table();
        tbl.set_implicit(true);
        doc[key] = Item::Table(tbl);
    } else if !doc[key].is_table() {
        let mut tbl = Table::new();
        tbl.set_implicit(true);
        doc[key] = Item::Table(tbl);
    }
}

fn ensure_subtable_in_table(parent: &mut Table, key: &str) {
    if !parent.contains_key(key) {
        parent[key] = Item::Table(Table::new());
    } else if let Some(inline) = parent[key].as_inline_table().cloned() {
        parent[key] = Item::Table(inline.into_table());
    } else if !parent[key].is_table() {
        parent[key] = Item::Table(Table::new());
    }
}

/// Deterministic test seam driving `EditorApp` against any `ratatui::backend::Backend`
/// (e.g., `TestBackend`) with a scripted sequence of `KeyEvent`s.
pub fn run_with_backend<B, I>(
    app: &mut EditorApp,
    backend: B,
    events: I,
    env: &dyn RuntimeEnv,
) -> Result<Terminal<B>, String>
where
    B: Backend,
    I: IntoIterator<Item = KeyEvent>,
{
    let mut terminal = Terminal::new(backend).map_err(|e| format!("terminal init failed: {e}"))?;
    redraw(&mut terminal, app, env)?;

    for key in events {
        app.handle_key(key);
        redraw(&mut terminal, app, env)?;
        if app.should_quit {
            break;
        }
    }

    Ok(terminal)
}

fn redraw<B: Backend>(
    terminal: &mut Terminal<B>,
    app: &mut EditorApp,
    env: &dyn RuntimeEnv,
) -> Result<(), String> {
    if app.auto_preview_width {
        let size = terminal
            .size()
            .map_err(|e| format!("could not read terminal size: {e}"))?;
        app.preview_width = size.width.saturating_sub(2).max(1);
    }
    let now_unix = system_time_to_unix(env.now());
    terminal
        .draw(|frame| app.draw(frame, env, now_unix))
        .map_err(|e| format!("draw failed: {e}"))?;
    Ok(())
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen);
    }
}

pub fn run_interactive_edit(
    explicit_config: Option<&Path>,
    env: &dyn RuntimeEnv,
) -> Result<(), String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("omniline edit requires an interactive terminal (TTY)".to_string());
    }

    let mut app = EditorApp::load(explicit_config, env)?;

    enable_raw_mode().map_err(|e| format!("failed to enable raw mode: {e}"))?;
    let mut stdout = io::stdout();
    if let Err(err) = execute!(stdout, EnterAlternateScreen) {
        let _ = disable_raw_mode();
        return Err(format!("failed to enter alternate screen: {err}"));
    }
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal =
        Terminal::new(backend).map_err(|e| format!("failed to initialize terminal: {e}"))?;

    loop {
        redraw(&mut terminal, &mut app, env)?;

        if app.should_quit {
            break;
        }

        if event::poll(Duration::from_millis(250)).map_err(|e| format!("event poll failed: {e}"))?
            && let Event::Key(key) = event::read().map_err(|e| format!("event read failed: {e}"))?
        {
            app.handle_key(key);
        }
    }

    Ok(())
}
