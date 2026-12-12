use unicode_segmentation::UnicodeSegmentation;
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

    while segments.len() > 1 && total_line_width(segments, style, separator) > max_width {
        let drop_idx = segments
            .iter()
            .enumerate()
            .min_by_key(|(idx, s)| (s.priority, usize::MAX - *idx))
            .map(|(idx, _)| idx)
            .unwrap_or(segments.len() - 1);
        segments.remove(drop_idx);
    }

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
    let joined: String = spans.iter().map(|s| s.text.as_str()).collect();
    if UnicodeWidthStr::width(joined.as_str()) <= max_cols {
        return;
    }

    let reserve_ellipsis = max_cols > 1;
    let target = if reserve_ellipsis {
        max_cols - 1
    } else {
        max_cols
    };
    let first_style = spans
        .iter()
        .find(|s| !s.text.is_empty())
        .map(|s| (s.fg, s.bold));

    let mut used_cols = 0usize;
    let mut cut_byte = 0usize;
    for (idx, grapheme) in joined.grapheme_indices(true) {
        let w = UnicodeWidthStr::width(grapheme);
        if used_cols + w > target || (w == 0 && used_cols == target) {
            break;
        }
        used_cols += w;
        cut_byte = idx + grapheme.len();
    }
    while cut_byte > 0 && UnicodeWidthStr::width(&joined[..cut_byte]) > target {
        cut_byte = joined[..cut_byte]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(idx, _)| idx);
    }

    let mut remaining = cut_byte;
    let mut out: Vec<StyledSpan> = Vec::new();
    for mut span in spans.drain(..) {
        if remaining == 0 {
            break;
        }
        if span.text.is_empty() {
            continue;
        }
        if span.text.len() <= remaining {
            remaining -= span.text.len();
            out.push(span);
        } else {
            span.text.truncate(remaining);
            out.push(span);
            break;
        }
    }

    if reserve_ellipsis {
        if let Some(last) = out.last_mut() {
            last.text.push('…');
        } else if let Some((fg, bold)) = first_style {
            out.push(StyledSpan {
                text: "…".to_string(),
                fg,
                bold,
            });
        } else {
            out.push(StyledSpan::colored("…", ColorToken::Default));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn joined_text(spans: &[StyledSpan]) -> String {
        spans.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn truncate_spans_never_allows_later_span_after_earlier_span_stops_fitting() {
        let mut wide_cjk = vec![
            StyledSpan::colored("漢", ColorToken::Cyan),
            StyledSpan::colored("XY", ColorToken::Gray),
        ];
        truncate_spans(&mut wide_cjk, 2);
        assert_eq!(joined_text(&wide_cjk), "…");

        let mut wide_flag = vec![
            StyledSpan::colored("🇫🇷", ColorToken::Cyan),
            StyledSpan::colored("XY", ColorToken::Gray),
        ];
        truncate_spans(&mut wide_flag, 2);
        assert_eq!(joined_text(&wide_flag), "…");
    }

    #[test]
    fn truncate_spans_keeps_grapheme_clusters_intact_across_span_boundaries() {
        let mut split_sun_narrow = vec![
            StyledSpan::colored("\u{2600}", ColorToken::Cyan),
            StyledSpan::colored("\u{fe0f}XY", ColorToken::Yellow),
        ];
        truncate_spans(&mut split_sun_narrow, 2);
        assert_eq!(joined_text(&split_sun_narrow), "…");

        let mut split_sun_fit = vec![
            StyledSpan::colored("\u{2600}", ColorToken::Cyan),
            StyledSpan::colored("\u{fe0f}XY", ColorToken::Yellow),
        ];
        truncate_spans(&mut split_sun_fit, 3);
        assert_eq!(joined_text(&split_sun_fit), "\u{2600}\u{fe0f}…");
        assert!(segment_width(&split_sun_fit) <= 3);
    }
}
