use std::io::{self, Write};

use crossterm::cursor::{MoveToColumn, MoveUp};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::queue;
use crossterm::terminal::{self, Clear, ClearType};
use unicode_width::UnicodeWidthChar;

use crate::model::CliKind;

pub(super) fn pick(
    targets: &[CliKind],
    gemini_detected: bool,
    dry_run: bool,
    stdout: &mut impl Write,
) -> io::Result<Vec<CliKind>> {
    let rows = targets.len() as u16 + 4 + u16::from(gemini_detected);
    terminal::enable_raw_mode()?;
    let _reset = RawModeGuard;
    let mut focus = 0;
    let mut checked = vec![false; targets.len()];
    let mut require_selection = false;
    let mut redraw = false;

    loop {
        let (width, height) = terminal::size()?;
        if height < rows {
            if redraw {
                write!(stdout, "\r\n")?;
            }
            return Err(io::Error::other(
                "terminal is too short for the install picker",
            ));
        }
        if redraw {
            queue!(stdout, MoveUp(rows - 1))?;
        }

        draw_line(stdout, "Select CLIs to install Omniline", width)?;
        for (index, cli) in targets.iter().enumerate() {
            let pointer = if index == focus { '>' } else { ' ' };
            let check = if checked[index] { 'x' } else { ' ' };
            let label = match cli {
                CliKind::Agy => "Antigravity (agy)",
                CliKind::Claude => "Claude Code",
                CliKind::Codex => "Codex CLI",
                CliKind::Cursor => "Cursor Agent",
                CliKind::Gemini => unreachable!("Gemini has no native statusline hook"),
            };
            draw_line(stdout, &format!("{pointer} [{check}] {label}"), width)?;
        }
        if gemini_detected {
            draw_line(stdout, "  Gemini CLI (manual only)", width)?;
        }
        draw_line(stdout, "", width)?;
        draw_line(stdout, "Up/Down move  Space toggles", width)?;
        let submit = if require_selection {
            "Select a CLI  Esc cancels"
        } else if dry_run {
            "Enter previews  Esc cancels"
        } else {
            "Enter installs  Esc cancels"
        };
        draw_text(stdout, submit, width)?;
        stdout.flush()?;
        redraw = true;

        loop {
            match event::read()? {
                Event::Resize(_, _) => break,
                Event::Key(key) if key.kind != KeyEventKind::Release => match key.code {
                    KeyCode::Up => focus = focus.saturating_sub(1),
                    KeyCode::Down => focus = (focus + 1).min(targets.len() - 1),
                    KeyCode::Char(' ') => {
                        checked[focus] = !checked[focus];
                        require_selection = false;
                    }
                    KeyCode::Enter if checked.iter().any(|selected| *selected) => {
                        write!(stdout, "\r\n")?;
                        return Ok(targets
                            .iter()
                            .copied()
                            .zip(checked)
                            .filter_map(|(cli, selected)| selected.then_some(cli))
                            .collect());
                    }
                    KeyCode::Enter => require_selection = true,
                    KeyCode::Esc => {
                        write!(stdout, "\r\n")?;
                        return Ok(Vec::new());
                    }
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        write!(stdout, "\r\n")?;
                        return Ok(Vec::new());
                    }
                    _ => continue,
                },
                _ => continue,
            }
            break;
        }
    }
}

fn draw_line(stdout: &mut impl Write, text: &str, width: u16) -> io::Result<()> {
    draw_text(stdout, text, width)?;
    write!(stdout, "\r\n")
}

fn draw_text(stdout: &mut impl Write, text: &str, width: u16) -> io::Result<()> {
    queue!(stdout, MoveToColumn(0), Clear(ClearType::CurrentLine))?;
    let mut columns = usize::from(width.saturating_sub(1));
    for ch in text.chars() {
        let cells = ch.width().unwrap_or(0);
        if cells > columns {
            break;
        }
        write!(stdout, "{ch}")?;
        columns -= cells;
    }
    Ok(())
}

struct RawModeGuard;

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
    }
}
