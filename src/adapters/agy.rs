use serde_json::{Map, Value};

use crate::adapters::{get_bool, get_f64, get_obj, get_str, get_u64};
use crate::model::{CliKind, ContextWindow, ModelInfo, SessionSnapshot, WorkspacePaths};

pub fn parse(obj: &Map<String, Value>) -> SessionSnapshot {
    let model = obj.get("model").and_then(|val| match val {
        Value::Object(m) => {
            let info = ModelInfo {
                id: get_str(m, "id"),
                display_name: get_str(m, "display_name"),
                effort: get_str(m, "effort"),
            };
            info.label().is_some().then_some(info)
        }
        Value::String(s) if !s.trim().is_empty() => Some(ModelInfo {
            id: Some(s.trim().to_string()),
            display_name: None,
            effort: None,
        }),
        _ => None,
    });

    let cwd_fallback = get_str(obj, "cwd");
    let workspace = match get_obj(obj, "workspace") {
        Some(ws) => WorkspacePaths {
            cwd: get_str(ws, "current_dir").or(cwd_fallback),
            project_dir: get_str(ws, "project_dir"),
        },
        None => WorkspacePaths {
            cwd: cwd_fallback,
            project_dir: None,
        },
    };

    let exceeds_200k = get_bool(obj, "exceeds_200k_tokens").unwrap_or(false);
    let context = get_obj(obj, "context_window").map(|cw| {
        let cu = get_obj(cw, "current_usage");
        ContextWindow {
            size: get_u64(cw, "context_window_size").unwrap_or(0),
            used_percentage: get_f64(cw, "used_percentage").map(|p| p.clamp(0.0, 100.0)),
            total_input_tokens: get_u64(cw, "total_input_tokens").unwrap_or(0),
            total_output_tokens: get_u64(cw, "total_output_tokens").unwrap_or(0),
            current_input_tokens: cu.and_then(|u| get_u64(u, "input_tokens")).unwrap_or(0),
            cache_read_tokens: cu
                .and_then(|u| get_u64(u, "cache_read_input_tokens"))
                .unwrap_or(0),
            cache_creation_tokens: cu
                .and_then(|u| get_u64(u, "cache_creation_input_tokens"))
                .unwrap_or(0),
            exceeds_200k_tokens: exceeds_200k,
        }
    });

    let sandbox_enabled = obj.get("sandbox").and_then(|val| match val {
        Value::Object(s) => get_bool(s, "enabled"),
        Value::Bool(b) => Some(*b),
        _ => None,
    });

    let terminal_width = get_u64(obj, "terminal_width").and_then(|w| u16::try_from(w).ok());

    SessionSnapshot {
        cli: Some(CliKind::Agy),
        model,
        workspace,
        context,
        agent_state: get_str(obj, "agent_state"),
        cycle_mode: get_str(obj, "cycle_mode"),
        sandbox_enabled,
        terminal_width,
        version: get_str(obj, "version"),
        transcript_path: get_str(obj, "transcript_path"),
    }
}
