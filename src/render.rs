use unicode_width::UnicodeWidthStr;

use crate::config::{Config, LayoutStyle};
use crate::enrich::WorkspaceInfo;
use crate::env::RuntimeEnv;
use crate::model::SessionSnapshot;
use crate::theme::{
    EffectiveColorDepth, Rgb, ThemePalette, format_bg_rgb_sgr, format_fg_rgb_sgr, format_fg_sgr,
    resolve_color_depth,
};
use crate::widgets::{ColorToken, RenderedSegment, StyledSpan, render_widget};

const ANSI_RESET: &str = "\x1b[0m";

pub fn render_snapshot(
    snapshot: &SessionSnapshot,
    workspace: &WorkspaceInfo,
    config: &Config,
    env: &dyn RuntimeEnv,
    now_unix: i64,
) -> String {
    let depth = resolve_color_depth(config.color_depth, config.theme, env);
    let palette = config.theme.palette();
    let max_width = statusline_width(snapshot, env);
    let style = effective_style_for_width(config.style, max_width);

    let mut rendered_lines = Vec::new();
    for segments in layout_segments(snapshot, workspace, config, now_unix, max_width, style) {
        let line = match style {
            LayoutStyle::Plain => render_plain_line(&segments, config, &palette, depth),
            LayoutStyle::Powerline => render_powerline_line(&segments, config, &palette, depth),
            LayoutStyle::Pills => render_pills_line(&segments, config, &palette, depth),
        };
        if !line.is_empty() {
            rendered_lines.push(line);
        }
    }

    if rendered_lines.is_empty() {
        return render_fallback_styled("no telemetry", config, env, max_width);
    }

    rendered_lines.join("\n")
}

pub(crate) fn statusline_width(snapshot: &SessionSnapshot, env: &dyn RuntimeEnv) -> Option<usize> {
    snapshot
        .terminal_width
        .or_else(|| {
            env.env_var("COLUMNS")
                .and_then(|c| c.trim().parse::<u16>().ok())
                .filter(|&w| w > 0)
        })
        .map(usize::from)
}

pub(crate) fn layout_segments(
    snapshot: &SessionSnapshot,
    workspace: &WorkspaceInfo,
    config: &Config,
    now_unix: i64,
    max_width: Option<usize>,
    style: LayoutStyle,
) -> Vec<Vec<RenderedSegment>> {
    let mut lines = Vec::new();
    for widgets in &config.lines {
        let mut segments: Vec<_> = widgets
            .iter()
            .flat_map(|name| render_widget(name, snapshot, workspace, config, now_unix))
            .collect();
        if let Some(limit) = max_width {
            fit_segments_to_width(&mut segments, limit, style, &config.separator);
        }
        if !segments.is_empty() {
            lines.push(segments);
        }
    }
    lines
}

pub fn render_fallback_styled(
    reason: &str,
    config: &Config,
    env: &dyn RuntimeEnv,
    max_width: Option<usize>,
) -> String {
    let depth = resolve_color_depth(config.color_depth, config.theme, env);
    let palette = config.theme.palette();
    let spans = fallback_spans(reason, max_width);
    let mut out = String::new();
    for span in &spans {
        emit_span(&mut out, span, None, &palette, depth);
    }
    out
}

pub(crate) fn fallback_spans(reason: &str, max_width: Option<usize>) -> Vec<StyledSpan> {
    let mut spans = vec![StyledSpan::colored(
        format!("omniline ({reason})"),
        ColorToken::Gray,
    )];
    if let Some(limit) = max_width {
        truncate_spans(&mut spans, limit);
    }
    spans
}

fn effective_style_for_width(style: LayoutStyle, max_width: Option<usize>) -> LayoutStyle {
    let Some(limit) = max_width else {
        return style;
    };
    let min_chrome_plus_char = match style {
        LayoutStyle::Plain => 0,
        LayoutStyle::Powerline => 4,
        LayoutStyle::Pills => 5,
    };
    if limit < min_chrome_plus_char {
        LayoutStyle::Plain
    } else {
        style
    }
}

fn segment_width(spans: &[StyledSpan]) -> usize {
    let joined: String = spans.iter().map(|s| s.text.as_str()).collect();
    UnicodeWidthStr::width(joined.as_str())
}

fn total_line_width(segments: &[RenderedSegment], style: LayoutStyle, separator: &str) -> usize {
    if segments.is_empty() {
        return 0;
    }
    let content: usize = segments.iter().map(|s| segment_width(&s.spans)).sum();
    let count = segments.len();
    match style {
        LayoutStyle::Plain => {
            let sep_w = UnicodeWidthStr::width(separator);
            content + sep_w * count.saturating_sub(1)
        }
        LayoutStyle::Powerline => content + count * 3,
        LayoutStyle::Pills => content + count * 4 + count.saturating_sub(1),
    }
}

fn fit_segments_to_width(
    segments: &mut Vec<RenderedSegment>,
    max_width: usize,
    style: LayoutStyle,
    separator: &str,
) {
    if max_width == 0 {
        segments.clear();
        return;
    }

    // Phase 1: shorten lower-priority segments to compact form (right-to-left tie-break).
    while total_line_width(segments, style, separator) > max_width {
        let candidate = segments
            .iter()
            .enumerate()
            .filter(|(_, s)| s.compact_spans.is_some())
            .min_by_key(|(idx, s)| (s.priority, usize::MAX - *idx))
            .map(|(idx, _)| idx);

        let Some(idx) = candidate else {
            break;
        };
        if let Some(compact) = segments[idx].compact_spans.take()
            && segment_width(&compact) < segment_width(&segments[idx].spans)
        {
            segments[idx].spans = compact;
        }
    }

    // Phase 2: drop lowest-priority segments while more than one remains.
    while segments.len() > 1 && total_line_width(segments, style, separator) > max_width {
        let drop_idx = segments
            .iter()
            .enumerate()
            .min_by_key(|(idx, s)| (s.priority, usize::MAX - *idx))
            .map(|(idx, _)| idx)
            .unwrap_or(segments.len() - 1);
        segments.remove(drop_idx);
    }

    // Phase 3: if the final remaining segment still exceeds max_width, truncate its text to fit.
    if segments.len() == 1 && total_line_width(segments, style, separator) > max_width {
        let overhead =
            total_line_width(segments, style, separator) - segment_width(&segments[0].spans);
        let available = max_width.saturating_sub(overhead);
        truncate_spans(&mut segments[0].spans, available);
    }
}

fn truncate_spans(spans: &mut Vec<StyledSpan>, max_cols: usize) {
    if max_cols == 0 {
        spans.clear();
        return;
    }
    if segment_width(spans) <= max_cols {
        return;
    }

    let reserve_ellipsis = max_cols > 1;
    let target = if reserve_ellipsis {
        max_cols - 1
    } else {
        max_cols
    };

    // Build prefix measuring whole-string display width via `UnicodeWidthStr::width`
    // so emoji variation selectors and combining sequences match the fit check exactly.
    let mut accumulated = String::new();
    let mut out: Vec<StyledSpan> = Vec::new();

    for span in spans.drain(..) {
        let mut kept = String::new();
        for ch in span.text.chars() {
            let mut candidate = accumulated.clone();
            candidate.push(ch);
            if UnicodeWidthStr::width(candidate.as_str()) > target {
                break;
            }
            accumulated = candidate;
            kept.push(ch);
        }
        if !kept.is_empty() {
            out.push(StyledSpan {
                text: kept,
                fg: span.fg,
                bold: span.bold,
            });
        }
        if UnicodeWidthStr::width(accumulated.as_str()) >= target {
            break;
        }
    }

    // Strip any trailing dangling joiner so ellipsis never fuses with a partial sequence.
    while let Some(last) = out.last_mut() {
        if last.text.ends_with('\u{200d}') {
            last.text.pop();
            if last.text.is_empty() {
                out.pop();
            }
        } else {
            break;
        }
    }

    if reserve_ellipsis {
        if let Some(last) = out.last_mut() {
            last.text.push('…');
        } else {
            out.push(StyledSpan::colored("…", ColorToken::Default));
        }
    }

    // Final safety clamp in case a combining mark pushed the string over `max_cols`.
    while segment_width(&out) > max_cols {
        let Some(last) = out.last_mut() else {
            break;
        };
        let had_ellipsis = reserve_ellipsis && last.text.ends_with('…');
        if had_ellipsis {
            last.text.pop();
        }
        if last.text.pop().is_none() {
            out.pop();
            continue;
        }
        if had_ellipsis {
            last.text.push('…');
        }
        if last.text.is_empty() {
            out.pop();
        }
    }

    *spans = out;
}

pub(crate) fn sanitize_display_text(text: &str) -> String {
    text.chars()
        .filter(|&c| !c.is_control() || c == ' ')
        .collect()
}

fn emit_span(
    out: &mut String,
    span: &StyledSpan,
    bg: Option<Rgb>,
    palette: &ThemePalette,
    depth: EffectiveColorDepth,
) {
    let safe_text = sanitize_display_text(&span.text);
    if safe_text.is_empty() {
        return;
    }
    if depth == EffectiveColorDepth::None {
        out.push_str(&safe_text);
        return;
    }

    let mut codes: Vec<String> = Vec::new();
    if span.bold {
        codes.push("1".to_string());
    }
    if let Some(fg_token) = span.fg
        && let Some(fg_sgr) = format_fg_sgr(fg_token, bg, palette, depth)
    {
        codes.push(fg_sgr);
    }
    if let Some(bg_rgb) = bg
        && let Some(bg_sgr) = format_bg_rgb_sgr(bg_rgb, depth)
    {
        codes.push(bg_sgr);
    }

    if codes.is_empty() {
        out.push_str(&safe_text);
    } else {
        out.push_str("\x1b[");
        out.push_str(&codes.join(";"));
        out.push('m');
        out.push_str(&safe_text);
        out.push_str(ANSI_RESET);
    }
}

fn emit_bg_space(out: &mut String, bg: Rgb, depth: EffectiveColorDepth) {
    if let Some(bg_sgr) = format_bg_rgb_sgr(bg, depth) {
        out.push_str("\x1b[");
        out.push_str(&bg_sgr);
        out.push_str("m ");
        out.push_str(ANSI_RESET);
    } else {
        out.push(' ');
    }
}

fn emit_transition(
    out: &mut String,
    glyph: &str,
    fg_rgb: Rgb,
    bg_rgb: Option<Rgb>,
    depth: EffectiveColorDepth,
) {
    if depth == EffectiveColorDepth::None {
        out.push_str(glyph);
        return;
    }
    let mut codes = Vec::new();
    if let Some(fg_sgr) = format_fg_rgb_sgr(fg_rgb, depth) {
        codes.push(fg_sgr);
    }
    if let Some(bg) = bg_rgb
        && let Some(bg_sgr) = format_bg_rgb_sgr(bg, depth)
    {
        codes.push(bg_sgr);
    }
    if codes.is_empty() {
        out.push_str(glyph);
    } else {
        out.push_str("\x1b[");
        out.push_str(&codes.join(";"));
        out.push('m');
        out.push_str(glyph);
        out.push_str(ANSI_RESET);
    }
}

fn render_plain_line(
    segments: &[RenderedSegment],
    config: &Config,
    palette: &ThemePalette,
    depth: EffectiveColorDepth,
) -> String {
    let sep = StyledSpan::colored(&config.separator, ColorToken::Gray);
    let mut out = String::new();
    for (idx, seg) in segments.iter().enumerate() {
        if idx > 0 {
            emit_span(&mut out, &sep, None, palette, depth);
        }
        for span in &seg.spans {
            emit_span(&mut out, span, None, palette, depth);
        }
    }
    out
}

fn render_powerline_line(
    segments: &[RenderedSegment],
    config: &Config,
    palette: &ThemePalette,
    depth: EffectiveColorDepth,
) -> String {
    let arrow = if config.nerd_fonts { "\u{e0b0}" } else { "▸" };
    let mut out = String::new();
    for (idx, seg) in segments.iter().enumerate() {
        let bg = palette.surface_bg(idx);
        emit_bg_space(&mut out, bg, depth);
        for span in &seg.spans {
            emit_span(&mut out, span, Some(bg), palette, depth);
        }
        emit_bg_space(&mut out, bg, depth);
        let next_bg = (idx + 1 < segments.len()).then(|| palette.surface_bg(idx + 1));
        emit_transition(&mut out, arrow, bg, next_bg, depth);
    }
    out
}

fn render_pills_line(
    segments: &[RenderedSegment],
    config: &Config,
    palette: &ThemePalette,
    depth: EffectiveColorDepth,
) -> String {
    let (left_cap, right_cap) = if config.nerd_fonts {
        ("\u{e0b6}", "\u{e0b4}")
    } else {
        ("[", "]")
    };
    let mut out = String::new();
    for (idx, seg) in segments.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let bg = palette.surface_bg(idx);
        emit_transition(&mut out, left_cap, bg, None, depth);
        emit_bg_space(&mut out, bg, depth);
        for span in &seg.spans {
            emit_span(&mut out, span, Some(bg), palette, depth);
        }
        emit_bg_space(&mut out, bg, depth);
        emit_transition(&mut out, right_cap, bg, None, depth);
    }
    out
}
