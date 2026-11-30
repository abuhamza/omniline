use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde_json::Value;

use crate::adapters::parse_timestamp_val;
use crate::time_util::system_time_to_unix;

const MAX_TRANSCRIPT_PROBE_BYTES: u64 = 8192;

const TIMESTAMP_KEYS: [&str; 6] = [
    "startTime",
    "start_time",
    "timestamp",
    "created_at",
    "createdAt",
    "ts",
];

/// Non-destructively read a bounded prefix of a regular local JSONL or pretty-printed JSON
/// transcript file to find the session start timestamp, falling back to filesystem metadata.
pub fn read_transcript_start_unix(path: &Path) -> Option<i64> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }

    let file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    let _ = file
        .take(MAX_TRANSCRIPT_PROBE_BYTES)
        .read_to_end(&mut bytes);

    if let Some(ts) = extract_timestamp_from_bytes(&bytes) {
        return Some(ts);
    }

    meta.created()
        .or_else(|_| meta.modified())
        .ok()
        .map(system_time_to_unix)
}

fn extract_timestamp_from_bytes(bytes: &[u8]) -> Option<i64> {
    let text = String::from_utf8_lossy(bytes);

    // 1. JSONL: check complete lines independently so a trailing UTF-8 split never breaks earlier records.
    for line in text.lines().take(10) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(trimmed)
            && let Some(ts) = find_timestamp_in_map(&map)
        {
            return Some(ts);
        }
    }

    // 2. Complete multiline pretty-printed JSON document within the bounded prefix.
    if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text)
        && let Some(ts) = find_timestamp_in_map(&map)
    {
        return Some(ts);
    }

    // 3. Truncated multiline pretty-printed JSON document: scan `"key": <value>` fields in the prefix.
    extract_timestamp_from_pretty_prefix(&text)
}

fn find_timestamp_in_map(map: &serde_json::Map<String, Value>) -> Option<i64> {
    TIMESTAMP_KEYS
        .iter()
        .find_map(|key| map.get(*key).and_then(parse_timestamp_val))
}

fn extract_timestamp_from_pretty_prefix(text: &str) -> Option<i64> {
    for line in text.lines().take(40) {
        let trimmed = line.trim().trim_end_matches(',');
        for key in TIMESTAMP_KEYS {
            let pattern = format!("\"{key}\"");
            if let Some(rest) = trimmed.strip_prefix(&pattern) {
                let rest = rest.trim_start();
                if let Some(after_colon) = rest.strip_prefix(':') {
                    let val_str = after_colon.trim();
                    if let Ok(val) = serde_json::from_str::<Value>(val_str)
                        && let Some(ts) = parse_timestamp_val(&val)
                    {
                        return Some(ts);
                    }
                }
            }
        }
    }
    None
}
