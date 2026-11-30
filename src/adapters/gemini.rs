use serde_json::{Map, Value};

use crate::adapters::{
    get_bool_any, get_f64_any, get_obj_any, get_str_any, get_u64_any, parse_timestamp_val,
};
use crate::model::{CliKind, ContextWindow, ModelInfo, SessionSnapshot, WorkspacePaths};

pub fn parse(obj: &Map<String, Value>) -> SessionSnapshot {
    let top_effort = get_str_any(obj, &["effort", "thinkingLevel", "thinking_level"]);
    let model = obj.get("model").and_then(|val| match val {
        Value::Object(m) => {
            let info = ModelInfo {
                id: get_str_any(m, &["id", "name"]),
                display_name: get_str_any(m, &["displayName", "display_name", "label"]),
                effort: get_str_any(m, &["effort", "thinkingLevel", "thinking_level"])
                    .or_else(|| top_effort.clone()),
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

    let cwd_fallback = get_str_any(obj, &["cwd", "workingDirectory", "working_directory"]);
    let workspace = match get_obj_any(obj, &["workspace"]) {
        Some(ws) => WorkspacePaths {
            cwd: get_str_any(
                ws,
                &[
                    "currentDir",
                    "current_dir",
                    "workingDirectory",
                    "working_directory",
                ],
            )
            .or(cwd_fallback),
            project_dir: get_str_any(ws, &["projectDir", "project_dir"]),
        },
        None => WorkspacePaths {
            cwd: cwd_fallback,
            project_dir: get_str_any(obj, &["projectDir", "project_dir"]),
        },
    };

    let exceeds_200k =
        get_bool_any(obj, &["exceeds_200k_tokens", "exceeds200kTokens"]).unwrap_or(false);
    let context = get_obj_any(obj, &["contextWindow", "context_window", "context"]).map(|cw| {
        let cu = get_obj_any(cw, &["currentUsage", "current_usage"]);
        ContextWindow {
            size: get_u64_any(
                cw,
                &[
                    "contextWindowSize",
                    "context_window_size",
                    "maxTokens",
                    "max_tokens",
                    "size",
                ],
            )
            .unwrap_or(0),
            used_percentage: get_f64_any(
                cw,
                &[
                    "usedPercentage",
                    "used_percentage",
                    "percentUsed",
                    "percent_used",
                ],
            )
            .map(|p| p.clamp(0.0, 100.0)),
            total_input_tokens: get_u64_any(
                cw,
                &[
                    "totalInputTokens",
                    "total_input_tokens",
                    "inputTokens",
                    "input_tokens",
                ],
            )
            .unwrap_or(0),
            total_output_tokens: get_u64_any(
                cw,
                &[
                    "totalOutputTokens",
                    "total_output_tokens",
                    "outputTokens",
                    "output_tokens",
                ],
            )
            .unwrap_or(0),
            current_input_tokens: cu
                .and_then(|u| get_u64_any(u, &["inputTokens", "input_tokens"]))
                .unwrap_or(0),
            cache_read_tokens: cu
                .and_then(|u| {
                    get_u64_any(
                        u,
                        &[
                            "cacheReadInputTokens",
                            "cache_read_input_tokens",
                            "cachedTokens",
                            "cached_tokens",
                        ],
                    )
                })
                .unwrap_or(0),
            cache_creation_tokens: cu
                .and_then(|u| {
                    get_u64_any(
                        u,
                        &["cacheCreationInputTokens", "cache_creation_input_tokens"],
                    )
                })
                .unwrap_or(0),
            active_tokens_override: None,
            exceeds_200k_tokens: exceeds_200k,
        }
    });

    let session_obj = get_obj_any(obj, &["session"]);
    let session_duration_ms = get_u64_any(obj, &["sessionDurationMs", "session_duration_ms"])
        .or_else(|| session_obj.and_then(|s| get_u64_any(s, &["durationMs", "duration_ms"])));
    let session_start_unix = ["sessionStart", "session_start", "startTime", "start_time"]
        .iter()
        .find_map(|k| obj.get(*k).and_then(parse_timestamp_val))
        .or_else(|| {
            session_obj.and_then(|s| {
                ["startTime", "start_time"]
                    .iter()
                    .find_map(|k| s.get(*k).and_then(parse_timestamp_val))
            })
        });

    let transcript_path = get_str_any(obj, &["transcriptPath", "transcript_path"]).or_else(|| {
        session_obj.and_then(|s| get_str_any(s, &["transcriptPath", "transcript_path"]))
    });

    let terminal_width =
        get_u64_any(obj, &["terminalWidth", "terminal_width"]).and_then(|w| u16::try_from(w).ok());

    SessionSnapshot {
        cli: Some(CliKind::Gemini),
        model,
        workspace,
        context,
        quotas: Vec::new(),
        cost_usd: None,
        session_duration_ms,
        session_start_unix,
        agent_state: None,
        cycle_mode: None,
        sandbox_enabled: None,
        terminal_width,
        version: get_str_any(obj, &["version", "cliVersion", "cli_version"]),
        transcript_path,
    }
}
