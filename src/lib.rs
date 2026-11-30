pub mod adapters;
pub mod cache;
pub mod cli;
pub mod config;
pub mod enrich;
pub mod env;
pub mod mcp;
pub mod model;
pub mod render;
pub mod theme;
pub mod time_util;
pub mod widgets;

use std::ffi::OsString;
use std::io::{BufRead, Write};

use clap::Parser;

use crate::adapters::{ParseOutcome, parse_payload};
use crate::cli::{Cli, Command, McpTarget};
use crate::config::{Config, load_config};
use crate::enrich::enrich_workspace;
use crate::env::RuntimeEnv;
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
    }
}
