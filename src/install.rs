mod backup;
mod codex;
mod command;
mod json_settings;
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

use backup::{create_backup, find_latest_backup};
pub(crate) use codex::{codex_provider_selection, is_omniline_codex_provider};
use codex::{patch_codex_toml, print_codex_setup, unpatch_codex_toml};
use command::format_statusline_command;
pub(crate) use command::{is_owned_statusline_command, parse_command_tokens};
use json_settings::{patch_json_settings, unpatch_json_settings};

const GEMINI_MANUAL: &str = "[gemini] unsupported: stock Gemini CLI settings.json has no native statusLine hook (pipe JSON into 'omniline render --cli gemini')";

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
