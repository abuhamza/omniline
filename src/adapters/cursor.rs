use serde_json::{Map, Value};

use crate::adapters::{get_bool, get_f64, get_obj, get_str, get_u64};
use crate::model::{CliKind, ContextWindow, ModelInfo, SessionSnapshot, WorkspacePaths};

pub fn parse(obj: &Map<String, Value>) -> SessionSnapshot {
    let model = get_obj(obj, "model").and_then(|model| {
        let effort = get_str(model, "param_summary").and_then(|summary| {
            let summary = summary
                .strip_prefix('(')
                .and_then(|inner| inner.strip_suffix(')'))
                .unwrap_or(&summary)
                .trim();
            (!summary.is_empty()).then(|| summary.to_string())
        });
        let info = ModelInfo {
            id: get_str(model, "id"),
            display_name: get_str(model, "display_name"),
            effort,
        };
        info.label().is_some().then_some(info)
    });

    let cwd = get_obj(obj, "workspace")
        .and_then(|workspace| get_str(workspace, "current_dir"))
        .or_else(|| get_str(obj, "cwd"));

    let context = get_obj(obj, "context_window").map(|window| ContextWindow {
        size: get_u64(window, "context_window_size").unwrap_or(0),
        used_percentage: get_f64(window, "used_percentage"),
        // Cursor estimates this value from context occupancy.
        active_tokens_override: get_u64(window, "total_input_tokens"),
        ..ContextWindow::default()
    });

    SessionSnapshot {
        cli: Some(CliKind::Cursor),
        model,
        workspace: WorkspacePaths {
            cwd,
            project_dir: None,
        },
        context,
        cycle_mode: get_bool(obj, "autorun")
            .filter(|&enabled| enabled)
            .map(|_| "auto-run".to_string()),
        terminal_width: get_u64(obj, "render_width_chars").and_then(|w| u16::try_from(w).ok()),
        version: get_str(obj, "version"),
        transcript_path: get_str(obj, "transcript_path"),
        ..SessionSnapshot::default()
    }
}
