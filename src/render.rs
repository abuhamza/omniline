use crate::config::Config;
use crate::enrich::WorkspaceInfo;
use crate::model::SessionSnapshot;
use crate::widgets::{ColorToken, RenderedSegment, StyledSpan, render_widget};

const ANSI_RESET: &str = "\x1b[0m";

fn emit_span(out: &mut String, span: &StyledSpan) {
    if span.text.is_empty() {
        return;
    }
    match (span.bold, span.fg) {
        (true, Some(color)) => {
            out.push_str("\x1b[1;");
            out.push_str(color.ansi_fg_code());
            out.push('m');
            out.push_str(&span.text);
            out.push_str(ANSI_RESET);
        }
        (false, Some(color)) => {
            out.push_str("\x1b[");
            out.push_str(color.ansi_fg_code());
            out.push('m');
            out.push_str(&span.text);
            out.push_str(ANSI_RESET);
        }
        (true, None) => {
            out.push_str("\x1b[1m");
            out.push_str(&span.text);
            out.push_str(ANSI_RESET);
        }
        (false, None) => {
            out.push_str(&span.text);
        }
    }
}

fn emit_segment(out: &mut String, segment: &RenderedSegment) {
    for span in &segment.spans {
        emit_span(out, span);
    }
}

pub fn render_snapshot(
    snapshot: &SessionSnapshot,
    workspace: &WorkspaceInfo,
    config: &Config,
    now_unix: i64,
) -> String {
    let sep = StyledSpan::colored(&config.separator, ColorToken::Gray);
    let mut rendered_lines = Vec::new();

    for line_widgets in &config.lines {
        let segments: Vec<RenderedSegment> = line_widgets
            .iter()
            .flat_map(|name| render_widget(name, snapshot, workspace, config, now_unix))
            .collect();
        if segments.is_empty() {
            continue;
        }
        let mut line = String::new();
        for (idx, seg) in segments.iter().enumerate() {
            if idx > 0 {
                emit_span(&mut line, &sep);
            }
            emit_segment(&mut line, seg);
        }
        rendered_lines.push(line);
    }

    if rendered_lines.is_empty() {
        return render_fallback("no telemetry");
    }

    rendered_lines.join("\n")
}

pub fn render_fallback(reason: &str) -> String {
    let mut out = String::new();
    emit_span(
        &mut out,
        &StyledSpan::colored(format!("omniline ({reason})"), ColorToken::Gray),
    );
    out
}
