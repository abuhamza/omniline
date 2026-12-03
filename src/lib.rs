pub mod adapters;
pub mod cache;
pub mod capture;
pub mod cli;
pub mod config;
pub mod doctor;
pub mod enrich;
pub mod env;
pub mod import;
pub mod install;
pub mod mcp;
pub mod model;
pub mod presets;
pub mod preview;
pub mod render;
pub mod theme;
pub mod time_util;
pub mod tui;
pub mod widgets;

use std::ffi::OsString;
use std::io::{BufRead, Write};

use clap::{CommandFactory, Parser};
use clap_complete::Generator;

use crate::adapters::{ParseOutcome, parse_payload};
use crate::capture::capture_to_disk;
use crate::cli::{Cli, Command, ImportSource, McpTarget, PresetAction};
use crate::config::{
    Config, load_config, resolve_config_path, write_config_atomically, write_config_create_new,
};
use crate::doctor::run_doctor;
use crate::enrich::enrich_workspace;
use crate::env::RuntimeEnv;
use crate::import::import_ccstatusline_file;
use crate::install::{InstallOptions, UninstallOptions, run_install, run_uninstall};
use crate::presets::{BUILTIN_PRESETS, find_active_custom_commands, load_preset_toml};
use crate::preview::{ALL_CLIS, render_preview_for_cli};
use crate::render::{render_fallback_styled, render_snapshot};
use crate::time_util::system_time_to_unix;

pub fn run<I, T, R, W, E>(
    args: I,
    mut stdin: R,
    stdout: &mut W,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
    R: BufRead,
    W: Write,
    E: Write,
{
    let parsed = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(err) => {
            let is_help_or_version = err.exit_code() == 0;
            if is_help_or_version {
                let _ = write!(stdout, "{err}");
            } else {
                let _ = write!(stderr, "{err}");
            }
            return err.exit_code();
        }
    };

    match parsed.command {
        Command::Completions { shell } => {
            let mut command = Cli::command().bin_name("omniline");
            command.build();
            if let Err(err) = shell.try_generate(&command, stdout) {
                let _ = writeln!(stderr, "omniline: failed to generate completions: {err}");
                return 1;
            }
            0
        }
        Command::Render {
            cli,
            config: config_path,
            width,
        } => {
            let config = match load_config(config_path.as_deref(), env) {
                Ok(cfg) => cfg,
                Err(msg) => {
                    let _ = writeln!(stderr, "omniline: {msg}");
                    Config::default()
                }
            };

            let mut raw = String::new();
            let fallback_width = width.map(usize::from);
            if stdin.read_to_string(&mut raw).is_err() {
                let _ = writeln!(
                    stdout,
                    "{}",
                    render_fallback_styled("read error", &config, env, fallback_width)
                );
                return 0;
            }

            let now_unix = system_time_to_unix(env.now());
            let output = match parse_payload(cli, &raw, Some(env)) {
                ParseOutcome::Parsed(mut snapshot) => {
                    if let Some(w) = width {
                        snapshot.terminal_width = Some(w);
                    }
                    let effective_config = match config.resolve_for_cli(snapshot.cli) {
                        Ok(cfg) => cfg,
                        Err(msg) => {
                            let _ = writeln!(stderr, "omniline: {msg}");
                            config.clone()
                        }
                    };
                    let workspace = enrich_workspace(&snapshot, &effective_config, env, now_unix);
                    render_snapshot(&snapshot, &workspace, &effective_config, env, now_unix)
                }
                ParseOutcome::EmptyOrNull => {
                    render_fallback_styled("waiting", &config, env, fallback_width)
                }
                ParseOutcome::Malformed => {
                    render_fallback_styled("invalid payload", &config, env, fallback_width)
                }
            };

            let _ = writeln!(stdout, "{output}");
            0
        }
        Command::Mcp { target } => match target {
            McpTarget::Codex { config } => {
                mcp::serve_codex(stdin, stdout, stderr, config.as_deref(), env)
            }
        },
        Command::Init {
            config: config_path,
            preset,
            force,
            allow_custom_commands,
        } => {
            let dest = match resolve_config_path(config_path.as_deref(), env) {
                Ok(p) => p,
                Err(msg) => {
                    let _ = writeln!(stderr, "omniline: {msg}");
                    return 1;
                }
            };
            let (label, content, parsed_cfg) = match load_preset_toml(&preset) {
                Ok(v) => v,
                Err(msg) => {
                    let _ = writeln!(stderr, "omniline: {msg}");
                    return 1;
                }
            };
            let custom_cmds = find_active_custom_commands(&parsed_cfg);
            if !custom_cmds.is_empty() && !allow_custom_commands {
                let _ = writeln!(
                    stderr,
                    "omniline: preset '{label}' defines enabled shell commands ({}); re-run with --allow-custom-commands after reviewing the file",
                    custom_cmds.join(", ")
                );
                return 1;
            }
            let write_res = if force {
                write_config_atomically(&dest, &content)
            } else {
                write_config_create_new(&dest, &content)
            };
            if let Err(msg) = write_res {
                let _ = writeln!(stderr, "omniline: {msg}");
                return 1;
            }
            let _ = writeln!(
                stdout,
                "Initialized omniline config ({label}) at {}",
                dest.display()
            );
            0
        }
        Command::Preset { action } => match action {
            PresetAction::List => {
                for preset in BUILTIN_PRESETS {
                    let _ = writeln!(stdout, "{:<12} {}", preset.name, preset.description);
                }
                0
            }
            PresetAction::Apply {
                target,
                config: config_path,
                allow_custom_commands,
            } => {
                let dest = match resolve_config_path(config_path.as_deref(), env) {
                    Ok(p) => p,
                    Err(msg) => {
                        let _ = writeln!(stderr, "omniline: {msg}");
                        return 1;
                    }
                };
                let (label, content, parsed_cfg) = match load_preset_toml(&target) {
                    Ok(v) => v,
                    Err(msg) => {
                        let _ = writeln!(stderr, "omniline: {msg}");
                        return 1;
                    }
                };
                let custom_cmds = find_active_custom_commands(&parsed_cfg);
                if !custom_cmds.is_empty() && !allow_custom_commands {
                    let _ = writeln!(
                        stderr,
                        "omniline: preset '{label}' defines enabled shell commands ({}); re-run with --allow-custom-commands after reviewing the file",
                        custom_cmds.join(", ")
                    );
                    return 1;
                }
                if let Err(msg) = write_config_atomically(&dest, &content) {
                    let _ = writeln!(stderr, "omniline: {msg}");
                    return 1;
                }
                let _ = writeln!(stdout, "Applied preset '{label}' to {}", dest.display());
                0
            }
        },
        Command::Preview {
            cli,
            width,
            config: config_path,
            preset,
        } => {
            let config = if let Some(preset_target) = preset.as_deref() {
                match load_preset_toml(preset_target) {
                    Ok((_, _, cfg)) => cfg,
                    Err(msg) => {
                        let _ = writeln!(stderr, "omniline: {msg}");
                        return 1;
                    }
                }
            } else {
                match load_config(config_path.as_deref(), env) {
                    Ok(cfg) => cfg,
                    Err(msg) => {
                        let _ = writeln!(stderr, "omniline: {msg}");
                        return 1;
                    }
                }
            };

            let now_unix = system_time_to_unix(env.now());
            let effective_width = width.or(Some(120));
            let targets: Vec<_> = match cli {
                Some(c) => vec![c],
                None => ALL_CLIS.to_vec(),
            };

            for (idx, target) in targets.iter().enumerate() {
                if targets.len() > 1 {
                    if idx > 0 {
                        let _ = writeln!(stdout);
                    }
                    let _ = writeln!(stdout, "=== {target} ===");
                }
                let (rendered, warning) =
                    render_preview_for_cli(*target, &config, env, effective_width, now_unix);
                if let Some(msg) = warning {
                    let _ = writeln!(stderr, "omniline: {msg}");
                }
                let _ = writeln!(stdout, "{rendered}");
            }
            0
        }
        Command::Import { source } => match source {
            ImportSource::Ccstatusline {
                path,
                config: config_path,
                dry_run,
                force,
            } => {
                let (src, outcome) = match import_ccstatusline_file(path.as_deref(), env) {
                    Ok(res) => res,
                    Err(msg) => {
                        let _ = writeln!(stderr, "omniline: {msg}");
                        return 1;
                    }
                };
                for warning in &outcome.warnings {
                    let _ = writeln!(stderr, "omniline warning: {warning}");
                }
                if dry_run {
                    let _ = write!(stdout, "{}", outcome.toml);
                    return 0;
                }
                let dest = match resolve_config_path(config_path.as_deref(), env) {
                    Ok(p) => p,
                    Err(msg) => {
                        let _ = writeln!(stderr, "omniline: {msg}");
                        return 1;
                    }
                };
                let write_res = if force {
                    write_config_atomically(&dest, &outcome.toml)
                } else {
                    write_config_create_new(&dest, &outcome.toml)
                };
                if let Err(msg) = write_res {
                    let _ = writeln!(stderr, "omniline: {msg}");
                    return 1;
                }
                let _ = writeln!(
                    stdout,
                    "Imported ccstatusline config from {} to {}",
                    src.display(),
                    dest.display()
                );
                0
            }
        },
        Command::Capture { cli, output } => {
            let mut raw = String::new();
            if let Err(err) = stdin.read_to_string(&mut raw) {
                let _ = writeln!(stderr, "omniline: failed to read stdin: {err}");
                return 1;
            }
            match capture_to_disk(cli, &raw, output.as_deref(), env) {
                Ok(dest) => {
                    let _ = writeln!(
                        stdout,
                        "Captured sanitized {cli} fixture to {}",
                        dest.display()
                    );
                    0
                }
                Err(msg) => {
                    let _ = writeln!(stderr, "omniline: {msg}");
                    1
                }
            }
        }
        Command::Install {
            all,
            cli,
            dry_run,
            binary,
            import_ccstatusline,
        } => {
            let opts = InstallOptions {
                all,
                clis: cli,
                dry_run,
                binary,
                import_ccstatusline,
            };
            run_install(&opts, &mut stdin, stdout, stderr, env)
        }
        Command::Uninstall {
            all,
            cli,
            restore_backup,
            dry_run,
        } => {
            let opts = UninstallOptions {
                all,
                clis: cli,
                restore_backup,
                dry_run,
            };
            run_uninstall(&opts, stdout, stderr, env)
        }
        Command::Doctor { config } => run_doctor(config.as_deref(), stdout, stderr, env),
        Command::Edit { config } => match tui::run_interactive_edit(config.as_deref(), env) {
            Ok(()) => 0,
            Err(msg) => {
                let _ = writeln!(stderr, "omniline: {msg}");
                1
            }
        },
    }
}
