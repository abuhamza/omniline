pub mod agy;
pub mod claude;
pub mod codex;
pub mod cursor;
pub mod gemini;

use serde_json::{Map, Value};

use crate::env::RuntimeEnv;
use crate::model::{CliKind, SessionSnapshot};
use crate::time_util::parse_rfc3339_unix;

#[derive(Debug)]
pub enum ParseOutcome {
    Parsed(Box<SessionSnapshot>),
    EmptyOrNull,
    Malformed,
}

pub fn parse_payload(
    cli: Option<CliKind>,
    raw: &str,
    env: Option<&dyn RuntimeEnv>,
) -> ParseOutcome {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ParseOutcome::EmptyOrNull;
    }

    let value: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => return ParseOutcome::Malformed,
    };

    if value.is_null() {
        return ParseOutcome::EmptyOrNull;
    }

    let Some(obj) = value.as_object() else {
        return ParseOutcome::Malformed;
    };

    let detected = cli.or_else(|| detect_cli(obj));
    let mut snapshot = match detected {
        Some(CliKind::Agy) => agy::parse(obj),
        Some(CliKind::Claude) => claude::parse(obj),
        Some(CliKind::Gemini) => gemini::parse(obj),
        Some(CliKind::Codex) => codex::parse(obj, env),
        Some(CliKind::Cursor) => cursor::parse(obj),
        None => {
            let mut generic = gemini::parse(obj);
            generic.cli = None;
            generic
        }
    };
    snapshot.cli = detected;
    ParseOutcome::Parsed(Box::new(snapshot))
}

fn detect_cli(obj: &Map<String, Value>) -> Option<CliKind> {
    if let Some(product) = get_str(obj, "product") {
        let lower = product.to_ascii_lowercase();
        if lower.contains("antigravity") || lower == "agy" {
            return Some(CliKind::Agy);
        }
        if lower.contains("claude") {
            return Some(CliKind::Claude);
        }
        if lower.contains("gemini") {
            return Some(CliKind::Gemini);
        }
    }

    if obj.contains_key("quota")
        || obj.contains_key("cycle_mode")
        || obj.contains_key("agent_state")
        || obj.contains_key("sandbox")
    {
        return Some(CliKind::Agy);
    }

    if obj.contains_key("rate_limits")
        || obj.contains_key("cost")
        || obj.contains_key("hook_event_name")
    {
        return Some(CliKind::Claude);
    }

    if obj.contains_key("contextWindow")
        || obj.contains_key("workingDirectory")
        || obj.contains_key("cliVersion")
        || obj.contains_key("transcriptPath")
    {
        return Some(CliKind::Gemini);
    }

    if obj.contains_key("render_width_chars") && get_bool(obj, "autorun").is_some() {
        return Some(CliKind::Cursor);
    }

    if let Some(model_hint) = extract_model_hint(obj) {
        let lower = model_hint.to_ascii_lowercase();
        if lower.contains("claude") {
            return Some(CliKind::Claude);
        }
        if lower.contains("gemini") {
            return Some(CliKind::Gemini);
        }
    }

    None
}

fn extract_model_hint(obj: &Map<String, Value>) -> Option<String> {
    match obj.get("model")? {
        Value::String(s) => Some(s.clone()),
        Value::Object(m) => get_str_any(m, &["id", "display_name", "displayName", "name"]),
        _ => None,
    }
}

pub(crate) fn get_str(obj: &Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

pub(crate) fn get_str_any(obj: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| get_str(obj, k))
}

pub(crate) fn get_bool(obj: &Map<String, Value>, key: &str) -> Option<bool> {
    obj.get(key).and_then(Value::as_bool)
}

pub(crate) fn get_bool_any(obj: &Map<String, Value>, keys: &[&str]) -> Option<bool> {
    keys.iter().find_map(|k| get_bool(obj, k))
}

pub(crate) fn get_u64(obj: &Map<String, Value>, key: &str) -> Option<u64> {
    let val = obj.get(key)?;
    if let Some(u) = val.as_u64() {
        Some(u)
    } else if let Some(f) = val.as_f64()
        && f.is_finite()
        && f >= 0.0
    {
        Some(f.round() as u64)
    } else {
        None
    }
}

pub(crate) fn get_u64_any(obj: &Map<String, Value>, keys: &[&str]) -> Option<u64> {
    keys.iter().find_map(|k| get_u64(obj, k))
}

pub(crate) fn get_i64(obj: &Map<String, Value>, key: &str) -> Option<i64> {
    obj.get(key).and_then(Value::as_i64)
}

pub(crate) fn get_f64(obj: &Map<String, Value>, key: &str) -> Option<f64> {
    obj.get(key)
        .and_then(Value::as_f64)
        .filter(|f| f.is_finite())
}

pub(crate) fn get_f64_any(obj: &Map<String, Value>, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|k| get_f64(obj, k))
}

pub(crate) fn get_obj<'a>(
    obj: &'a Map<String, Value>,
    key: &str,
) -> Option<&'a Map<String, Value>> {
    obj.get(key).and_then(Value::as_object)
}

pub(crate) fn get_obj_any<'a>(
    obj: &'a Map<String, Value>,
    keys: &[&str],
) -> Option<&'a Map<String, Value>> {
    keys.iter().find_map(|k| get_obj(obj, k))
}

pub(crate) fn parse_timestamp_val(val: &Value) -> Option<i64> {
    match val {
        Value::String(s) => parse_rfc3339_unix(s),
        Value::Number(n) => {
            let raw = n.as_i64().or_else(|| {
                n.as_f64()
                    .filter(|f| f.is_finite())
                    .map(|f| f.round() as i64)
            })?;
            if raw < 0 {
                return None;
            }
            // Heuristic: values >= 1e12 are Unix milliseconds; convert to seconds.
            if raw >= 1_000_000_000_000 {
                Some(raw / 1000)
            } else {
                Some(raw)
            }
        }
        _ => None,
    }
}
