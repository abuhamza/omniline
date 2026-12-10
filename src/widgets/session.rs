//! Widgets fed by the CLI payload: model, mode, state, tokens, context, quota, cost, clock.

use super::*;

pub(super) fn render_cost(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.cost;
    if cfg.disabled {
        return None;
    }
    let usd = snapshot.cost_usd.filter(|v| v.is_finite() && *v >= 0.0)?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Green);
    Some(RenderedSegment::single(format!("${usd:.2}"), color, 75))
}

pub(super) fn render_session_clock(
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

pub(super) fn render_cli(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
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

pub(super) fn render_quota(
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

pub(super) fn render_model(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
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

pub(super) fn render_mode(snapshot: &SessionSnapshot, config: &Config) -> Option<RenderedSegment> {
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

pub(super) fn render_agent_state(
    snapshot: &SessionSnapshot,
    config: &Config,
) -> Option<RenderedSegment> {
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

pub(super) fn render_tokens(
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

pub(super) fn render_context_bar(
    snapshot: &SessionSnapshot,
    config: &Config,
    icons: &Icons,
) -> Option<RenderedSegment> {
    let cfg = &config.widgets.context_bar;
    if cfg.disabled {
        return None;
    }
    let ctx = snapshot.context.as_ref()?;
    let width = cfg.width.max(1);
    let base_color = resolve_color(cfg.color.as_deref(), ColorToken::Blue);
    let Some(used) = ctx.effective_used_percentage() else {
        return render_unknown_context_usage(snapshot.cli, ctx.size, width, base_color);
    };
    let filled = ((width as f64) * (used / 100.0)).round() as usize;
    let filled = filled.min(width);
    let empty = width - filled;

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

/// Hosts such as Claude Code and Codex CLI may not have context usage before the
/// first API call. Show the window size (or `–/–` in Codex when the size is also
/// unknown) rather than hiding or showing a misleading 0%.
fn render_unknown_context_usage(
    cli: Option<CliKind>,
    size: u64,
    width: usize,
    base_color: ColorToken,
) -> Option<RenderedSegment> {
    if size == 0 && cli != Some(CliKind::Codex) {
        return None;
    }
    let limit = if size > 0 {
        format_tokens(size)
    } else {
        "–".to_string()
    };
    Some(RenderedSegment {
        spans: vec![
            StyledSpan::colored("Context: [", base_color),
            StyledSpan::colored("░".repeat(width), ColorToken::Gray),
            StyledSpan::colored(format!("] –/{limit}"), base_color),
        ],
        compact_spans: Some(vec![
            StyledSpan::colored("Ctx ", base_color),
            StyledSpan::colored("–", ColorToken::Gray),
        ]),
        priority: 95,
    })
}
