use serde_json::{Value, json};

use crate::config::{Config, LayoutStyle};
use crate::enrich::WorkspaceInfo;
use crate::env::RuntimeEnv;
use crate::model::SessionSnapshot;
use crate::render::{fallback_spans, layout_segments, sanitize_display_text, statusline_width};
use crate::theme::{EffectiveColorDepth, resolve_color_depth};
use crate::widgets::{ColorToken, StyledSpan};

const MAX_TEXT_BYTES: usize = 16 * 1024;
const MAX_NODES: usize = 256;

pub(super) fn render(
    snapshot: &SessionSnapshot,
    workspace: &WorkspaceInfo,
    config: &Config,
    env: &dyn RuntimeEnv,
    now_unix: i64,
) -> Vec<StyledSpan> {
    let width = statusline_width(snapshot, env);
    let lines = layout_segments(
        snapshot,
        workspace,
        config,
        now_unix,
        width,
        LayoutStyle::Plain,
    );
    let separator = StyledSpan::colored(sanitize_display_text(&config.separator), ColorToken::Gray);
    let mut footer = Vec::new();
    for line in lines {
        let mut spans = Vec::new();
        for mut segment in line {
            segment.spans.retain_mut(|span| {
                span.text = sanitize_display_text(&span.text);
                !span.text.is_empty()
            });
            if segment.spans.is_empty() {
                continue;
            }
            if !spans.is_empty() {
                spans.push(separator.clone());
            }
            spans.extend(segment.spans);
        }
        if spans.is_empty() {
            continue;
        }
        if !footer.is_empty() {
            footer.push(StyledSpan::colored("\n", ColorToken::Default));
        }
        footer.extend(spans);
    }

    if footer.is_empty() {
        footer = fallback_spans("no telemetry", width);
    }
    if resolve_color_depth(config.color_depth, config.theme, env) == EffectiveColorDepth::None {
        for span in &mut footer {
            span.fg = None;
            span.bold = false;
        }
    }
    footer
}

pub(super) fn encode(spans: Vec<StyledSpan>) -> Value {
    let mut children = Vec::new();
    let mut plain = String::new();
    let mut nodes = 1;
    for mut span in spans {
        let remaining = MAX_TEXT_BYTES - plain.len();
        let truncated = span.text.len() > remaining;
        span.text.truncate(span.text.floor_char_boundary(remaining));
        plain.push_str(&span.text);
        if !span.text.is_empty() && nodes <= MAX_NODES {
            let color = span.fg.and_then(theme_color);
            if color.is_some() || span.bold {
                let mut props = serde_json::Map::new();
                if let Some(color) = color {
                    props.insert("color".into(), json!(color));
                }
                if span.bold {
                    props.insert("weight".into(), json!("bold"));
                }
                children.push(json!({ "type": "text", "props": props, "children": [span.text] }));
                nodes += 2;
            } else {
                children.push(Value::String(span.text));
                nodes += 1;
            }
        }
        if truncated {
            break;
        }
    }

    if nodes > MAX_NODES || children.iter().all(Value::is_string) {
        Value::String(plain)
    } else {
        json!({ "type": "text", "children": children })
    }
}

fn theme_color(token: ColorToken) -> Option<&'static str> {
    Some(match token {
        ColorToken::Cyan => "status-model",
        ColorToken::Magenta => "status-branch",
        ColorToken::Yellow => "yellow",
        ColorToken::Gray => "status-metadata",
        ColorToken::Green => "green",
        ColorToken::Red => "red",
        ColorToken::Blue => "status-usage",
        ColorToken::White => "primary",
        ColorToken::Default => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footer_respects_codex_node_and_utf8_limits() {
        let many_spans = vec![StyledSpan::colored("x", ColorToken::Cyan); 128];
        assert_eq!(encode(many_spans), "x".repeat(128));

        let text = "x".repeat(MAX_TEXT_BYTES - 1);
        let oversized = StyledSpan::colored(format!("{text}界"), ColorToken::Cyan);
        let bounded = encode(vec![oversized]);
        assert_eq!(bounded["children"][0]["children"][0], text);
    }
}
