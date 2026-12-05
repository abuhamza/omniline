use std::path::{Component, Path};

use crate::config::Config;
use crate::enrich::WorkspaceInfo;
use crate::model::{CliKind, SessionSnapshot};

mod custom;
mod session;
mod workspace;

use custom::render_custom;
use session::{
    render_agent_state, render_cli, render_context_bar, render_cost, render_mode, render_model,
    render_quota, render_session_clock, render_tokens,
};
use workspace::{render_cwd, render_git_branch, render_git_diff, render_repo, render_worktree};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorToken {
    Cyan,
    Magenta,
    Yellow,
    Gray,
    Green,
    Red,
    Blue,
    White,
    Default,
}

impl ColorToken {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "cyan" => Some(Self::Cyan),
            "magenta" | "purple" => Some(Self::Magenta),
            "yellow" => Some(Self::Yellow),
            "gray" | "grey" | "brightblack" | "dim" => Some(Self::Gray),
            "green" => Some(Self::Green),
            "red" => Some(Self::Red),
            "blue" => Some(Self::Blue),
            "white" => Some(Self::White),
            "default" => Some(Self::Default),
            _ => None,
        }
    }

    pub fn ansi_fg_code(self) -> &'static str {
        match self {
            Self::Cyan => "36",
            Self::Magenta => "35",
            Self::Yellow => "33",
            Self::Gray => "90",
            Self::Green => "32",
            Self::Red => "31",
            Self::Blue => "34",
            Self::White => "37",
            Self::Default => "39",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledSpan {
    pub text: String,
    pub fg: Option<ColorToken>,
    pub bold: bool,
}

impl StyledSpan {
    pub fn colored(text: impl Into<String>, fg: ColorToken) -> Self {
        Self {
            text: text.into(),
            fg: Some(fg),
            bold: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedSegment {
    pub spans: Vec<StyledSpan>,
    pub compact_spans: Option<Vec<StyledSpan>>,
    pub priority: u8,
}

impl RenderedSegment {
    pub fn single(text: impl Into<String>, fg: ColorToken, priority: u8) -> Self {
        Self {
            spans: vec![StyledSpan::colored(text, fg)],
            compact_spans: None,
            priority,
        }
    }
}

pub struct Icons {
    pub branch: &'static str,
    pub clock: &'static str,
    pub cache: &'static str,
    pub warn: &'static str,
}

impl Icons {
    pub fn for_config(config: &Config) -> Self {
        if config.nerd_fonts {
            Self {
                branch: "\u{e0a0}",
                clock: "\u{f017}",
                cache: "\u{f0e7}",
                warn: "\u{f071}",
            }
        } else {
            Self {
                branch: "⎇",
                clock: "⏱",
                cache: "⚡",
                warn: "⚠",
            }
        }
    }
}

pub fn format_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", (n as f64) / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", (n as f64) / 1_000.0)
    } else {
        n.to_string()
    }
}

pub fn format_duration(total_secs: u64) -> String {
    let days = total_secs / 86_400;
    let rem = total_secs % 86_400;
    let hours = rem / 3600;
    let mins = (rem % 3600) / 60;
    if days > 0 {
        format!("{days}d{hours}h")
    } else if hours > 0 {
        format!("{hours}h{mins:02}m")
    } else {
        format!("{mins}m")
    }
}

const THRESHOLD_EPS: f64 = 1e-6;

fn level_color(pct: f64, warn_threshold: f64) -> ColorToken {
    if pct + THRESHOLD_EPS >= warn_threshold {
        ColorToken::Red
    } else if pct + THRESHOLD_EPS >= 50.0 {
        ColorToken::Yellow
    } else {
        ColorToken::Green
    }
}

fn resolve_color(override_name: Option<&str>, fallback: ColorToken) -> ColorToken {
    override_name
        .and_then(ColorToken::from_name)
        .unwrap_or(fallback)
}

/// Every built-in widget name accepted in `lines`, in the order `omniline edit` lists
/// them. Documented in docs/configuration.md.
pub const BUILTIN_WIDGETS: [&str; 14] = [
    "model",
    "mode",
    "agent_state",
    "git_branch",
    "git_diff",
    "tokens",
    "quota",
    "cost",
    "session_clock",
    "context_bar",
    "repo",
    "worktree",
    "cwd",
    "cli",
];

pub fn is_builtin_widget(name: &str) -> bool {
    BUILTIN_WIDGETS.contains(&name)
}

pub fn render_widget(
    name: &str,
    snapshot: &SessionSnapshot,
    workspace: &WorkspaceInfo,
    config: &Config,
    now_unix: i64,
) -> Vec<RenderedSegment> {
    let icons = Icons::for_config(config);
    match name {
        "model" => render_model(snapshot, config).into_iter().collect(),
        "mode" => render_mode(snapshot, config).into_iter().collect(),
        "agent_state" => render_agent_state(snapshot, config).into_iter().collect(),
        "tokens" => render_tokens(snapshot, config, &icons)
            .into_iter()
            .collect(),
        "context_bar" => render_context_bar(snapshot, config, &icons)
            .into_iter()
            .collect(),
        "quota" => render_quota(snapshot, config, &icons, now_unix),
        "cost" => render_cost(snapshot, config).into_iter().collect(),
        "session_clock" => render_session_clock(snapshot, workspace, config, &icons, now_unix)
            .into_iter()
            .collect(),
        "cli" => render_cli(snapshot, config).into_iter().collect(),
        "git_branch" => render_git_branch(workspace, config, &icons)
            .into_iter()
            .collect(),
        "git_diff" => render_git_diff(workspace, config).into_iter().collect(),
        "repo" => render_repo(workspace, config).into_iter().collect(),
        "worktree" => render_worktree(workspace, config).into_iter().collect(),
        "cwd" => render_cwd(workspace, config).into_iter().collect(),
        other => {
            let custom_key = other.strip_prefix("custom.").unwrap_or(other);
            render_custom(custom_key, workspace, config)
                .into_iter()
                .collect()
        }
    }
}
