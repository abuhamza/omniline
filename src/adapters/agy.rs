use serde_json::{Map, Value};

use crate::adapters::{get_bool, get_f64, get_obj, get_str, get_u64};
use crate::model::{
    CliKind, ContextWindow, ModelInfo, QuotaBucket, QuotaWindow, SessionSnapshot, WorkspacePaths,
};
use crate::time_util::parse_rfc3339_unix;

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
            active_tokens_override: None,
            exceeds_200k_tokens: exceeds_200k,
        }
    });

    let sandbox_enabled = obj.get("sandbox").and_then(|val| match val {
        Value::Object(s) => get_bool(s, "enabled"),
        Value::Bool(b) => Some(*b),
        _ => None,
    });

    let quotas = parse_quotas(obj);
    let terminal_width = get_u64(obj, "terminal_width").and_then(|w| u16::try_from(w).ok());

    SessionSnapshot {
        cli: Some(CliKind::Agy),
        model,
        workspace,
        context,
        quotas,
        cost_usd: None,
        session_duration_ms: None,
        session_start_unix: None,
        agent_state: get_str(obj, "agent_state"),
        cycle_mode: get_str(obj, "cycle_mode"),
        sandbox_enabled,
        terminal_width,
        version: get_str(obj, "version"),
        transcript_path: get_str(obj, "transcript_path"),
    }
}

fn parse_quotas(obj: &Map<String, Value>) -> Vec<QuotaBucket> {
    let Some(quota_obj) = get_obj(obj, "quota") else {
        return Vec::new();
    };

    const BUCKETS: [(&str, &str, QuotaWindow); 4] = [
        ("gemini-5h", "G 5h", QuotaWindow::FiveHour),
        ("gemini-weekly", "G wk", QuotaWindow::Weekly),
        ("3p-5h", "3P 5h", QuotaWindow::FiveHour),
        ("3p-weekly", "3P wk", QuotaWindow::Weekly),
    ];

    let mut out = Vec::new();
    for (key, label, window) in BUCKETS {
        let Some(bucket) = get_obj(quota_obj, key) else {
            continue;
        };
        let used_fraction = if let Some(rem) = get_f64(bucket, "remaining_fraction") {
            (1.0 - rem).clamp(0.0, 1.0)
        } else if let Some(used) = get_f64(bucket, "used_fraction") {
            used.clamp(0.0, 1.0)
        } else if let Some(pct) = get_f64(bucket, "used_percentage") {
            (pct / 100.0).clamp(0.0, 1.0)
        } else {
            continue;
        };

        let reset_in_seconds = get_u64(bucket, "reset_in_seconds");
        let reset_at_unix = get_str(bucket, "reset_time").and_then(|s| parse_rfc3339_unix(&s));

        out.push(QuotaBucket {
            key: key.to_string(),
            label: label.to_string(),
            window,
            used_fraction,
            reset_in_seconds,
            reset_at_unix,
        });
    }
    out
}
