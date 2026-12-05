//! Shell-command widgets defined under `[custom.<name>]`.

use super::*;

pub(super) fn render_custom(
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
