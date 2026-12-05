use std::io::Write;
use std::path::Path;
use std::time::Instant;

use serde_json::Value;
use toml_edit::DocumentMut;

use crate::config::{Config, LayoutStyle, load_config, resolve_config_path};
use crate::enrich::enrich_workspace;
use crate::env::RuntimeEnv;
use crate::install::{
    codex_provider_selection, host_config_path, is_cli_detected, is_omniline_codex_provider,
    is_owned_statusline_command, parse_command_tokens,
};
use crate::model::CliKind;
use crate::preview::{ALL_CLIS, render_preview_for_cli, sample_snapshot};
use crate::render::render_snapshot;
use crate::time_util::system_time_to_unix;

pub fn run_doctor<W: Write, E: Write>(
    explicit_config: Option<&Path>,
    stdout: &mut W,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
) -> i32 {
    let mut errors = 0usize;

    // 1. Config check
    let cfg_path = resolve_config_path(explicit_config, env).ok();
    let config = match load_config(explicit_config, env) {
        Ok(cfg) => {
            if let Some(p) = &cfg_path {
                if p.exists() {
                    let _ = writeln!(stdout, "config: ok ({})", p.display());
                } else {
                    let _ = writeln!(
                        stdout,
                        "config: using built-in defaults ({} not created yet; run 'omniline init')",
                        p.display()
                    );
                }
            }
            for cli in ALL_CLIS {
                if let Err(msg) = cfg.resolve_for_cli(Some(cli)) {
                    let _ = writeln!(stderr, "config: error in [overrides.{cli}]: {msg}");
                    errors += 1;
                }
            }
            cfg
        }
        Err(msg) => {
            let _ = writeln!(stderr, "config: error ({msg})");
            errors += 1;
            Config::default()
        }
    };

    // 2. Nerd Font note
    if matches!(config.style, LayoutStyle::Powerline | LayoutStyle::Pills) && !config.nerd_fonts {
        let _ = writeln!(
            stdout,
            "fonts: style '{}' with nerd_fonts = false (using plain Unicode fallbacks)",
            config.style.as_str()
        );
    } else if config.nerd_fonts {
        let _ = writeln!(
            stdout,
            "fonts: nerd_fonts = true (ensure your terminal emulator uses a Nerd Font)"
        );
    } else {
        let _ = writeln!(stdout, "fonts: plain Unicode mode (nerd_fonts = false)");
    }

    // 3. Per-CLI wiring diagnostics
    for cli in ALL_CLIS {
        if cli == CliKind::Gemini {
            let _ = writeln!(
                stdout,
                "cli gemini: unsupported host hook (pipe JSON into 'omniline render --cli gemini')"
            );
            continue;
        }
        let detected = is_cli_detected(cli, env);
        let Ok(path) = host_config_path(cli, env) else {
            continue;
        };
        if !detected && !path.exists() {
            let _ = writeln!(stdout, "cli {cli}: not detected");
            continue;
        }
        match inspect_cli_wiring(cli, &path, env) {
            WiringState::Configured => {
                let _ = writeln!(stdout, "cli {cli}: ok ({})", path.display());
            }
            WiringState::Codex { selected: true } => {
                let _ = writeln!(
                    stdout,
                    "cli codex: Omniline registered and selected ({})",
                    path.display()
                );
            }
            WiringState::Codex { selected: false } => {
                let _ = writeln!(
                    stdout,
                    "cli codex: Omniline registered. Select it in /statusline after restarting Codex ({})",
                    path.display()
                );
            }
            WiringState::NotConfigured => {
                let _ = writeln!(
                    stdout,
                    "cli {cli}: detected, not wired (run 'omniline install --cli {cli}')"
                );
            }
            WiringState::Issue(msg) => {
                let _ = writeln!(stderr, "cli {cli}: issue — {msg}");
                errors += 1;
            }
        }
    }

    // 4. Sample render + latency check
    let now_unix = system_time_to_unix(env.now());
    let start = Instant::now();
    let mut sample_ok = 0usize;
    for cli in ALL_CLIS {
        let (rendered, warning) = render_preview_for_cli(cli, &config, env, Some(120), now_unix);
        if let Some(msg) = warning {
            let _ = writeln!(stderr, "render {cli}: warning ({msg})");
        }
        if rendered.trim().is_empty() {
            let _ = writeln!(stderr, "render {cli}: empty output");
            errors += 1;
        } else {
            sample_ok += 1;
        }
    }
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    let avg_ms = elapsed_ms / (ALL_CLIS.len() as f64);
    let _ = writeln!(
        stdout,
        "render: {sample_ok}/{} CLIs rendered; avg latency: {avg_ms:.2} ms (sample data, no Git)",
        ALL_CLIS.len()
    );

    // 5. Live render: what a CLI pays per refresh in this workspace. Custom widgets are
    // skipped so doctor never runs shell commands from the config it is checking.
    if let Some(cwd) = env.current_dir() {
        let (mut snapshot, _) = sample_snapshot(CliKind::Claude, now_unix);
        snapshot.workspace.cwd = Some(cwd.to_string_lossy().into_owned());
        let mut live_config = config
            .resolve_for_cli(snapshot.cli)
            .unwrap_or_else(|_| config.clone());
        live_config.custom.clear();
        let start = Instant::now();
        let workspace = enrich_workspace(&snapshot, &live_config, env, now_unix);
        let _ = render_snapshot(&snapshot, &workspace, &live_config, env, now_unix);
        let live_ms = start.elapsed().as_secs_f64() * 1000.0;
        let scope = if workspace.git.is_some() {
            "includes Git; custom widgets skipped"
        } else {
            "not a Git repo; run doctor inside a project to measure Git"
        };
        let _ = writeln!(
            stdout,
            "live render: {live_ms:.1} ms in {} ({scope})",
            cwd.display()
        );
    }

    if errors > 0 { 1 } else { 0 }
}

enum WiringState {
    Configured,
    Codex { selected: bool },
    NotConfigured,
    Issue(String),
}

fn launcher_exists(exe: &str, env: &dyn RuntimeEnv) -> bool {
    let p = Path::new(exe);
    if exe.contains('/') || exe.contains('\\') || p.is_absolute() {
        p.is_file()
    } else {
        env.is_in_path(exe)
    }
}

fn inspect_cli_wiring(cli: CliKind, path: &Path, env: &dyn RuntimeEnv) -> WiringState {
    if !path.is_file() {
        return WiringState::NotConfigured;
    }
    let Ok(raw) = std::fs::read_to_string(path) else {
        return WiringState::Issue(format!("unreadable file {}", path.display()));
    };

    if cli == CliKind::Codex {
        let Ok(doc) = raw.parse::<DocumentMut>() else {
            return WiringState::Issue(format!("invalid TOML in {}", path.display()));
        };
        let Some(omniline_entry) = doc.get("mcp_servers").and_then(|s| s.get("omniline")) else {
            return WiringState::NotConfigured;
        };
        let Some(cmd) = omniline_entry.get("command").and_then(|v| v.as_str()) else {
            return WiringState::Issue(
                "mcp_servers.omniline is missing a command string".to_string(),
            );
        };
        if !launcher_exists(cmd, env) {
            return WiringState::Issue(format!(
                "configured Codex MCP launcher '{cmd}' does not exist or is not on PATH"
            ));
        }
        if omniline_entry.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
            return WiringState::Issue("mcp_servers.omniline is disabled".to_string());
        }
        let expected_args = omniline_entry
            .get("args")
            .and_then(|v| v.as_array())
            .is_some_and(|args| {
                args.get(0).and_then(|v| v.as_str()) == Some("mcp")
                    && args.get(1).and_then(|v| v.as_str()) == Some("codex")
            });
        if !expected_args {
            return WiringState::Issue(
                "mcp_servers.omniline must launch with 'mcp codex' arguments".to_string(),
            );
        }
        let feature_on = doc
            .get("features")
            .and_then(|f| f.get("tui_extensions_statusline"))
            .and_then(|v| v.as_bool())
            == Some(true);
        if !feature_on {
            return WiringState::Issue(
                "features.tui_extensions_statusline is not enabled in Codex config.toml"
                    .to_string(),
            );
        }
        return WiringState::Codex {
            selected: codex_provider_selection(&doc).is_some_and(is_omniline_codex_provider),
        };
    }

    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return WiringState::Issue(format!("invalid JSON in {}", path.display()));
    };
    let Some(sl) = val.get("statusLine") else {
        return WiringState::NotConfigured;
    };
    let Some(sl_obj) = sl.as_object() else {
        return WiringState::Issue("statusLine must be a JSON object, not a scalar".to_string());
    };
    let cmd = sl_obj.get("command").and_then(Value::as_str).unwrap_or("");
    if !is_owned_statusline_command(cmd, cli, env) {
        return WiringState::NotConfigured;
    }
    if cli == CliKind::Cursor && sl_obj.get("type").and_then(Value::as_str) != Some("command") {
        return WiringState::Issue("Cursor statusLine.type must be 'command'".to_string());
    }
    if let Some(exe) = parse_command_tokens(cmd, cli).first()
        && !launcher_exists(exe, env)
    {
        return WiringState::Issue(format!(
            "configured statusLine binary '{exe}' does not exist or is not on PATH"
        ));
    }
    if cli == CliKind::Agy && sl_obj.get("enabled").and_then(Value::as_bool) == Some(false) {
        return WiringState::Issue(
            "Antigravity statusLine.enabled is false (circuit breaker disabled — run '/statusline enable' in agy or 'omniline install --cli agy')"
                .to_string(),
        );
    }
    WiringState::Configured
}
