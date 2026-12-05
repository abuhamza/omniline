use std::path::Path;

use crate::config::Config;
use crate::preview::ALL_CLIS;

#[derive(Debug, Clone, Copy)]
pub struct BuiltinPreset {
    pub name: &'static str,
    pub description: &'static str,
    pub toml: &'static str,
}

const PRESET_DEFAULT: &str = r#"# omniline configuration — default preset
# Docs: https://github.com/abuhamza/omniline/blob/main/docs/configuration.md
# Themes: catppuccin | tokyo-night | nord | dracula | gruvbox | ansi
# Styles: plain | powerline | pills

theme = "catppuccin"
style = "plain"
color_depth = "auto"
nerd_fonts = false
separator = " | "
git_cache_ttl_seconds = 5

lines = [
  ["model", "mode", "agent_state", "git_branch", "git_diff", "tokens"],
  ["quota", "cost", "session_clock", "context_bar"],
  ["repo"],
]

[widgets.model]
show_effort = true

[widgets.context_bar]
width = 16
warn_threshold = 80.0
compact_label = "⚠ compact"

[widgets.quota]
warn_threshold = 90.0
resets_soon_seconds = 1800
pacing_enabled = true
"#;

const PRESET_COMPACT: &str = r#"# omniline configuration — compact single-line preset
theme = "nord"
style = "plain"
color_depth = "auto"
nerd_fonts = false
separator = " | "
git_cache_ttl_seconds = 5

lines = [
  ["model", "git_branch", "quota", "cost", "context_bar"],
]

[widgets.context_bar]
width = 10
warn_threshold = 80.0
"#;

const PRESET_POWERLINE: &str = r#"# omniline configuration — Powerline arrows preset (requires Nerd Font)
theme = "tokyo-night"
style = "powerline"
color_depth = "auto"
nerd_fonts = true
git_cache_ttl_seconds = 5

lines = [
  ["cli", "model", "git_branch", "git_diff", "tokens"],
  ["quota", "cost", "context_bar", "repo"],
]
"#;

const PRESET_MINIMAL: &str = r#"# omniline configuration — minimal essentials preset
theme = "ansi"
style = "plain"
color_depth = "auto"
nerd_fonts = false
separator = " | "
git_cache_ttl_seconds = 5

lines = [
  ["model", "git_branch", "context_bar"],
]

[widgets.model]
show_effort = false

[widgets.context_bar]
width = 12
"#;

const PRESET_DEVELOPER: &str = r#"# omniline configuration — developer multi-agent workstation preset
theme = "dracula"
style = "pills"
color_depth = "auto"
nerd_fonts = true
git_cache_ttl_seconds = 5

lines = [
  ["cli", "model", "mode", "agent_state", "git_branch", "git_diff", "tokens"],
  ["quota", "cost", "session_clock", "context_bar"],
  ["repo", "cwd"],
]

[widgets.cwd]
fish_style = true
"#;

pub const BUILTIN_PRESETS: [BuiltinPreset; 5] = [
    BuiltinPreset {
        name: "default",
        description: "Balanced 3-line telemetry with Catppuccin palette and plain separators",
        toml: PRESET_DEFAULT,
    },
    BuiltinPreset {
        name: "compact",
        description: "Dense single-line layout with Nord palette",
        toml: PRESET_COMPACT,
    },
    BuiltinPreset {
        name: "powerline",
        description: "Powerline arrow segments with Tokyo Night palette and Nerd Font icons",
        toml: PRESET_POWERLINE,
    },
    BuiltinPreset {
        name: "minimal",
        description: "Clean single-line model, branch, and context bar with ANSI palette",
        toml: PRESET_MINIMAL,
    },
    BuiltinPreset {
        name: "developer",
        description: "Full multi-agent 3-line Pill layout with Dracula palette and CLI badges",
        toml: PRESET_DEVELOPER,
    },
];

pub fn find_builtin(name: &str) -> Option<&'static BuiltinPreset> {
    BUILTIN_PRESETS
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(name.trim()))
}

/// Resolve a built-in preset name or external TOML preset file path and validate it
/// (including all per-CLI override blocks).
pub fn load_preset_toml(target: &str) -> Result<(String, String, Config), String> {
    let explicit_path = target.contains('/') || target.contains('\\') || target.ends_with(".toml");

    if !explicit_path && let Some(builtin) = find_builtin(target) {
        let cfg = validate_preset_config(builtin.toml, builtin.name)?;
        return Ok((builtin.name.to_string(), builtin.toml.to_string(), cfg));
    }

    let path = Path::new(target);
    if !path.is_file() {
        let names: Vec<&str> = BUILTIN_PRESETS.iter().map(|p| p.name).collect();
        return Err(format!(
            "unknown preset '{target}' (built-in presets: {}; or pass a valid .toml file path)",
            names.join(", ")
        ));
    }

    let raw = std::fs::read_to_string(path)
        .map_err(|err| format!("failed to read preset {}: {err}", path.display()))?;
    let cfg = validate_preset_config(&raw, &path.display().to_string())?;

    Ok((path.display().to_string(), raw, cfg))
}

fn validate_preset_config(raw: &str, label: &str) -> Result<Config, String> {
    let cfg: Config =
        toml::from_str(raw).map_err(|err| format!("invalid preset TOML in {label}: {err}"))?;
    for cli in ALL_CLIS {
        cfg.resolve_for_cli(Some(cli))
            .map_err(|err| format!("invalid preset override in {label}: {err}"))?;
    }
    Ok(cfg)
}

/// Returns names of any enabled `[custom.<name>]` shell widgets defined in the base config
/// or any per-CLI override.
pub fn find_active_custom_commands(cfg: &Config) -> Vec<String> {
    let mut names = std::collections::BTreeSet::new();
    let collect = |c: &Config, out: &mut std::collections::BTreeSet<String>| {
        for (name, widget) in &c.custom {
            let has_shell = !widget.command.trim().is_empty()
                || widget.when.as_deref().is_some_and(|w| !w.trim().is_empty());
            if !widget.disabled && has_shell {
                out.insert(name.clone());
            }
        }
    };
    collect(cfg, &mut names);
    for cli in ALL_CLIS {
        if let Ok(resolved) = cfg.resolve_for_cli(Some(cli)) {
            collect(&resolved, &mut names);
        }
    }
    names.into_iter().collect()
}
