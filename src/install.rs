mod npx;
mod picker;

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use serde_json::{Map, Value, json};
use toml_edit::{Array, DocumentMut, Item, Table, Value as TomlValue, value};

use crate::config::{
    resolve_config_path, write_config_create_new, write_file_create_new_with_mode,
    write_file_preserving_target,
};
use crate::env::RuntimeEnv;
use crate::import::{detect_ccstatusline_config, import_ccstatusline_file};
use crate::mcp::CODEX_STATUSLINE_TOOL;
use crate::model::CliKind;
use crate::preview::ALL_CLIS;
use crate::time_util::system_time_to_unix;
use crate::update::{InstallChannel, detect_install_channel};

const CODEX_SERVER: &str = "omniline";
const GEMINI_MANUAL: &str = "[gemini] unsupported: stock Gemini CLI settings.json has no native statusLine hook (pipe JSON into 'omniline render --cli gemini')";

pub(crate) fn codex_provider_selection(doc: &DocumentMut) -> Option<&Item> {
    doc.get("tui")?.get("status_line_provider")
}

pub(crate) fn is_omniline_codex_provider(selection: &Item) -> bool {
    selection.get("server").and_then(Item::as_str) == Some(CODEX_SERVER)
        && selection.get("tool").and_then(Item::as_str) == Some(CODEX_STATUSLINE_TOOL)
}

pub struct InstallOptions {
    pub all: bool,
    pub clis: Vec<CliKind>,
    pub dry_run: bool,
    pub binary: Option<PathBuf>,
    pub import_ccstatusline: bool,
}

pub struct UninstallOptions {
    pub all: bool,
    pub clis: Vec<CliKind>,
    pub restore_backup: bool,
    pub dry_run: bool,
}

pub fn host_config_path(cli: CliKind, env: &dyn RuntimeEnv) -> Result<PathBuf, String> {
    if cli == CliKind::Codex
        && let Some(codex_home) = env.env_var("CODEX_HOME").filter(|s| !s.is_empty())
    {
        return Ok(PathBuf::from(codex_home).join("config.toml"));
    }
    if cli == CliKind::Claude
        && let Some(claude_dir) = env.env_var("CLAUDE_CONFIG_DIR").filter(|s| !s.is_empty())
    {
        return Ok(PathBuf::from(claude_dir).join("settings.json"));
    }
    if cli == CliKind::Cursor {
        if let Some(dir) = env
            .env_var("CURSOR_CONFIG_DIR")
            .filter(|s| !s.trim().is_empty())
        {
            return Ok(PathBuf::from(dir).join("cli-config.json"));
        }
        if let Some(dir) = env
            .env_var("XDG_CONFIG_HOME")
            .filter(|s| !s.trim().is_empty())
        {
            return Ok(PathBuf::from(dir).join("cursor").join("cli-config.json"));
        }
    }

    let home = env
        .home_dir()
        .ok_or_else(|| "unable to determine home directory".to_string())?;
    Ok(match cli {
        CliKind::Agy => home
            .join(".gemini")
            .join("antigravity-cli")
            .join("settings.json"),
        CliKind::Claude => home.join(".claude").join("settings.json"),
        CliKind::Gemini => home.join(".gemini").join("settings.json"),
        CliKind::Codex => home.join(".codex").join("config.toml"),
        CliKind::Cursor => home.join(".cursor").join("cli-config.json"),
    })
}

pub fn is_cli_detected(cli: CliKind, env: &dyn RuntimeEnv) -> bool {
    let has_binary = match cli {
        CliKind::Cursor => {
            env.is_in_path("cursor-agent")
                || (cfg!(windows)
                    && (env.is_in_path("cursor-agent.cmd") || env.is_in_path("cursor-agent.ps1")))
        }
        _ => env.is_in_path(&cli.to_string()),
    };
    if has_binary {
        return true;
    }
    if let Ok(cfg) = host_config_path(cli, env) {
        return match cli {
            // ~/.gemini is shared with Antigravity, so require Gemini's own settings.json file.
            // ~/.cursor is also used by the desktop app.
            CliKind::Gemini | CliKind::Cursor => cfg.is_file(),
            _ => cfg.is_file() || cfg.parent().is_some_and(|p| p.is_dir()),
        };
    }
    false
}

pub fn detected_clis(env: &dyn RuntimeEnv) -> Vec<CliKind> {
    ALL_CLIS
        .iter()
        .copied()
        .filter(|&cli| is_cli_detected(cli, env))
        .collect()
}

pub fn run_install<R: BufRead, W: Write, E: Write>(
    opts: &InstallOptions,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
) -> i32 {
    if opts.clis.contains(&CliKind::Gemini) {
        let _ = writeln!(stderr, "omniline: {GEMINI_MANUAL}");
        return 1;
    }

    let mut bin_path = match opts.binary.clone().or_else(|| env.binary_path()) {
        Some(p) => p,
        None => {
            let _ = writeln!(stderr, "omniline: unable to determine omniline binary path");
            return 1;
        }
    };
    let mut npx_source = None;
    if opts.binary.is_none() && detect_install_channel(&bin_path, env) == InstallChannel::Npx {
        let Some(target) = npx::stable_target(&bin_path, env) else {
            let _ = writeln!(
                stderr,
                "omniline: {} is in the npx cache; pass --binary <stable path>",
                bin_path.display()
            );
            return 1;
        };
        npx_source = Some(std::mem::replace(&mut bin_path, target));
    }
    if bin_path.is_relative() && (bin_path.components().count() > 1 || bin_path.is_file()) {
        let Some(cwd) = env.current_dir() else {
            let _ = writeln!(
                stderr,
                "omniline: unable to resolve the relative binary path"
            );
            return 1;
        };
        bin_path = cwd.join(bin_path);
    }
    let bin_str = bin_path.to_string_lossy().into_owned();

    let interactive = !opts.all && opts.clis.is_empty();
    let targets = if !opts.clis.is_empty() {
        opts.clis.clone()
    } else {
        let found = detected_clis(env);
        if found.is_empty() {
            let _ = writeln!(
                stdout,
                "No supported CLIs detected (specify --cli <agy|claude|codex|cursor> to force)."
            );
            return 0;
        }
        if opts.all {
            found
        } else if env.interactive_terminal() {
            let supported: Vec<_> = found
                .iter()
                .copied()
                .filter(|cli| *cli != CliKind::Gemini)
                .collect();
            let gemini_detected = found.contains(&CliKind::Gemini);
            if supported.is_empty() {
                let _ = writeln!(
                    stdout,
                    "Gemini CLI supports manual rendering with 'omniline render --cli gemini'."
                );
                return 0;
            }
            match picker::pick(&supported, gemini_detected, opts.dry_run, stdout) {
                Ok(selected) if !selected.is_empty() => selected,
                Ok(_) => {
                    let _ = writeln!(stdout, "Install cancelled.");
                    return 0;
                }
                Err(err) => {
                    let _ = writeln!(
                        stderr,
                        "omniline: {err}. Use --cli <CLI> or --all to select targets."
                    );
                    return 1;
                }
            }
        } else {
            let names: Vec<String> = found.iter().map(|c| c.to_string()).collect();
            let _ = write!(
                stdout,
                "Detected CLIs: {}. Install omniline? [Y/n or comma-separated]: ",
                names.join(", ")
            );
            let _ = stdout.flush();
            let mut reply = String::new();
            match stdin.read_line(&mut reply) {
                Ok(0) | Err(_) => {
                    let _ = writeln!(stdout, "Install cancelled.");
                    return 0;
                }
                Ok(_) => {}
            }
            match parse_cli_selection(&reply, &found) {
                Some(selected) if !selected.is_empty() => selected,
                _ => {
                    let _ = writeln!(stdout, "Install cancelled.");
                    return 0;
                }
            }
        }
    };

    if let Some(source) = &npx_source
        && targets.iter().any(|cli| *cli != CliKind::Gemini)
    {
        if opts.dry_run {
            let _ = writeln!(
                stdout,
                "would copy omniline to {bin_str} (the npx cache is temporary)"
            );
        } else {
            match npx::ensure_stable_copy(source, &bin_path, env) {
                Ok(npx::CopyOutcome::Copied) => {
                    let _ = writeln!(
                        stdout,
                        "copied omniline to {bin_str} (the npx cache is temporary)"
                    );
                }
                Ok(npx::CopyOutcome::KeptSameOrNewer(Some(newer))) => {
                    let _ = writeln!(stdout, "keeping the newer omniline {newer} at {bin_str}");
                }
                Ok(npx::CopyOutcome::KeptSameOrNewer(None)) => {}
                Err(msg) => {
                    let _ = writeln!(stderr, "omniline: {msg}");
                    return 1;
                }
            }
        }
    }

    for cli in &targets {
        if *cli == CliKind::Gemini {
            let _ = writeln!(stdout, "{GEMINI_MANUAL}");
            continue;
        }
        let path = match host_config_path(*cli, env) {
            Ok(p) => p,
            Err(msg) => {
                let _ = writeln!(stderr, "omniline: {msg}");
                return 1;
            }
        };
        if let Err(msg) = install_one(*cli, &path, &bin_str, opts.dry_run, stdout, env) {
            let _ = writeln!(stderr, "omniline: failed for {cli}: {msg}");
            return 1;
        }
    }

    maybe_offer_ccstatusline_import(opts, interactive, stdin, stdout, stderr, env);
    0
}

fn parse_cli_selection(reply: &str, detected: &[CliKind]) -> Option<Vec<CliKind>> {
    let trimmed = reply.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed == "y" || trimmed == "yes" || trimmed == "all" {
        return Some(detected.to_vec());
    }
    if trimmed == "n" || trimmed == "no" {
        return None;
    }
    let mut selected = Vec::new();
    for part in trimmed.split(',') {
        let item = part.trim();
        let Ok(cli) = CliKind::from_str(item, false) else {
            continue;
        };
        if !selected.contains(&cli) {
            selected.push(cli);
        }
    }
    Some(selected)
}

fn maybe_offer_ccstatusline_import<R: BufRead, W: Write, E: Write>(
    opts: &InstallOptions,
    interactive: bool,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
) {
    let Some(cc_path) = detect_ccstatusline_config(env) else {
        return;
    };
    let Ok(cfg_path) = resolve_config_path(None, env) else {
        return;
    };
    if cfg_path.exists() {
        return;
    }

    let should_import = if opts.import_ccstatusline {
        true
    } else if interactive {
        let _ = write!(
            stdout,
            "Detected ccstatusline config at {}. Import into {}? [Y/n]: ",
            cc_path.display(),
            cfg_path.display()
        );
        let _ = stdout.flush();
        let mut reply = String::new();
        match stdin.read_line(&mut reply) {
            Ok(0) | Err(_) => false,
            Ok(_) => {
                let ans = reply.trim().to_ascii_lowercase();
                ans.is_empty() || ans == "y" || ans == "yes"
            }
        }
    } else {
        let _ = writeln!(
            stdout,
            "Hint: detected ccstatusline config at {} (run 'omniline import ccstatusline' to migrate).",
            cc_path.display()
        );
        false
    };

    if !should_import || opts.dry_run {
        return;
    }

    match import_ccstatusline_file(Some(&cc_path), env) {
        Ok((_, outcome)) => {
            for w in &outcome.warnings {
                let _ = writeln!(stderr, "omniline warning: {w}");
            }
            if let Err(msg) = write_config_create_new(&cfg_path, &outcome.toml) {
                let _ = writeln!(stderr, "omniline: {msg}");
            } else {
                let _ = writeln!(
                    stdout,
                    "Imported ccstatusline config from {} to {}",
                    cc_path.display(),
                    cfg_path.display()
                );
            }
        }
        Err(msg) => {
            let _ = writeln!(stderr, "omniline: ccstatusline import skipped: {msg}");
        }
    }
}

fn install_one<W: Write>(
    cli: CliKind,
    path: &Path,
    bin_str: &str,
    dry_run: bool,
    stdout: &mut W,
    env: &dyn RuntimeEnv,
) -> Result<(), String> {
    let existing = if path.exists() {
        Some(
            std::fs::read_to_string(path)
                .map_err(|err| format!("failed to read {}: {err}", path.display()))?,
        )
    } else {
        None
    };

    let updated = match cli {
        CliKind::Codex => patch_codex_toml(existing.as_deref(), bin_str)?,
        CliKind::Agy | CliKind::Claude | CliKind::Cursor => {
            patch_json_settings(cli, existing.as_deref(), bin_str)?
        }
        CliKind::Gemini => unreachable!("gemini unsupported host hook handled earlier"),
    };

    if existing.as_deref() == Some(updated.as_str()) {
        let _ = writeln!(stdout, "[{cli}] unchanged ({})", path.display());
        if cli == CliKind::Codex && !dry_run {
            print_codex_setup(&updated, stdout);
        }
        return Ok(());
    }

    if dry_run {
        let _ = writeln!(stdout, "[{cli}] would update {}", path.display());
        return Ok(());
    }

    if let Some(prev) = existing.as_deref() {
        let backup = create_backup(path, prev, env)?;
        let _ = writeln!(stdout, "[{cli}] backup: {}", backup.display());
    }

    write_file_preserving_target(path, &updated, true)?;
    let _ = writeln!(stdout, "[{cli}] installed -> {}", path.display());
    if cli == CliKind::Codex {
        print_codex_setup(&updated, stdout);
    }
    Ok(())
}

fn print_codex_setup<W: Write>(config: &str, stdout: &mut W) {
    let Ok(doc) = config.parse::<DocumentMut>() else {
        return;
    };
    if doc
        .get("mcp_servers")
        .and_then(|servers| servers.get(CODEX_SERVER))
        .and_then(|server| server.get("enabled"))
        .and_then(Item::as_bool)
        == Some(false)
    {
        let _ = writeln!(
            stdout,
            "[codex] Omniline registered. Its MCP server is disabled in Codex settings."
        );
    } else if codex_provider_selection(&doc).is_some_and(is_omniline_codex_provider) {
        let _ = writeln!(
            stdout,
            "[codex] Omniline selected. Restart Codex to load it."
        );
    } else {
        let _ = writeln!(
            stdout,
            "[codex] Omniline registered. To switch, restart Codex and select Omniline in /statusline."
        );
    }
}

fn format_statusline_command(cli: CliKind, bin_str: &str) -> Result<String, String> {
    let quoted = if cli == CliKind::Cursor {
        quote_cursor_command_arg(bin_str)?
    } else {
        shell_quote_arg(bin_str)
    };
    Ok(format!("{quoted} render --cli {cli}"))
}

fn quote_cursor_command_arg(arg: &str) -> Result<String, String> {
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

fn shell_quote_arg(arg: &str) -> String {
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

fn patch_json_settings(
    cli: CliKind,
    existing: Option<&str>,
    bin_str: &str,
) -> Result<String, String> {
    let mut root = match existing {
        Some(raw) if !raw.trim().is_empty() => {
            let v: Value = serde_json::from_str(raw)
                .map_err(|err| format!("invalid JSON in {cli} settings: {err}"))?;
            v.as_object()
                .cloned()
                .ok_or_else(|| format!("expected top-level JSON object in {cli} settings"))?
        }
        _ => Map::new(),
    };

    let command = format_statusline_command(cli, bin_str)?;
    let status_line = match cli {
        CliKind::Agy => json!({
            "type": "command",
            "command": command,
            "padding": 0,
            "enabled": true,
            "stack_with_default": false
        }),
        CliKind::Claude => json!({
            "type": "command",
            "command": command,
            "padding": 0
        }),
        CliKind::Cursor => {
            let mut hook = root
                .get("statusLine")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            hook.insert("type".to_string(), json!("command"));
            hook.insert("command".to_string(), json!(command));
            hook.entry("padding").or_insert(json!(0));
            Value::Object(hook)
        }
        CliKind::Gemini | CliKind::Codex => unreachable!(),
    };

    root.insert("statusLine".to_string(), status_line);
    let mut pretty = serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|err| format!("failed to serialize JSON settings: {err}"))?;
    pretty.push('\n');
    Ok(pretty)
}

fn ensure_table_mut<'a>(doc: &'a mut Table, key: &str, implicit: bool) -> &'a mut Table {
    if !doc.contains_key(key) {
        let mut tbl = Table::new();
        tbl.set_implicit(implicit);
        doc[key] = Item::Table(tbl);
    } else if let Some(inline) = doc[key].as_inline_table().cloned() {
        let mut tbl = inline.into_table();
        tbl.set_implicit(implicit);
        doc[key] = Item::Table(tbl);
    } else if !doc[key].is_table() {
        let mut tbl = Table::new();
        tbl.set_implicit(implicit);
        doc[key] = Item::Table(tbl);
    }
    doc[key].as_table_mut().expect("table ensured")
}

fn patch_codex_toml(existing: Option<&str>, bin_str: &str) -> Result<String, String> {
    let mut doc: DocumentMut = match existing {
        Some(raw) if !raw.trim().is_empty() => raw
            .parse::<DocumentMut>()
            .map_err(|err| format!("invalid Codex config.toml: {err}"))?,
        _ => DocumentMut::new(),
    };

    let features = ensure_table_mut(doc.as_table_mut(), "features", false);
    features["tui_extensions_statusline"] = value(true);

    let servers = ensure_table_mut(doc.as_table_mut(), "mcp_servers", true);
    let omniline_tbl = ensure_table_mut(servers, CODEX_SERVER, false);
    omniline_tbl["command"] = value(bin_str);
    let mut args = Array::new();
    args.push("mcp");
    args.push("codex");
    omniline_tbl["args"] = Item::Value(TomlValue::Array(args));
    if !omniline_tbl.contains_key("env_vars") {
        omniline_tbl["env_vars"] = value(Array::new());
    }
    if let Some(vars) = omniline_tbl["env_vars"].as_array_mut() {
        for name in [
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "CODEX_HOME",
            "NO_COLOR",
        ] {
            if !vars.iter().any(|entry| entry.as_str() == Some(name)) {
                vars.push(name);
            }
        }
    }

    let enabled = omniline_tbl.get("enabled").and_then(Item::as_bool) != Some(false);
    if enabled && codex_provider_selection(&doc).is_none() {
        let mut provider = toml_edit::InlineTable::new();
        provider.insert("server", TomlValue::from(CODEX_SERVER));
        provider.insert("tool", TomlValue::from(CODEX_STATUSLINE_TOOL));
        if !doc.contains_key("tui") {
            doc["tui"] = Item::Table(Table::new());
        }
        let tui = doc["tui"]
            .as_table_like_mut()
            .ok_or("expected Codex tui settings to be a table")?;
        tui.insert("status_line_provider", value(provider));
    }

    Ok(doc.to_string())
}

fn create_backup(path: &Path, contents: &str, env: &dyn RuntimeEnv) -> Result<PathBuf, String> {
    let resolved = match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
        }
        _ => path.to_path_buf(),
    };
    let ts = system_time_to_unix(env.now()).max(0);
    let parent = resolved.parent().unwrap_or_else(|| Path::new("."));
    let base = resolved
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");

    for seq in 0u32..100 {
        let name = if seq == 0 {
            format!("{base}.omniline-backup-{ts}.bak")
        } else {
            format!("{base}.omniline-backup-{ts}-{seq}.bak")
        };
        let candidate = parent.join(name);
        match write_file_create_new_with_mode(&candidate, contents, Some(0o600)) {
            Ok(()) => return Ok(candidate),
            Err(msg) if msg.contains("already exists") => continue,
            Err(msg) => return Err(msg),
        }
    }
    Err("failed to allocate unique backup filename".to_string())
}

pub fn run_uninstall<W: Write, E: Write>(
    opts: &UninstallOptions,
    stdout: &mut W,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
) -> i32 {
    let targets = if !opts.clis.is_empty() {
        opts.clis.clone()
    } else if opts.all {
        ALL_CLIS.to_vec()
    } else {
        detected_clis(env)
    };

    if targets.is_empty() {
        let _ = writeln!(stdout, "No supported CLIs found to uninstall.");
        return 0;
    }

    for cli in targets {
        let path = match host_config_path(cli, env) {
            Ok(p) => p,
            Err(msg) => {
                let _ = writeln!(stderr, "omniline: {msg}");
                return 1;
            }
        };

        if opts.restore_backup
            && let Some(backup) = find_latest_backup(&path)
        {
            if opts.dry_run {
                let _ = writeln!(
                    stdout,
                    "[{cli}] would restore {} from {}",
                    path.display(),
                    backup.display()
                );
                continue;
            }
            let raw = match std::fs::read_to_string(&backup) {
                Ok(s) => s,
                Err(err) => {
                    let _ = writeln!(
                        stderr,
                        "omniline: failed to read backup {}: {err}",
                        backup.display()
                    );
                    return 1;
                }
            };
            if let Err(msg) = write_file_preserving_target(&path, &raw, true) {
                let _ = writeln!(stderr, "omniline: {msg}");
                return 1;
            }
            let _ = writeln!(
                stdout,
                "[{cli}] restored {} from {}",
                path.display(),
                backup.display()
            );
            continue;
        }

        if !path.exists() {
            continue;
        }

        let existing = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(err) => {
                let _ = writeln!(stderr, "omniline: failed to read {}: {err}", path.display());
                return 1;
            }
        };

        let updated = match cli {
            CliKind::Codex => unpatch_codex_toml(&existing),
            CliKind::Agy | CliKind::Claude | CliKind::Gemini | CliKind::Cursor => {
                unpatch_json_settings(&existing, cli, env)
            }
        };

        match updated {
            Ok(Some(new_content)) => {
                if opts.dry_run {
                    let _ = writeln!(stdout, "[{cli}] would clean {}", path.display());
                } else if let Err(msg) = write_file_preserving_target(&path, &new_content, true) {
                    let _ = writeln!(stderr, "omniline: {msg}");
                    return 1;
                } else {
                    let _ = writeln!(
                        stdout,
                        "[{cli}] removed omniline wiring from {}",
                        path.display()
                    );
                }
            }
            Ok(None) => {
                let _ = writeln!(stdout, "[{cli}] no omniline entry in {}", path.display());
            }
            Err(msg) => {
                let _ = writeln!(stderr, "omniline: failed for {cli}: {msg}");
                return 1;
            }
        }
    }

    0
}

fn find_latest_backup(path: &Path) -> Option<PathBuf> {
    let resolved = match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
        }
        _ => path.to_path_buf(),
    };
    let parent = resolved.parent()?;
    let base = resolved.file_name()?.to_str()?;
    let prefix = format!("{base}.omniline-backup-");
    let mut matches: Vec<(u64, u32, PathBuf)> = Vec::new();
    let entries = std::fs::read_dir(parent).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some((ts, seq)) = parse_backup_order(name, &prefix) {
            matches.push((ts, seq, p));
        }
    }
    matches.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    matches.pop().map(|(_, _, p)| p)
}

fn parse_backup_order(filename: &str, prefix: &str) -> Option<(u64, u32)> {
    let rest = filename.strip_prefix(prefix)?.strip_suffix(".bak")?;
    if let Some((ts_str, seq_str)) = rest.split_once('-') {
        Some((ts_str.parse().ok()?, seq_str.parse().ok()?))
    } else {
        Some((rest.parse().ok()?, 0))
    }
}

fn unpatch_json_settings(
    existing: &str,
    cli: CliKind,
    env: &dyn RuntimeEnv,
) -> Result<Option<String>, String> {
    let mut val = serde_json::from_str::<Value>(existing)
        .map_err(|err| format!("invalid JSON in {cli} settings: {err}"))?;
    let Some(obj) = val.as_object_mut() else {
        return Err(format!("expected top-level JSON object in {cli} settings"));
    };
    let is_omniline = obj
        .get("statusLine")
        .and_then(|sl| sl.get("command"))
        .and_then(Value::as_str)
        .is_some_and(|cmd| is_owned_statusline_command(cmd, cli, env));
    if !is_omniline {
        return Ok(None);
    }
    obj.remove("statusLine");
    let mut pretty = serde_json::to_string_pretty(&val)
        .map_err(|err| format!("failed to serialize JSON settings: {err}"))?;
    pretty.push('\n');
    Ok(Some(pretty))
}

fn unpatch_codex_toml(existing: &str) -> Result<Option<String>, String> {
    let mut doc = existing
        .parse::<DocumentMut>()
        .map_err(|err| format!("invalid Codex config.toml: {err}"))?;
    let mut changed = false;

    if let Some(servers) = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut)
        && servers.remove(CODEX_SERVER).is_some()
    {
        changed = true;
        if servers.is_empty() {
            doc.remove("mcp_servers");
        }
    }
    if codex_provider_selection(&doc).is_some_and(is_omniline_codex_provider)
        && let Some(tui) = doc.get_mut("tui").and_then(Item::as_table_like_mut)
    {
        tui.remove("status_line_provider");
        changed = true;
    }

    if changed {
        Ok(Some(doc.to_string()))
    } else {
        Ok(None)
    }
}
