//! Statusline command strings: quoting per host CLI and recognising commands omniline owns.

use super::*;

pub(super) fn format_statusline_command(cli: CliKind, bin_str: &str) -> Result<String, String> {
    let quoted = if cli == CliKind::Cursor {
        quote_cursor_command_arg(bin_str)?
    } else {
        shell_quote_arg(bin_str)
    };
    Ok(format!("{quoted} render --cli {cli}"))
}

pub(super) fn quote_cursor_command_arg(arg: &str) -> Result<String, String> {
    // Cursor splits arguments with string-argv and spawns the executable directly.
    if !arg
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '\'' | '"'))
    {
        Ok(arg.to_string())
    } else if !arg.contains('\'') {
        Ok(format!("'{arg}'"))
    } else if !arg.contains('"') {
        Ok(format!("\"{arg}\""))
    } else {
        Err("Cursor cannot quote a binary path with both single and double quotes. Use --binary with a path it can quote.".to_string())
    }
}

pub(super) fn shell_quote_arg(arg: &str) -> String {
    if cfg!(windows) {
        if arg.chars().any(|c| c.is_whitespace() || c == '"') {
            format!("\"{}\"", arg.replace('"', "\\\""))
        } else {
            arg.to_string()
        }
    } else if arg
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | ':' | '+'))
    {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

/// Parse the executable path and remaining arguments from a shell command line.
pub(crate) fn parse_command_tokens(cmd: &str, cli: CliKind) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = cmd.chars().peekable();

    while let Some(c) = chars.next() {
        if in_single {
            if c == '\'' {
                in_single = false;
            } else {
                current.push(c);
            }
        } else if in_double {
            if c == '"' {
                in_double = false;
            } else if c == '\\'
                && cli != CliKind::Cursor
                && let Some(&next) = chars.peek()
                && matches!(next, '"' | '\\')
            {
                chars.next();
                current.push(next);
            } else {
                current.push(c);
            }
        } else {
            match c {
                '\'' => in_single = true,
                '"' => in_double = true,
                '\\' if cli != CliKind::Cursor && !cfg!(windows) => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                }
                ch if ch.is_whitespace() => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                _ => current.push(c),
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

pub(crate) fn is_owned_statusline_command(cmd: &str, cli: CliKind, env: &dyn RuntimeEnv) -> bool {
    let tokens = parse_command_tokens(cmd, cli);
    let Some(exe) = tokens.first() else {
        return false;
    };
    let expected_cli = cli.to_string();
    let has_render_cli = tokens
        .windows(3)
        .any(|w| w[0] == "render" && w[1] == "--cli" && w[2] == expected_cli);
    if !has_render_cli {
        return false;
    }

    let exe_base = Path::new(exe)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(exe.as_str());
    let matches_binary = env.binary_path().is_some_and(|p| p == Path::new(exe));
    exe_base == "omniline" || exe_base == "omniline.exe" || matches_binary
}
