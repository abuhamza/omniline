pub mod agy;

use serde_json::{Map, Value};

use crate::model::{CliKind, SessionSnapshot};

#[derive(Debug)]
pub enum ParseOutcome {
    Parsed(Box<SessionSnapshot>),
    EmptyOrNull,
    Malformed,
}

pub fn parse_payload(cli: Option<CliKind>, raw: &str) -> ParseOutcome {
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

    let target = cli.unwrap_or(CliKind::Agy);
    let mut snapshot = match target {
        CliKind::Agy => agy::parse(obj),
    };
    snapshot.cli = Some(target);
    ParseOutcome::Parsed(Box::new(snapshot))
}

pub(crate) fn get_str(obj: &Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

pub(crate) fn get_bool(obj: &Map<String, Value>, key: &str) -> Option<bool> {
    obj.get(key).and_then(Value::as_bool)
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

pub(crate) fn get_f64(obj: &Map<String, Value>, key: &str) -> Option<f64> {
    obj.get(key)
        .and_then(Value::as_f64)
        .filter(|f| f.is_finite())
}

pub(crate) fn get_obj<'a>(
    obj: &'a Map<String, Value>,
    key: &str,
) -> Option<&'a Map<String, Value>> {
    obj.get(key).and_then(Value::as_object)
}
