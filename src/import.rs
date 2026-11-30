use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::config::{Config, LayoutStyle};
use crate::env::RuntimeEnv;
use crate::theme::ColorDepth;
use crate::widgets::ColorToken;

#[derive(Debug)]
pub struct ImportOutcome {
    pub config: Config,
    pub toml: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CcStatuslineConfig {
    lines: Vec<Vec<CcWidget>>,
    color_level: Option<u8>,
    default_separator: Option<String>,
    git_cache_ttl_seconds: Option<u64>,
    powerline: Option<CcPowerline>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CcWidget {
    #[serde(rename = "type")]
    kind: String,
    color: Option<String>,
    character: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CcPowerline {
    enabled: bool,
}

pub fn detect_ccstatusline_config(env: &dyn RuntimeEnv) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(xdg) = env.env_var("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        candidates.push(
            PathBuf::from(xdg)
                .join("ccstatusline")
                .join("settings.json"),
        );
    }
    if let Some(home) = env.home_dir() {
        candidates.push(
            home.join(".config")
                .join("ccstatusline")
                .join("settings.json"),
        );
        candidates.push(home.join("ccstatusline-config.json"));
        candidates.push(home.join(".ccstatusline.json"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn import_ccstatusline_file(
    explicit_path: Option<&Path>,
    env: &dyn RuntimeEnv,
) -> Result<(PathBuf, ImportOutcome), String> {
    let src_path = match explicit_path {
        Some(p) => p.to_path_buf(),
        None => detect_ccstatusline_config(env).ok_or_else(|| {
            "no ccstatusline configuration found (pass --path <file.json>)".to_string()
        })?,
    };

    let raw = std::fs::read_to_string(&src_path).map_err(|err| {
        format!(
            "failed to read ccstatusline config {}: {err}",
            src_path.display()
        )
    })?;
    let outcome = import_ccstatusline_from_str(&raw)?;
    Ok((src_path, outcome))
}

pub fn import_ccstatusline_from_str(raw: &str) -> Result<ImportOutcome, String> {
    let cc: CcStatuslineConfig = serde_json::from_str(raw)
        .map_err(|err| format!("invalid ccstatusline JSON configuration: {err}"))?;

    let mut config = Config {
        lines: Vec::new(),
        ..Config::default()
    };

    if let Some(ttl) = cc.git_cache_ttl_seconds {
        config.git_cache_ttl_seconds = ttl;
    }

    if let Some(level) = cc.color_level {
        config.color_depth = match level {
            0 => ColorDepth::None,
            1 => ColorDepth::Ansi16,
            2 => ColorDepth::Ansi256,
            _ => ColorDepth::TrueColor,
        };
    }

    if cc.powerline.as_ref().is_some_and(|p| p.enabled) {
        config.style = LayoutStyle::Powerline;
        config.nerd_fonts = true;
    }

    let mut warnings = Vec::new();
    let mut warned_types = BTreeSet::new();
    let mut warned_colors = BTreeSet::new();
    let mut saw_tokens_cached = false;
    let mut saw_any_tokens = false;
    let mut chosen_sep = cc
        .default_separator
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!(" {s} "));
    let mut warned_sep_override = false;

    for raw_line in &cc.lines {
        let mut line_widgets: Vec<String> = Vec::new();
        for item in raw_line {
            let kind = item.kind.trim();
            if kind.is_empty() {
                continue;
            }
            if kind == "separator" {
                if let Some(ch) = item
                    .character
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let formatted = format!(" {ch} ");
                    match &chosen_sep {
                        None => chosen_sep = Some(formatted),
                        Some(prev) if prev != &formatted && !warned_sep_override => {
                            warned_sep_override = true;
                            warnings.push(format!(
                                "positional separator '{ch}' differs from global separator; omniline uses one global separator"
                            ));
                        }
                        _ => {}
                    }
                }
                continue;
            }

            let Some(mapped) = map_widget_type(kind) else {
                if warned_types.insert(kind.to_string()) {
                    warnings.push(format!(
                        "unsupported ccstatusline widget '{kind}' skipped during import"
                    ));
                }
                continue;
            };

            if kind == "tokens-cached" {
                saw_tokens_cached = true;
            }
            if matches!(
                kind,
                "tokens-input" | "tokens-output" | "tokens-cached" | "tokens-total"
            ) {
                saw_any_tokens = true;
            }

            if let Some(raw_color) = item
                .color
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if let Some(normalized) = normalize_cc_color(raw_color) {
                    apply_widget_color(&mut config, mapped, normalized);
                } else if warned_colors.insert(raw_color.to_string()) {
                    warnings.push(format!(
                        "unsupported ccstatusline color '{raw_color}' on widget '{kind}' fell back to theme default"
                    ));
                }
            }

            if !line_widgets.iter().any(|existing| existing == mapped) {
                line_widgets.push(mapped.to_string());
            }
        }
        if !line_widgets.is_empty() {
            config.lines.push(line_widgets);
        }
    }

    if let Some(sep) = chosen_sep {
        config.separator = sep;
    }
    if saw_any_tokens {
        config.widgets.tokens.show_cache = saw_tokens_cached;
    }

    if config.lines.is_empty() {
        config.lines = Config::default().lines;
        warnings.push(
            "no supported widgets found in ccstatusline config; fell back to default lines"
                .to_string(),
        );
    }

    let body = toml::to_string_pretty(&config)
        .map_err(|err| format!("failed to serialize imported config to TOML: {err}"))?;
    let toml = format!("# Imported from ccstatusline by omniline\n{body}");

    Ok(ImportOutcome {
        config,
        toml,
        warnings,
    })
}

fn map_widget_type(kind: &str) -> Option<&'static str> {
    match kind {
        "model" => Some("model"),
        "context-bar" | "context-length" | "context-percentage" => Some("context_bar"),
        "git-branch" => Some("git_branch"),
        "git-changes" | "git-diff" => Some("git_diff"),
        "git-root-dir" | "git-repo" => Some("repo"),
        "git-worktree" => Some("worktree"),
        "cwd" | "current-working-dir" => Some("cwd"),
        "tokens-input" | "tokens-output" | "tokens-cached" | "tokens-total" => Some("tokens"),
        "session-usage" | "weekly-usage" | "quota" => Some("quota"),
        "session-cost" | "cost" => Some("cost"),
        "session-clock" | "duration" => Some("session_clock"),
        _ => None,
    }
}

fn normalize_cc_color(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    let mapped = match lower.as_str() {
        "brightblack" | "grey" | "gray" | "dim" => "gray",
        "brightred" => "red",
        "brightgreen" => "green",
        "brightyellow" => "yellow",
        "brightblue" => "blue",
        "brightmagenta" | "purple" => "magenta",
        "brightcyan" => "cyan",
        "brightwhite" => "white",
        other => other,
    };
    ColorToken::from_name(mapped)?;
    Some(mapped.to_string())
}

fn apply_widget_color(config: &mut Config, widget: &str, color: String) {
    let slot = match widget {
        "model" => &mut config.widgets.model.color,
        "context_bar" => &mut config.widgets.context_bar.color,
        "tokens" => &mut config.widgets.tokens.color,
        "quota" => &mut config.widgets.quota.color,
        "cost" => &mut config.widgets.cost.color,
        "session_clock" => &mut config.widgets.session_clock.color,
        "git_branch" => &mut config.widgets.git_branch.color,
        "git_diff" => &mut config.widgets.git_diff.color,
        "repo" => &mut config.widgets.repo.color,
        "worktree" => &mut config.widgets.worktree.color,
        "cwd" => &mut config.widgets.cwd.color,
        _ => return,
    };
    if slot.is_none() {
        *slot = Some(color);
    }
}
