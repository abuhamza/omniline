//! Drawing for `omniline edit`: the preview, line tree, inspector, footer, and add picker.

use super::*;

impl EditorApp {
    pub fn draw(&mut self, frame: &mut Frame, env: &dyn RuntimeEnv, now_unix: i64) {
        let area = frame.area();
        if self.auto_preview_width {
            self.preview_width = area.width.saturating_sub(2).max(1);
        }
        let desired_preview_h = (self.config.lines.len() as u16 + 2)
            .clamp(5, (area.height / 3).saturating_add(2).max(5));
        let vertical = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(desired_preview_h),
                Constraint::Min(8),
                Constraint::Length(3),
            ])
            .split(area);

        let middle = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
            .split(vertical[1]);

        self.draw_preview(frame, vertical[0], env, now_unix);
        self.draw_tree(frame, middle[0]);
        self.draw_inspector(frame, middle[1]);
        self.draw_footer(frame, vertical[2]);

        if let Some(picker_idx) = self.add_picker {
            self.draw_add_picker(frame, area, picker_idx);
        }
    }

    fn draw_preview(&self, frame: &mut Frame, area: Rect, env: &dyn RuntimeEnv, now_unix: i64) {
        let nf = if self.config.nerd_fonts { "on" } else { "off" };
        let override_tag = if self.active_override_note().is_some() {
            " (override!)"
        } else {
            ""
        };
        let title = format!(
            " Live Preview{override_tag} [CLI: {} | Width: {} | Theme: {} | Style: {} | NF: {nf}] ",
            self.preview_cli,
            self.preview_width,
            self.config.theme.as_str(),
            self.config.style.as_str(),
        );
        let (rendered, _) = render_preview_for_cli(
            self.preview_cli,
            &self.config,
            env,
            Some(self.preview_width),
            now_unix,
        );
        let lines: Vec<Line<'static>> = rendered.lines().map(ansi_line_to_ratatui).collect();
        let preview = Paragraph::new(lines)
            .scroll((self.preview_scroll_y, self.preview_scroll_x))
            .block(Block::default().borders(Borders::ALL).title(title));
        frame.render_widget(preview, area);
    }

    fn draw_tree(&self, frame: &mut Frame, area: Rect) {
        let mut items = Vec::new();
        let mut selected_flat_idx = 0usize;

        for (l_idx, line) in self.config.lines.iter().enumerate() {
            let line_marker = if l_idx == self.selected_line {
                ">"
            } else {
                " "
            };
            if l_idx == self.selected_line && line.is_empty() {
                selected_flat_idx = items.len();
            }
            items.push(ListItem::new(Line::from(Span::styled(
                format!("{line_marker} Line {}", l_idx + 1),
                Style::default().add_modifier(Modifier::BOLD),
            ))));
            for (w_idx, widget) in line.iter().enumerate() {
                let is_sel = l_idx == self.selected_line && w_idx == self.selected_widget;
                if is_sel {
                    selected_flat_idx = items.len();
                }
                let disabled_tag = if Self::is_widget_disabled_in(&self.config, widget) {
                    " [off]"
                } else {
                    ""
                };
                let prefix = if is_sel { "  ▶ " } else { "    " };
                let style = if is_sel {
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                items.push(ListItem::new(Line::from(Span::styled(
                    format!("{prefix}[{}] {widget}{disabled_tag}", w_idx + 1),
                    style,
                ))));
            }
        }

        let mut state = ListState::default();
        if !items.is_empty() {
            state.select(Some(selected_flat_idx));
        }

        let list = List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Lines & Widgets "),
        );
        frame.render_stateful_widget(list, area, &mut state);
    }

    fn draw_inspector(&self, frame: &mut Frame, area: Rect) {
        let nf = if self.config.nerd_fonts { "on" } else { "off" };
        let next_preset = BUILTIN_PRESETS[(self.preset_idx + 1) % BUILTIN_PRESETS.len()].name;
        let selected_name = self.selected_widget_name().unwrap_or("(none)");
        let selected_enabled = self
            .selected_widget_name()
            .is_some_and(|n| !Self::is_widget_disabled_in(&self.config, n));

        let mut lines = vec![
            Line::from(format!(
                "Theme: {} (t) | Style: {} (y)",
                self.config.theme.as_str(),
                self.config.style.as_str()
            )),
            Line::from(format!("Next preset: {next_preset} (p)")),
            Line::from(format!("Nerd Fonts: {nf} (n)")),
            Line::from("Fit preview to pane (0)"),
            Line::from(Span::styled(
                format!(
                    "Widget: {selected_name} [{}] (Space)",
                    if selected_enabled { "on" } else { "off" }
                ),
                Style::default().add_modifier(Modifier::BOLD),
            )),
        ];

        if let Some(note) = self.active_override_note() {
            lines.push(Line::from(Span::styled(
                note,
                Style::default().fg(Color::Yellow),
            )));
        }

        let panel = Paragraph::new(lines)
            .block(Block::default().borders(Borders::ALL).title(" Inspector "));
        frame.render_widget(panel, area);
    }

    fn draw_footer(&self, frame: &mut Frame, area: Rect) {
        let dirty_mark = if self.dirty { "[modified]" } else { "[saved]" };
        let footer = Paragraph::new(vec![
            Line::from(" [s] Save [q] Quit [p] Preset [c] CLI [-+] Width"),
            Line::from(" [↑↓] Select [a] Add [d] Delete [KJ] Move [tyn] Look"),
            Line::from(format!(" {dirty_mark} {}", self.status_message)),
        ]);
        frame.render_widget(footer, area);
    }

    fn draw_add_picker(&self, frame: &mut Frame, area: Rect, picker_idx: usize) {
        let popup_w = 34u16.min(area.width.saturating_sub(4));
        let popup_h = (AVAILABLE_WIDGETS.len() as u16 + 2).min(area.height.saturating_sub(4));
        let popup_area = Rect {
            x: area.x + area.width.saturating_sub(popup_w) / 2,
            y: area.y + area.height.saturating_sub(popup_h) / 2,
            width: popup_w,
            height: popup_h,
        };
        let items: Vec<ListItem> = AVAILABLE_WIDGETS
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let style = if i == picker_idx {
                    Style::default().fg(Color::Black).bg(Color::Cyan)
                } else {
                    Style::default()
                };
                ListItem::new(Line::from(Span::styled(format!(" {name} "), style)))
            })
            .collect();
        let mut state = ListState::default();
        state.select(Some(picker_idx));
        frame.render_widget(Clear, popup_area);
        let list = List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Add Widget (Enter) "),
        );
        frame.render_stateful_widget(list, popup_area, &mut state);
    }
}

fn ansi_line_to_ratatui(raw: &str) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut current_style = Style::default();
    let mut text_buf = String::new();
    let mut chars = raw.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            let mut params = String::new();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    if next == 'm' {
                        if !text_buf.is_empty() {
                            spans.push(Span::styled(std::mem::take(&mut text_buf), current_style));
                        }
                        current_style = apply_sgr(current_style, &params);
                    }
                    break;
                }
                params.push(next);
            }
        } else {
            text_buf.push(c);
        }
    }

    if !text_buf.is_empty() {
        spans.push(Span::styled(text_buf, current_style));
    }

    Line::from(spans)
}

fn apply_sgr(mut style: Style, params: &str) -> Style {
    if params.is_empty() || params == "0" {
        return Style::default();
    }
    let nums: Vec<u8> = params
        .split(';')
        .filter_map(|p| p.parse::<u8>().ok())
        .collect();
    let mut i = 0;
    while i < nums.len() {
        match nums[i] {
            0 => style = Style::default(),
            1 => style = style.add_modifier(Modifier::BOLD),
            30 => style = style.fg(Color::Black),
            31 => style = style.fg(Color::Red),
            32 => style = style.fg(Color::Green),
            33 => style = style.fg(Color::Yellow),
            34 => style = style.fg(Color::Blue),
            35 => style = style.fg(Color::Magenta),
            36 => style = style.fg(Color::Cyan),
            37 => style = style.fg(Color::White),
            39 => style = style.fg(Color::Reset),
            90 => style = style.fg(Color::DarkGray),
            91 => style = style.fg(Color::LightRed),
            92 => style = style.fg(Color::LightGreen),
            93 => style = style.fg(Color::LightYellow),
            94 => style = style.fg(Color::LightBlue),
            95 => style = style.fg(Color::LightMagenta),
            96 => style = style.fg(Color::LightCyan),
            97 => style = style.fg(Color::White),
            40 => style = style.bg(Color::Black),
            41 => style = style.bg(Color::Red),
            42 => style = style.bg(Color::Green),
            43 => style = style.bg(Color::Yellow),
            44 => style = style.bg(Color::Blue),
            45 => style = style.bg(Color::Magenta),
            46 => style = style.bg(Color::Cyan),
            47 => style = style.bg(Color::White),
            49 => style = style.bg(Color::Reset),
            100 => style = style.bg(Color::DarkGray),
            101 => style = style.bg(Color::LightRed),
            102 => style = style.bg(Color::LightGreen),
            103 => style = style.bg(Color::LightYellow),
            104 => style = style.bg(Color::LightBlue),
            105 => style = style.bg(Color::LightMagenta),
            106 => style = style.bg(Color::LightCyan),
            107 => style = style.bg(Color::White),
            38 if i + 4 < nums.len() && nums[i + 1] == 2 => {
                style = style.fg(Color::Rgb(nums[i + 2], nums[i + 3], nums[i + 4]));
                i += 4;
            }
            38 if i + 2 < nums.len() && nums[i + 1] == 5 => {
                style = style.fg(Color::Indexed(nums[i + 2]));
                i += 2;
            }
            48 if i + 4 < nums.len() && nums[i + 1] == 2 => {
                style = style.bg(Color::Rgb(nums[i + 2], nums[i + 3], nums[i + 4]));
                i += 4;
            }
            48 if i + 2 < nums.len() && nums[i + 1] == 5 => {
                style = style.bg(Color::Indexed(nums[i + 2]));
                i += 2;
            }
            _ => {}
        }
        i += 1;
    }
    style
}
