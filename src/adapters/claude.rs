use serde_json::{Map, Value};

use crate::adapters::{get_f64, get_i64, get_obj, get_str, get_u64, parse_timestamp_val};
use crate::model::{
    CliKind, ContextWindow, ModelInfo, QuotaBucket, QuotaWindow, SessionSnapshot, WorkspacePaths,
};

pub fn parse(obj: &Map<String, Value>) -> SessionSnapshot {
    let top_effort = obj.get("effort").and_then(|v| match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Object(m) => get_str(m, "level"),
        _ => None,
    });
    let model = obj.get("model").and_then(|val| match val {
        Value::Object(m) => {
            let info = ModelInfo {
                id: get_str(m, "id"),
                display_name: get_str(m, "display_name"),
                effort: get_str(m, "effort").or_else(|| top_effort.clone()),
            };
            info.label().is_some().then_some(info)
        }
        Value::String(s) if !s.trim().is_empty() => Some(ModelInfo {
            id: Some(s.trim().to_string()),
            display_name: None,
            effort: top_effort,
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
            // Claude Code sets `exceeds_200k_tokens` as an absolute token flag even on 1M windows;
            // compact warnings for Claude rely on `used_percentage` against `warn_threshold`.
            exceeds_200k_tokens: false,
        }
    });

    let (cost_usd, cost_duration_ms) = match obj.get("cost") {
        Some(Value::Object(c)) => (
            get_f64(c, "total_cost_usd").filter(|v| *v >= 0.0),
            get_u64(c, "total_duration_ms"),
        ),
        Some(Value::Number(n)) => (n.as_f64().filter(|v| v.is_finite() && *v >= 0.0), None),
        _ => (None, None),
    };

    let session_duration_ms = cost_duration_ms.or_else(|| get_u64(obj, "session_duration_ms"));
    let session_start_unix = obj
        .get("session_start")
        .and_then(parse_timestamp_val)
        .or_else(|| get_i64(obj, "session_start_unix"));

    let quotas = parse_rate_limits(obj);
    let terminal_width = get_u64(obj, "terminal_width").and_then(|w| u16::try_from(w).ok());

    SessionSnapshot {
        cli: Some(CliKind::Claude),
        model,
        workspace,
        context,
        quotas,
        cost_usd,
        session_duration_ms,
        session_start_unix,
        agent_state: None,
        cycle_mode: None,
        sandbox_enabled: None,
        terminal_width,
        version: get_str(obj, "version"),
        transcript_path: get_str(obj, "transcript_path"),
    }
}

fn parse_rate_limits(obj: &Map<String, Value>) -> Vec<QuotaBucket> {
    let Some(limits) = get_obj(obj, "rate_limits") else {
        return Vec::new();
    };

    const BUCKETS: [(&str, &str, QuotaWindow); 2] = [
        ("five_hour", "5h", QuotaWindow::FiveHour),
        ("seven_day", "wk", QuotaWindow::Weekly),
    ];

    let mut out = Vec::new();
    for (key, label, window) in BUCKETS {
        let Some(bucket) = get_obj(limits, key) else {
            continue;
        };
        let used_fraction = if let Some(pct) = get_f64(bucket, "used_percentage") {
            (pct / 100.0).clamp(0.0, 1.0)
        } else if let Some(used) = get_f64(bucket, "used_fraction") {
            used.clamp(0.0, 1.0)
        } else if let Some(rem) = get_f64(bucket, "remaining_fraction") {
            (1.0 - rem).clamp(0.0, 1.0)
        } else {
            continue;
        };

        let reset_in_seconds = get_u64(bucket, "reset_in_seconds");
        let reset_at_unix = bucket
            .get("resets_at")
            .or_else(|| bucket.get("reset_time"))
            .and_then(parse_timestamp_val);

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
