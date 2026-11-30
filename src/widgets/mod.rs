use crate::config::Config;
use crate::model::SessionSnapshot;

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
}

impl RenderedSegment {
    pub fn single(text: impl Into<String>, fg: ColorToken) -> Self {
        Self {
            spans: vec![StyledSpan::colored(text, fg)],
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

fn level_color(pct: f64, warn_threshold: f64) -> ColorToken {
    if pct >= warn_threshold {
        ColorToken::Red
    } else if pct >= 50.0 {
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

pub fn render_widget(
    name: &str,
    snapshot: &SessionSnapshot,
    config: &Config,
) -> Option<RenderedSegment> {
    match name {
        "model" => render_model(snapshot, config),
        "mode" => render_mode(snapshot, config),
        "agent_state" => render_agent_state(snapshot, config),
        "tokens" => render_tokens(snapshot, config),
        "context_bar" => render_context_bar(snapshot, config),
        _ => None,
    }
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
    Some(RenderedSegment::single(text, color))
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
    Some(RenderedSegment::single(bits.join(" · "), color))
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
    Some(RenderedSegment::single(format!("● {state}"), color))
}

fn render_tokens(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.tokens;
    if cfg.disabled {
        return None;
    }
    let ctx = snapshot.context.as_ref()?;
    let base_color = resolve_color(cfg.color.as_deref(), ColorToken::Blue);
    let mut spans = vec![StyledSpan::colored(
        format!(
            "↓{} ↑{}",
            format_tokens(ctx.total_input_tokens),
            format_tokens(ctx.total_output_tokens)
        ),
        base_color,
    )];
    if cfg.show_cache && ctx.cache_read_tokens > 0 {
        spans.push(StyledSpan::colored(
            format!(" ⚡{}", format_tokens(ctx.cache_read_tokens)),
            ColorToken::Green,
        ));
    }
    Some(RenderedSegment { spans })
}

fn render_context_bar(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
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

    if (used >= cfg.warn_threshold || ctx.exceeds_200k_tokens) && !cfg.compact_label.is_empty() {
        spans.push(StyledSpan::colored(
            format!(" {}", cfg.compact_label),
            ColorToken::Red,
        ));
    }

    Some(RenderedSegment { spans })
}
