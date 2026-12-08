use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use serde_json::{Map, Value, json};

use crate::adapters::{
    get_bool_any, get_f64_any, get_obj_any, get_str_any, get_u64_any, parse_timestamp_val,
};
use crate::env::RuntimeEnv;
use crate::model::{
    CliKind, ContextWindow, ModelInfo, QuotaBucket, QuotaWindow, SessionSnapshot, WorkspacePaths,
};
use crate::time_util::system_time_to_unix;

const MAX_FIRST_RECORD_BYTES: usize = 256 * 1024;
const MAX_SESSION_TAIL_BYTES: u64 = 512 * 1024;
const MAX_SESSION_SCAN_ENTRIES: usize = 10_000;
const MAX_CODEX_CONFIG_BYTES: u64 = 256 * 1024;
const MAX_MODELS_CACHE_BYTES: u64 = 16 * 1024 * 1024;

type FileStamp = Option<(PathBuf, Option<SystemTime>, u64)>;

#[derive(Default, Clone)]
pub(crate) struct CodexModelCatalog {
    windows: HashMap<String, u64>,
    configured_window: Option<u64>,
}

impl CodexModelCatalog {
    pub(crate) fn load(env: &dyn RuntimeEnv) -> Self {
        let mut cache = CodexCatalogCache::default();
        (*cache.get_or_reload(env)).clone()
    }

    pub(crate) fn context_window_for(&self, model: Option<&ModelInfo>) -> Option<u64> {
        if let Some(info) = model {
            if let Some(id) = info.id.as_deref().map(str::trim).filter(|s| !s.is_empty())
                && let Some(&size) = self.windows.get(&id.to_ascii_lowercase())
            {
                return Some(size);
            }
            if let Some(name) = info
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                && let Some(&size) = self.windows.get(&name.to_ascii_lowercase())
            {
                return Some(size);
            }
        }
        self.configured_window
    }
}

#[derive(Default)]
pub(crate) struct CodexCatalogCache {
    config_stamp: FileStamp,
    configured_window: Option<u64>,
    custom_catalog_path: Option<PathBuf>,
    catalog_stamp: FileStamp,
    catalog: Arc<CodexModelCatalog>,
}

impl CodexCatalogCache {
    pub(crate) fn get_or_reload(&mut self, env: &dyn RuntimeEnv) -> Arc<CodexModelCatalog> {
        let Some(codex_home) = codex_home_dir(env) else {
            return Arc::default();
        };

        let config_path = codex_home.join("config.toml");
        let new_config_stamp = file_stamp(&config_path, MAX_CODEX_CONFIG_BYTES);
        let config_changed = new_config_stamp != self.config_stamp;
        if config_changed {
            self.config_stamp = new_config_stamp;
            if self.config_stamp.is_some() {
                let (configured_window, custom_catalog_path) =
                    read_codex_config_hints(&config_path, &codex_home, env);
                self.configured_window = configured_window;
                self.custom_catalog_path = custom_catalog_path;
            } else {
                self.configured_window = None;
                self.custom_catalog_path = None;
            }
        }

        let catalog_path = self
            .custom_catalog_path
            .clone()
            .unwrap_or_else(|| codex_home.join("models_cache.json"));
        let new_catalog_stamp = file_stamp(&catalog_path, MAX_MODELS_CACHE_BYTES);
        if !config_changed && new_catalog_stamp == self.catalog_stamp {
            return Arc::clone(&self.catalog);
        }

        self.catalog_stamp = new_catalog_stamp;
        let parsed = if self.catalog_stamp.is_some() {
            load_catalog_file(&catalog_path, self.configured_window)
        } else {
            CodexModelCatalog {
                windows: HashMap::new(),
                configured_window: self.configured_window,
            }
        };
        self.catalog = Arc::new(parsed);
        Arc::clone(&self.catalog)
    }
}

pub(crate) fn codex_home_dir(env: &dyn RuntimeEnv) -> Option<PathBuf> {
    env.env_var("CODEX_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env.home_dir().map(|h| h.join(".codex")))
}

fn file_stamp(path: &Path, max_bytes: u64) -> FileStamp {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max_bytes {
        return None;
    }
    Some((path.to_path_buf(), meta.modified().ok(), meta.len()))
}

fn read_codex_config_hints(
    path: &Path,
    codex_home: &Path,
    env: &dyn RuntimeEnv,
) -> (Option<u64>, Option<PathBuf>) {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return (None, None);
    };
    let Ok(table) = toml::from_str::<toml::Table>(&raw) else {
        return (None, None);
    };
    let configured_window = table
        .get("model_context_window")
        .and_then(toml::Value::as_integer)
        .and_then(|n| u64::try_from(n).ok())
        .filter(|&n| n > 0);
    let custom_catalog_path = table
        .get("model_catalog_json")
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|raw_path| resolve_catalog_path(raw_path, codex_home, env));
    (configured_window, custom_catalog_path)
}

fn resolve_catalog_path(raw: &str, codex_home: &Path, env: &dyn RuntimeEnv) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\"))
        && let Some(home) = env.home_dir()
    {
        return home.join(rest);
    }
    let path = PathBuf::from(raw);
    if path.is_relative() {
        codex_home.join(path)
    } else {
        path
    }
}

fn load_catalog_file(path: &Path, configured_window: Option<u64>) -> CodexModelCatalog {
    let mut catalog = CodexModelCatalog {
        windows: HashMap::new(),
        configured_window,
    };
    let Ok(bytes) = std::fs::read(path) else {
        return catalog;
    };
    let Ok(val) = serde_json::from_slice::<Value>(&bytes) else {
        return catalog;
    };
    let Some(models) = val
        .get("models")
        .and_then(Value::as_array)
        .or_else(|| val.as_array())
    else {
        return catalog;
    };

    for entry in models {
        let Some(m) = entry.as_object() else {
            continue;
        };
        let raw_window = get_u64_any(
            m,
            &["context_window", "max_context_window", "contextWindow"],
        )
        .filter(|&w| w > 0);
        let effective_pct = get_u64_any(
            m,
            &[
                "effective_context_window_percent",
                "effectiveContextWindowPercent",
            ],
        )
        .map(|p| p.clamp(1, 100))
        .unwrap_or(100);
        let Some(base) = (match (configured_window, raw_window) {
            (Some(cfg), Some(supported)) => Some(cfg.min(supported)),
            (Some(cfg), None) => Some(cfg),
            (None, Some(supported)) => Some(supported),
            (None, None) => None,
        }) else {
            continue;
        };
        let effective = base.saturating_mul(effective_pct) / 100;
        if effective == 0 {
            continue;
        }
        for key in ["slug", "id", "name"] {
            if let Some(id) = get_str_any(m, &[key]) {
                catalog.windows.insert(id.to_ascii_lowercase(), effective);
            }
        }
        for key in ["display_name", "displayName"] {
            if let Some(dn) = get_str_any(m, &[key]) {
                catalog
                    .windows
                    .entry(dn.to_ascii_lowercase())
                    .or_insert(effective);
            }
        }
    }

    catalog
}

#[derive(Default)]
pub(crate) struct LocalCodexSession {
    model_id: Option<String>,
    pub(crate) cwd: Option<String>,
    session_start_unix: Option<i64>,
    context: Option<ContextWindow>,
    quotas: Vec<QuotaBucket>,
}

pub fn parse_statusline_state(state: &Map<String, Value>, env: &dyn RuntimeEnv) -> SessionSnapshot {
    let local = load_statusline_session(
        state.get("thread").and_then(|thread| thread["id"].as_str()),
        env,
    );
    let catalog = CodexModelCatalog::load(env);
    parse_statusline_snapshot(
        state,
        &local,
        &catalog,
        Some(system_time_to_unix(env.now())),
    )
}

pub(crate) fn load_statusline_session(
    thread_id: Option<&str>,
    env: &dyn RuntimeEnv,
) -> LocalCodexSession {
    load_local_session(
        None,
        thread_id.map(str::trim).filter(|id| !id.is_empty()),
        Some(env),
    )
}

pub(crate) fn parse_statusline_snapshot(
    state: &Map<String, Value>,
    local: &LocalCodexSession,
    catalog: &CodexModelCatalog,
    fallback_start_unix: Option<i64>,
) -> SessionSnapshot {
    let thread = state.get("thread").unwrap_or(&Value::Null);
    let model = &thread["model"];
    let usage = &thread["usage"];
    let context = &usage["context"];
    let totals = &usage["total"];
    let rate_limit = state
        .get("account")
        .and_then(|account| account["rate_limits"].as_array())
        .and_then(|limits| {
            limits
                .iter()
                .find(|limit| limit["limit_id"] == "codex")
                .or_else(|| limits.first())
        });
    let args = json!({
        "thread_id": thread["id"],
        "model": {
            "id": model["id"],
            "display_name": model["display_name"],
            "reasoning_effort": model["reasoning_level"]
        },
        "cwd": thread["workspace"]["cwd"],
        "agent_state": thread["agent"]["state"],
        "approval_mode": thread["approval"]["policy"],
        "sandbox_enabled": thread["permissions"]["type"].as_str().map(|kind| kind != "disabled"),
        "cost_usd": usage["cost"]["total_cost_usd"],
        "version": state.get("app").and_then(|app| app.get("cli_version")),
        "session_start": thread
            .get("created_at")
            .or_else(|| thread.get("createdAt"))
            .or_else(|| thread.get("started_at"))
            .or_else(|| thread.get("startedAt"))
            .or_else(|| thread.get("start_time"))
            .or_else(|| thread.get("startTime")),
        "rate_limits": rate_limit.map(|limit| json!({
            "primary": limit["primary_limit"],
            "secondary": limit["secondary_limit"]
        }))
    });
    let mut snapshot = parse_with_local(args.as_object().expect("object literal"), local, None);
    if snapshot.session_duration_ms.is_none() && snapshot.session_start_unix.is_none() {
        snapshot.session_start_unix = fallback_start_unix;
    }
    let model_window_hint = model
        .as_object()
        .and_then(|m| {
            get_u64_any(
                m,
                &[
                    "context_window_size",
                    "context_window",
                    "max_context_window",
                ],
            )
        })
        .filter(|&s| s > 0)
        .or_else(|| catalog.context_window_for(snapshot.model.as_ref()));
    if context["context_window_size"].is_number()
        || context["used_percentage"].is_number()
        || context["used_tokens"].is_number()
        || totals.is_object()
    {
        let previous = snapshot.context.take();
        let size = context["context_window_size"]
            .as_u64()
            .or_else(|| previous.as_ref().map(|ctx| ctx.size))
            .filter(|&s| s > 0)
            .or(model_window_hint)
            .unwrap_or_default();
        let active = context["used_tokens"]
            .as_u64()
            .or_else(|| previous.as_ref().and_then(|ctx| ctx.active_tokens_override));
        snapshot.context = Some(ContextWindow {
            size,
            used_percentage: context["used_percentage"]
                .as_f64()
                .map(|pct| pct.clamp(0.0, 100.0)),
            total_input_tokens: totals["total_input_tokens"]
                .as_u64()
                .or_else(|| previous.as_ref().map(|ctx| ctx.total_input_tokens))
                .unwrap_or_default(),
            total_output_tokens: totals["output_tokens"]
                .as_u64()
                .or_else(|| previous.as_ref().map(|ctx| ctx.total_output_tokens))
                .unwrap_or_default(),
            current_input_tokens: active.unwrap_or_default(),
            cache_read_tokens: totals["cache_read_input_tokens"]
                .as_u64()
                .or_else(|| previous.as_ref().map(|ctx| ctx.cache_read_tokens))
                .unwrap_or_default(),
            cache_creation_tokens: totals["cache_write_input_tokens"]
                .as_u64()
                .unwrap_or_default(),
            active_tokens_override: Some(active.unwrap_or_default()),
            exceeds_200k_tokens: false,
        });
    }
    match &mut snapshot.context {
        Some(ctx) if ctx.size == 0 => {
            ctx.size = model_window_hint.unwrap_or(0);
        }
        None => {
            snapshot.context = Some(ContextWindow {
                size: model_window_hint.unwrap_or(0),
                ..ContextWindow::default()
            });
        }
        Some(_) => {}
    }
    snapshot
}

pub fn parse(obj: &Map<String, Value>, env: Option<&dyn RuntimeEnv>) -> SessionSnapshot {
    let session_id = get_str_any(obj, &["session_id", "sessionId", "thread_id", "threadId"]);
    let explicit_session_path = get_str_any(
        obj,
        &[
            "session_path",
            "sessionPath",
            "transcript_path",
            "transcriptPath",
        ],
    );

    let local = load_local_session(explicit_session_path.as_deref(), session_id.as_deref(), env);
    parse_with_local(obj, &local, explicit_session_path)
}

fn parse_with_local(
    obj: &Map<String, Value>,
    local: &LocalCodexSession,
    transcript_path: Option<String>,
) -> SessionSnapshot {
    let top_effort = get_str_any(
        obj,
        &["reasoning_effort", "reasoningEffort", "effort", "reasoning"],
    );
    let mut model = obj.get("model").and_then(|val| match val {
        Value::Object(m) => {
            let info = ModelInfo {
                id: get_str_any(m, &["id", "name", "slug"]),
                display_name: get_str_any(m, &["display_name", "displayName"]),
                effort: get_str_any(m, &["effort", "reasoning_effort", "reasoningEffort"])
                    .or_else(|| top_effort.clone()),
            };
            info.label().is_some().then_some(info)
        }
        Value::String(s) if !s.trim().is_empty() => Some(ModelInfo {
            id: Some(s.trim().to_string()),
            display_name: None,
            effort: top_effort.clone(),
        }),
        _ => None,
    });

    if model.is_none()
        && let Some(local_model) = &local.model_id
    {
        model = Some(ModelInfo {
            id: Some(local_model.clone()),
            display_name: None,
            effort: top_effort,
        });
    }

    let cwd_fallback = get_str_any(obj, &["cwd", "working_directory", "workingDirectory"])
        .or_else(|| local.cwd.clone());
    let workspace = match get_obj_any(obj, &["workspace"]) {
        Some(ws) => WorkspacePaths {
            cwd: get_str_any(ws, &["current_dir", "currentDir", "cwd"]).or(cwd_fallback),
            project_dir: get_str_any(ws, &["project_dir", "projectDir"]),
        },
        None => WorkspacePaths {
            cwd: cwd_fallback,
            project_dir: None,
        },
    };

    let context = parse_context_from_args(obj).or_else(|| local.context.clone());

    let mut quotas = parse_codex_rate_limits(obj);
    if quotas.is_empty() {
        quotas.clone_from(&local.quotas);
    }

    let session_duration_ms = get_u64_any(obj, &["session_duration_ms", "sessionDurationMs"]);
    let session_start_unix = ["session_start", "sessionStart", "start_time", "startTime"]
        .iter()
        .find_map(|k| obj.get(*k).and_then(parse_timestamp_val))
        .or(local.session_start_unix);

    let cycle_mode = get_str_any(obj, &["approval_mode", "approvalMode", "cycle_mode"]);
    let sandbox_enabled = get_bool_any(obj, &["sandbox_enabled", "sandboxEnabled"]).or_else(|| {
        get_str_any(obj, &["sandbox_mode", "sandboxMode"]).map(|m| {
            !m.eq_ignore_ascii_case("danger-full-access") && !m.eq_ignore_ascii_case("off")
        })
    });

    let terminal_width =
        get_u64_any(obj, &["terminal_width", "terminalWidth"]).and_then(|w| u16::try_from(w).ok());

    SessionSnapshot {
        cli: Some(CliKind::Codex),
        model,
        workspace,
        context,
        quotas,
        cost_usd: get_f64_any(obj, &["cost_usd"]),
        session_duration_ms,
        session_start_unix,
        agent_state: get_str_any(obj, &["agent_state", "status"]),
        cycle_mode,
        sandbox_enabled,
        terminal_width,
        version: get_str_any(obj, &["version", "codex_version"]),
        transcript_path,
    }
}

fn parse_context_from_args(obj: &Map<String, Value>) -> Option<ContextWindow> {
    if let Some(cw) = get_obj_any(obj, &["context_window", "contextWindow"]) {
        let cu = get_obj_any(cw, &["current_usage", "currentUsage"]);
        let total_in = get_u64_any(cw, &["total_input_tokens", "input_tokens"]).unwrap_or(0);
        let total_out = get_u64_any(cw, &["total_output_tokens", "output_tokens"]).unwrap_or(0);
        let current_in = cu
            .and_then(|u| get_u64_any(u, &["input_tokens", "inputTokens"]))
            .unwrap_or(total_in);
        let cache_read = cu
            .and_then(|u| {
                get_u64_any(
                    u,
                    &[
                        "cache_read_input_tokens",
                        "cached_input_tokens",
                        "cachedTokens",
                    ],
                )
            })
            .or_else(|| get_u64_any(cw, &["cached_input_tokens", "cache_read_input_tokens"]))
            .unwrap_or(0);
        return Some(ContextWindow {
            size: get_u64_any(
                cw,
                &[
                    "context_window_size",
                    "model_context_window",
                    "max_tokens",
                    "size",
                ],
            )
            .unwrap_or(0),
            used_percentage: get_f64_any(cw, &["used_percentage", "usedPercentage"])
                .map(|p| p.clamp(0.0, 100.0)),
            total_input_tokens: total_in,
            total_output_tokens: total_out,
            current_input_tokens: current_in,
            cache_read_tokens: cache_read,
            cache_creation_tokens: 0,
            active_tokens_override: Some(current_in),
            exceeds_200k_tokens: false,
        });
    }

    if let Some(size) = get_u64_any(obj, &["context_window_size", "model_context_window"]) {
        let used_pct =
            get_f64_any(obj, &["used_percentage", "usedPercentage"]).map(|p| p.clamp(0.0, 100.0));
        let current_in = get_u64_any(obj, &["input_tokens"]).unwrap_or(0);
        return Some(ContextWindow {
            size,
            used_percentage: used_pct,
            total_input_tokens: get_u64_any(obj, &["total_input_tokens", "input_tokens"])
                .unwrap_or(0),
            total_output_tokens: get_u64_any(obj, &["total_output_tokens", "output_tokens"])
                .unwrap_or(0),
            current_input_tokens: current_in,
            cache_read_tokens: get_u64_any(obj, &["cached_input_tokens"]).unwrap_or(0),
            cache_creation_tokens: 0,
            active_tokens_override: (current_in > 0).then_some(current_in),
            exceeds_200k_tokens: false,
        });
    }

    None
}

fn parse_codex_rate_limits(obj: &Map<String, Value>) -> Vec<QuotaBucket> {
    let Some(limits) = get_obj_any(obj, &["rate_limits", "rateLimits"]) else {
        return Vec::new();
    };

    const BUCKETS: [(&str, QuotaWindow); 4] = [
        ("primary", QuotaWindow::FiveHour),
        ("five_hour", QuotaWindow::FiveHour),
        ("secondary", QuotaWindow::Weekly),
        ("seven_day", QuotaWindow::Weekly),
    ];

    let mut out = Vec::new();
    for (key, default_window) in BUCKETS {
        let Some(bucket) = get_obj_any(limits, &[key]) else {
            continue;
        };
        let window = match get_u64_any(bucket, &["window_minutes", "windowMinutes"]) {
            Some(mins) if mins >= 1440 => QuotaWindow::Weekly,
            Some(_) => QuotaWindow::FiveHour,
            None => default_window,
        };
        let label = match window {
            QuotaWindow::FiveHour => "5h",
            QuotaWindow::Weekly => "wk",
        };
        if out.iter().any(|b: &QuotaBucket| b.label == label) {
            continue;
        }
        let used_fraction = if let Some(pct) =
            get_f64_any(bucket, &["used_percent", "used_percentage", "usedPercent"])
        {
            (pct / 100.0).clamp(0.0, 1.0)
        } else if let Some(rem) = get_f64_any(bucket, &["remaining_fraction"]) {
            (1.0 - rem).clamp(0.0, 1.0)
        } else {
            continue;
        };
        let reset_at_unix = ["resets_at", "resetsAt", "reset_time"]
            .iter()
            .find_map(|k| bucket.get(*k).and_then(parse_timestamp_val));
        let reset_in_seconds = get_u64_any(bucket, &["resets_in_seconds", "reset_in_seconds"]);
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

fn load_local_session(
    explicit_path: Option<&str>,
    session_id: Option<&str>,
    env: Option<&dyn RuntimeEnv>,
) -> LocalCodexSession {
    // Only bind to a local rollout when the request explicitly identifies a session path or ID;
    // never guess another thread's rollout when multiple Codex sessions may be open.
    let path = if let Some(p) = explicit_path {
        Some(PathBuf::from(p))
    } else if let (Some(id), Some(e)) = (session_id, env) {
        find_codex_session_file(id, e)
    } else {
        None
    };

    let Some(file_path) = path else {
        return LocalCodexSession::default();
    };
    parse_codex_session_file(&file_path).unwrap_or_default()
}

fn find_codex_session_file(session_id: &str, env: &dyn RuntimeEnv) -> Option<PathBuf> {
    let codex_home = codex_home_dir(env)?;
    let sessions_root = codex_home.join("sessions");
    if !sessions_root.is_dir() {
        return None;
    }

    let mut stack = vec![sessions_root];
    let mut visited = 0usize;

    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut subdirs = Vec::new();
        for entry in entries.flatten() {
            visited += 1;
            if visited > MAX_SESSION_SCAN_ENTRIES {
                return None;
            }
            let path = entry.path();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_dir() {
                subdirs.push(path);
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.ends_with(".jsonl") && name.contains(session_id) {
                return Some(path);
            }
        }
        // Sort ascending before pushing onto LIFO stack so newest date directories (e.g. 2026/11/30) are visited first.
        subdirs.sort();
        stack.extend(subdirs);
    }

    None
}

fn parse_codex_session_file(path: &Path) -> Option<LocalCodexSession> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }

    let mut file = File::open(path).ok()?;
    let file_len = meta.len();
    let mut out = LocalCodexSession::default();

    // Read the first complete record (bounded to 256 KiB) to reliably capture `session_meta`.
    {
        let mut reader = BufReader::new((&mut file).take(MAX_FIRST_RECORD_BYTES as u64));
        let mut first_line = Vec::new();
        let _ = reader.read_until(b'\n', &mut first_line);
        if let Ok(Value::Object(map)) =
            serde_json::from_str::<Value>(String::from_utf8_lossy(&first_line).trim())
        {
            process_rollout_record(&map, &mut out);
        }
    }

    // Read bounded tail (up to 512 KiB) so the latest `turn_context` and `token_count`
    // remain visible even after large tool outputs.
    let seek_pos = file_len.saturating_sub(MAX_SESSION_TAIL_BYTES);
    if file.seek(SeekFrom::Start(seek_pos)).is_ok() {
        let mut tail_bytes = Vec::new();
        let _ = file.read_to_end(&mut tail_bytes);
        let tail_text = String::from_utf8_lossy(&tail_bytes);
        let mut lines = tail_text.lines();
        if seek_pos > 0 {
            // Skip potentially truncated first line when seeking into the middle of the file.
            lines.next();
        }
        for line in lines {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(trimmed) {
                process_rollout_record(&map, &mut out);
            }
        }
    }

    Some(out)
}

fn process_rollout_record(map: &Map<String, Value>, out: &mut LocalCodexSession) {
    if out.session_start_unix.is_none() {
        out.session_start_unix = map.get("timestamp").and_then(parse_timestamp_val);
    }

    let record_type = map.get("type").and_then(Value::as_str);
    let Some(payload) = get_obj_any(map, &["payload"]) else {
        return;
    };

    match record_type {
        Some("session_meta") => {
            if let Some(model) = get_str_any(payload, &["model"]) {
                out.model_id = Some(model);
            }
            if out.cwd.is_none() {
                out.cwd = get_str_any(payload, &["cwd"]);
            }
            if out.session_start_unix.is_none() {
                out.session_start_unix = payload.get("timestamp").and_then(parse_timestamp_val);
            }
        }
        Some("turn_context") => {
            if let Some(model) = get_str_any(payload, &["model"]) {
                out.model_id = Some(model);
            }
            if let Some(cwd) = get_str_any(payload, &["cwd"]) {
                out.cwd = Some(cwd);
            }
        }
        _ => {
            extract_token_event(payload, out);
        }
    }
}

fn extract_token_event(payload: &Map<String, Value>, out: &mut LocalCodexSession) {
    if get_str_any(payload, &["type"]).as_deref() != Some("token_count") {
        return;
    }
    if let Some(info) = get_obj_any(payload, &["info"]) {
        let total_usage = get_obj_any(info, &["total_token_usage"]);
        let last_usage = get_obj_any(info, &["last_token_usage"]);
        let size = get_u64_any(info, &["model_context_window"]).unwrap_or(0);

        let total_in = total_usage
            .and_then(|u| get_u64_any(u, &["input_tokens"]))
            .unwrap_or(0);
        let total_out = total_usage
            .and_then(|u| get_u64_any(u, &["output_tokens"]))
            .unwrap_or(0);
        // Cumulative cached tokens go to the `tokens` widget; Codex input_tokens already includes cached tokens.
        let total_cache_read = total_usage
            .or(last_usage)
            .and_then(|u| get_u64_any(u, &["cached_input_tokens"]))
            .unwrap_or(0);
        let active_context = last_usage
            .or(total_usage)
            .and_then(|u| get_u64_any(u, &["input_tokens"]))
            .unwrap_or(0);

        out.context = Some(ContextWindow {
            size,
            used_percentage: if size > 0 && active_context > 0 {
                Some(((active_context as f64) / (size as f64) * 100.0).clamp(0.0, 100.0))
            } else {
                None
            },
            total_input_tokens: total_in,
            total_output_tokens: total_out,
            current_input_tokens: active_context,
            cache_read_tokens: total_cache_read,
            cache_creation_tokens: 0,
            active_tokens_override: Some(active_context),
            exceeds_200k_tokens: false,
        });
    }
    let quotas = parse_codex_rate_limits(payload);
    if !quotas.is_empty() {
        out.quotas = quotas;
    }
}
