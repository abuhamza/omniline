use std::path::{Component, Path};

use crate::config::Config;
use crate::enrich::WorkspaceInfo;
use crate::model::{CliKind, SessionSnapshot};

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

/// Every built-in widget name accepted in `lines`, documented in docs/configuration.md.
pub const BUILTIN_WIDGETS: [&str; 14] = [
    "model",
    "mode",
    "agent_state",
    "tokens",
    "context_bar",
    "quota",
    "cost",
    "session_clock",
    "cli",
    "git_branch",
    "git_diff",
    "repo",
    "worktree",
    "cwd",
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

fn render_custom(
    name: &str,
    workspace: &WorkspaceInfo,
    config: &Config,
) -> Option<RenderedSegment> {
    let cfg = config.custom.get(name)?;
    if cfg.disabled {
        return None;
    }
    let raw_out = workspace.custom_outputs.get(name)?;
    if raw_out.is_empty() {
        return None;
    }
    let prefix = cfg.prefix.as_deref().unwrap_or("");
    let suffix = cfg.suffix.as_deref().unwrap_or("");
    let text = format!("{prefix}{raw_out}{suffix}");
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Cyan);
    Some(RenderedSegment::single(text, color, cfg.priority))
}

fn render_cost(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.cost;
    if cfg.disabled {
        return None;
    }
    let usd = snapshot.cost_usd.filter(|v| v.is_finite() && *v >= 0.0)?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Green);
    Some(RenderedSegment::single(format!("${usd:.2}"), color, 75))
}

fn render_session_clock(
    snapshot: &SessionSnapshot,
    workspace: &WorkspaceInfo,
    config: &Config,
    icons: &Icons,
    now_unix: i64,
) -> Option<RenderedSegment> {
    let cfg = &config.widgets.session_clock;
    if cfg.disabled {
        return None;
    }
    let elapsed_secs = snapshot
        .session_duration_ms
        .map(|ms| ms / 1000)
        .or_else(|| {
            snapshot
                .session_start_unix
                .or(workspace.transcript_start_unix)
                .map(|start| now_unix.saturating_sub(start).max(0) as u64)
        })?;

    let formatted = if elapsed_secs < 60 {
        format!("{elapsed_secs}s")
    } else {
        format_duration(elapsed_secs)
    };
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Gray);
    Some(RenderedSegment::single(
        format!("{} {formatted}", icons.clock),
        color,
        35,
    ))
}

fn render_cli(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.cli;
    if cfg.disabled {
        return None;
    }
    let kind = snapshot.cli?;
    let default_color = match kind {
        CliKind::Agy => ColorToken::Cyan,
        CliKind::Claude => ColorToken::Magenta,
        CliKind::Gemini => ColorToken::Blue,
        CliKind::Codex => ColorToken::Green,
        CliKind::Cursor => ColorToken::White,
    };
    let color = resolve_color(cfg.color.as_deref(), default_color);
    Some(RenderedSegment::single(format!("[{kind}]"), color, 85))
}

fn render_git_branch(
    workspace: &WorkspaceInfo,
    config: &Config,
    icons: &Icons,
) -> Option<RenderedSegment> {
    let cfg = &config.widgets.git_branch;
    if cfg.disabled {
        return None;
    }
    let git = workspace.git.as_ref()?;
    let branch = git.branch.as_deref().filter(|b| !b.is_empty())?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Magenta);
    let mut spans = vec![StyledSpan::colored(
        format!("{} {branch}", icons.branch),
        color,
    )];
    if git.ahead > 0 {
        spans.push(StyledSpan::colored(
            format!(" ↑{}", git.ahead),
            ColorToken::Green,
        ));
    }
    if git.behind > 0 {
        spans.push(StyledSpan::colored(
            format!(" ↓{}", git.behind),
            ColorToken::Red,
        ));
    }
    let compact_spans = Some(vec![StyledSpan::colored(
        format!("{} {branch}", icons.branch),
        color,
    )]);
    Some(RenderedSegment {
        spans,
        compact_spans,
        priority: 80,
    })
}

fn render_git_diff(workspace: &WorkspaceInfo, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.git_diff;
    if cfg.disabled {
        return None;
    }
    let git = workspace.git.as_ref()?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Yellow);
    if git.insertions > 0 || git.deletions > 0 {
        Some(RenderedSegment::single(
            format!("(+{},-{})", git.insertions, git.deletions),
            color,
            60,
        ))
    } else if git.untracked > 0 {
        Some(RenderedSegment::single(
            format!("?{}", git.untracked),
            color,
            60,
        ))
    } else if git.dirty {
        Some(RenderedSegment::single("*", color, 60))
    } else {
        None
    }
}

fn render_repo(workspace: &WorkspaceInfo, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.repo;
    if cfg.disabled {
        return None;
    }
    let git = workspace.git.as_ref()?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::White);
    let mut spans = vec![StyledSpan::colored(git.repo_name.clone(), color)];
    let mut compact_spans = None;
    if let Some(wt) = git.worktree_name.as_deref().filter(|s| !s.is_empty()) {
        spans.push(StyledSpan::colored(" › ", ColorToken::Gray));
        spans.push(StyledSpan::colored(
            format!("worktree: {wt}"),
            ColorToken::Magenta,
        ));
        compact_spans = Some(vec![
            StyledSpan::colored(git.repo_name.clone(), color),
            StyledSpan::colored(format!(" › {wt}"), ColorToken::Magenta),
        ]);
    }
    Some(RenderedSegment {
        spans,
        compact_spans,
        priority: 65,
    })
}

fn render_worktree(workspace: &WorkspaceInfo, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.worktree;
    if cfg.disabled {
        return None;
    }
    let git = workspace.git.as_ref()?;
    let wt = git.worktree_name.as_deref().filter(|s| !s.is_empty())?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Magenta);
    Some(RenderedSegment {
        spans: vec![StyledSpan::colored(format!("worktree: {wt}"), color)],
        compact_spans: Some(vec![StyledSpan::colored(wt.to_string(), color)]),
        priority: 30,
    })
}

fn render_cwd(workspace: &WorkspaceInfo, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.cwd;
    if cfg.disabled {
        return None;
    }
    let cwd = workspace.cwd.as_deref()?;
    let formatted = format_cwd(cwd, workspace.home_dir.as_deref(), cfg.fish_style);
    if formatted.is_empty() {
        return None;
    }
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Cyan);
    let compact = cwd
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(|base| vec![StyledSpan::colored(base.to_string(), color)]);
    Some(RenderedSegment {
        spans: vec![StyledSpan::colored(formatted, color)],
        compact_spans: compact,
        priority: 65,
    })
}

fn format_cwd(cwd: &Path, home: Option<&Path>, fish_style: bool) -> String {
    if let Some(h) = home
        && let Ok(stripped) = cwd.strip_prefix(h)
    {
        let parts = collect_normal_components(stripped);
        if parts.is_empty() {
            return "~".to_string();
        }
        return format!("~/{}", join_path_parts(&parts, fish_style));
    }

    let mut prefix = String::new();
    let mut has_root = false;
    let mut parts = Vec::new();
    for comp in cwd.components() {
        match comp {
            Component::Prefix(p) => {
                prefix.push_str(&p.as_os_str().to_string_lossy());
            }
            Component::RootDir => {
                has_root = true;
            }
            Component::Normal(seg) => {
                parts.push(seg.to_string_lossy().into_owned());
            }
            Component::CurDir => parts.push(".".to_string()),
            Component::ParentDir => parts.push("..".to_string()),
        }
    }

    let root = if has_root {
        format!("{prefix}/")
    } else {
        prefix
    };

    if parts.is_empty() {
        return if root.is_empty() {
            cwd.display().to_string()
        } else {
            root
        };
    }

    format!("{root}{}", join_path_parts(&parts, fish_style))
}

fn collect_normal_components(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

fn join_path_parts(parts: &[String], fish_style: bool) -> String {
    let last_idx = parts.len().saturating_sub(1);
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            if !fish_style || i == last_idx || part == "." || part == ".." {
                part.clone()
            } else {
                shorten_segment(part)
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn shorten_segment(seg: &str) -> String {
    let mut chars = seg.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if first == '.'
        && let Some(second) = chars.next()
    {
        format!(".{second}")
    } else {
        first.to_string()
    }
}

fn render_quota(
    snapshot: &SessionSnapshot,
    config: &Config,
    icons: &Icons,
    now_unix: i64,
) -> Vec<RenderedSegment> {
    let cfg = &config.widgets.quota;
    if cfg.disabled || snapshot.quotas.is_empty() {
        return Vec::new();
    }

    let label_color = resolve_color(cfg.color.as_deref(), ColorToken::White);
    let mut segments = Vec::with_capacity(snapshot.quotas.len());

    for (idx, bucket) in snapshot.quotas.iter().enumerate() {
        // Earlier buckets (e.g. primary 5h) keep slightly higher priority than later buckets
        let priority = 90u8.saturating_sub((idx * 4) as u8);

        // The window rolled over since the CLI reported usage: the percentage is stale.
        if bucket
            .reset_at_unix
            .is_some_and(|reset_at| reset_at <= now_unix)
        {
            segments.push(RenderedSegment {
                spans: vec![
                    StyledSpan::colored(format!("{} ", bucket.label), label_color),
                    StyledSpan::colored("reset", ColorToken::Gray),
                ],
                compact_spans: None,
                priority,
            });
            continue;
        }

        let used_pct = (bucket.used_fraction * 100.0).clamp(0.0, 100.0);
        let remaining = bucket.remaining_seconds(now_unix);
        let is_warn = used_pct + THRESHOLD_EPS >= cfg.warn_threshold;
        let resets_soon =
            is_warn && remaining.is_some_and(|secs| secs > 0 && secs <= cfg.resets_soon_seconds);

        let over_pace = if cfg.pacing_enabled {
            bucket.over_pace_ratio(
                now_unix,
                cfg.pacing_ratio_threshold,
                (cfg.pacing_min_used / 100.0).clamp(0.0, 1.0),
                (cfg.pacing_margin / 100.0).clamp(0.0, 1.0),
            )
        } else {
            None
        };

        let pct_color = level_color(used_pct, 80.0);
        let mut spans = Vec::new();
        if is_warn {
            spans.push(StyledSpan::colored(
                format!("{} ", icons.warn),
                ColorToken::Red,
            ));
        }
        spans.push(StyledSpan::colored(
            format!("{} ", bucket.label),
            label_color,
        ));
        spans.push(StyledSpan::colored(format!("{used_pct:.0}%"), pct_color));
        if let Some(secs) = remaining {
            spans.push(StyledSpan::colored(
                format!(" ↻{}", format_duration(secs)),
                ColorToken::Gray,
            ));
        }
        if let Some(ratio) = over_pace
            && !cfg.pace_label.is_empty()
        {
            let pace_color = if ratio >= 2.0 {
                ColorToken::Red
            } else {
                ColorToken::Yellow
            };
            spans.push(StyledSpan::colored(
                format!(" {}", cfg.pace_label),
                pace_color,
            ));
        }
        if resets_soon {
            spans.push(StyledSpan::colored(" (resets soon)", ColorToken::Green));
        }

        let mut compact = Vec::new();
        if is_warn {
            compact.push(StyledSpan::colored(
                format!("{} ", icons.warn),
                ColorToken::Red,
            ));
        }
        compact.push(StyledSpan::colored(
            format!("{} ", bucket.label),
            label_color,
        ));
        compact.push(StyledSpan::colored(format!("{used_pct:.0}%"), pct_color));

        segments.push(RenderedSegment {
            spans,
            compact_spans: Some(compact),
            priority,
        });
    }

    segments
}

fn render_model(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.model;
    if cfg.disabled {
        return None;
    }
    let model = snapshot.model.as_ref()?;
    let label = model.label()?;
    let mut text = label.to_string();
    if cfg.show_effort
        && let Some(effort) = model.effort.as_deref().filter(|s| !s.is_empty())
        && !label
            .to_ascii_lowercase()
            .contains(&effort.to_ascii_lowercase())
    {
        text.push_str(&format!(" ({effort})"));
    }
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Cyan);
    let compact_label = label
        .split(" (")
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != text);
    Some(RenderedSegment {
        spans: vec![StyledSpan::colored(text, color)],
        compact_spans: compact_label.map(|s| vec![StyledSpan::colored(s.to_string(), color)]),
        priority: 100,
    })
}

fn render_mode(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.mode;
    if cfg.disabled {
        return None;
    }
    let mut bits: Vec<&str> = Vec::new();
    if let Some(cycle) = snapshot.cycle_mode.as_deref().filter(|s| !s.is_empty()) {
        bits.push(cycle);
    }
    if cfg.show_sandbox && snapshot.sandbox_enabled == Some(true) {
        bits.push("sandbox");
    }
    if bits.is_empty() {
        return None;
    }
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Gray);
    Some(RenderedSegment::single(bits.join(" · "), color, 40))
}

fn render_agent_state(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.agent_state;
    if cfg.disabled {
        return None;
    }
    let state = snapshot.agent_state.as_deref().filter(|s| !s.is_empty())?;
    if cfg.hide_when_idle && state.eq_ignore_ascii_case("idle") {
        return None;
    }
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Yellow);
    Some(RenderedSegment::single(format!("● {state}"), color, 70))
}

fn render_tokens(
    snapshot: &SessionSnapshot,
    config: &Config,
    icons: &Icons,
) -> Option<RenderedSegment> {
    let cfg = &config.widgets.tokens;
    // Cursor's statusline payload has no cumulative input token count.
    if cfg.disabled || snapshot.cli == Some(CliKind::Cursor) {
        return None;
    }
    let ctx = snapshot.context.as_ref()?;
    let base_color = resolve_color(cfg.color.as_deref(), ColorToken::Blue);
    let base_text = format!(
        "↓{} ↑{}",
        format_tokens(ctx.total_input_tokens),
        format_tokens(ctx.total_output_tokens)
    );
    let mut spans = vec![StyledSpan::colored(base_text.clone(), base_color)];
    let mut compact = None;
    if cfg.show_cache && ctx.cache_read_tokens > 0 {
        spans.push(StyledSpan::colored(
            format!(" {}{}", icons.cache, format_tokens(ctx.cache_read_tokens)),
            ColorToken::Green,
        ));
        compact = Some(vec![StyledSpan::colored(base_text, base_color)]);
    }
    Some(RenderedSegment {
        spans,
        compact_spans: compact,
        priority: 50,
    })
}

fn render_context_bar(
    snapshot: &SessionSnapshot,
    config: &Config,
    icons: &Icons,
) -> Option<RenderedSegment> {
    let cfg = &config.widgets.context_bar;
    if cfg.disabled {
        return None;
    }
    let ctx = snapshot.context.as_ref()?;
    let used = ctx.effective_used_percentage()?;
    let width = cfg.width.max(1);
    let filled = ((width as f64) * (used / 100.0)).round() as usize;
    let filled = filled.min(width);
    let empty = width - filled;

    let base_color = resolve_color(cfg.color.as_deref(), ColorToken::Blue);
    let bar_color = level_color(used, cfg.warn_threshold);

    let mut spans = vec![
        StyledSpan::colored("Context: [", base_color),
        StyledSpan::colored("█".repeat(filled), bar_color),
        StyledSpan::colored("░".repeat(empty), ColorToken::Gray),
        StyledSpan::colored(
            format!(
                "] {}/{} ({:.0}%)",
                format_tokens(ctx.active_context_tokens()),
                format_tokens(ctx.size),
                used
            ),
            base_color,
        ),
    ];

    let needs_warn = used + THRESHOLD_EPS >= cfg.warn_threshold || ctx.exceeds_200k_tokens;
    let warn_text = if cfg.compact_label == "⚠ compact" && config.nerd_fonts {
        format!("{} compact", icons.warn)
    } else {
        cfg.compact_label.clone()
    };
    if needs_warn && !warn_text.is_empty() {
        spans.push(StyledSpan::colored(
            format!(" {warn_text}"),
            ColorToken::Red,
        ));
    }

    let mut compact_spans = vec![
        StyledSpan::colored("Ctx ", base_color),
        StyledSpan::colored(format!("{used:.0}%"), bar_color),
    ];
    if needs_warn && !warn_text.is_empty() {
        compact_spans.push(StyledSpan::colored(
            format!(" {}", icons.warn),
            ColorToken::Red,
        ));
    }

    Some(RenderedSegment {
        spans,
        compact_spans: Some(compact_spans),
        priority: 95,
    })
}
