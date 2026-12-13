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
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let mut pos = 0usize;

    while pos < bytes.len() {
        skip_ws(bytes, &mut pos);
        if pos >= bytes.len() {
            break;
        }
        if bytes[pos] == b'{' {
            let (found, completed) = scan_root_object(bytes, &mut pos);
            if found.is_some() {
                return found;
            }
            if !completed {
                return None;
            }
        } else {
            pos = skip_json_value(bytes, pos)?;
        }
    }

    None
}

fn best_candidate(candidates: [Option<i64>; TIMESTAMP_KEYS.len()]) -> Option<i64> {
    candidates.into_iter().flatten().next()
}

fn scan_root_object(bytes: &[u8], pos: &mut usize) -> (Option<i64>, bool) {
    *pos += 1;
    let mut candidates = [None; TIMESTAMP_KEYS.len()];
    skip_ws(bytes, pos);
    if bytes.get(*pos) == Some(&b'}') {
        *pos += 1;
        return (None, true);
    }

    loop {
        skip_ws(bytes, pos);
        let Some(key_end) = scan_json_string(bytes, *pos) else {
            return (best_candidate(candidates), false);
        };
        let Ok(key) = serde_json::from_slice::<String>(&bytes[*pos..key_end]) else {
            return (best_candidate(candidates), false);
        };
        *pos = key_end;

        skip_ws(bytes, pos);
        if bytes.get(*pos) != Some(&b':') {
            return (best_candidate(candidates), false);
        }
        *pos += 1;
        skip_ws(bytes, pos);

        let key_idx = TIMESTAMP_KEYS
            .iter()
            .position(|candidate| *candidate == key);
        match (key_idx, bytes.get(*pos)) {
            (Some(idx), Some(&b'"')) => {
                let Some(val_end) = scan_json_string(bytes, *pos) else {
                    return (best_candidate(candidates), false);
                };
                if let Ok(val) = serde_json::from_slice::<Value>(&bytes[*pos..val_end])
                    && let Some(ts) = parse_timestamp_val(&val)
                {
                    candidates[idx].get_or_insert(ts);
                }
                *pos = val_end;
            }
            (Some(idx), Some(b'-' | b'0'..=b'9')) => {
                let Some(val_end) = scan_json_primitive(bytes, *pos) else {
                    return (best_candidate(candidates), false);
                };
                if let Ok(val) = serde_json::from_slice::<Value>(&bytes[*pos..val_end])
                    && let Some(ts) = parse_timestamp_val(&val)
                {
                    candidates[idx].get_or_insert(ts);
                }
                *pos = val_end;
            }
            _ => {
                let Some(val_end) = skip_json_value(bytes, *pos) else {
                    return (best_candidate(candidates), false);
                };
                *pos = val_end;
            }
        }

        skip_ws(bytes, pos);
        match bytes.get(*pos) {
            Some(&b',') => {
                *pos += 1;
            }
            Some(&b'}') => {
                *pos += 1;
                return (best_candidate(candidates), true);
            }
            _ => return (best_candidate(candidates), false),
        }
    }
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\r' | b'\n') {
        *pos += 1;
    }
}

fn scan_json_string(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut i = start + 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            if i + 1 >= bytes.len() {
                return None;
            }
            i += 2;
            continue;
        }
        if b == b'"' {
            return Some(i + 1);
        }
        if b < 0x20 {
            return None;
        }
        i += 1;
    }
    None
}

fn scan_json_primitive(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    while i < bytes.len() && !matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n' | b',' | b'}' | b']')
    {
        if matches!(bytes[i], b'{' | b'[' | b':' | b'"') {
            return None;
        }
        i += 1;
    }
    if i > start && i < bytes.len() {
        Some(i)
    } else {
        None
    }
}

fn skip_nested_container(bytes: &[u8], start: usize) -> Option<usize> {
    let close = match bytes.get(start)? {
        b'{' => b'}',
        b'[' => b']',
        _ => return None,
    };
    let mut stack = vec![close];
    let mut i = start + 1;
    while i < bytes.len() && !stack.is_empty() {
        match bytes[i] {
            b'"' => {
                i = scan_json_string(bytes, i)?;
            }
            b'{' => {
                stack.push(b'}');
                i += 1;
            }
            b'[' => {
                stack.push(b']');
                i += 1;
            }
            b'}' | b']' => {
                if stack.pop() != Some(bytes[i]) {
                    return None;
                }
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }
    stack.is_empty().then_some(i)
}

fn skip_json_value(bytes: &[u8], start: usize) -> Option<usize> {
    match bytes.get(start)? {
        b'"' => scan_json_string(bytes, start),
        b'{' | b'[' => skip_nested_container(bytes, start),
        b'-' | b'0'..=b'9' | b't' | b'f' | b'n' => scan_json_primitive(bytes, start),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START_UNIX: i64 = 1_795_996_800;

    #[test]
    fn extracts_timestamp_from_truncated_minified_single_line_json() {
        let padding = "x".repeat(9000);
        let doc = format!(
            "{{\"sessionId\":\"gem-1\",\"startTime\":\"2026-11-30T00:00:00Z\",\"data\":\"{padding}\"}}"
        );
        let probe = &doc.as_bytes()[..MAX_TRANSCRIPT_PROBE_BYTES as usize];
        assert_eq!(extract_timestamp_from_bytes(probe), Some(START_UNIX));
    }

    #[test]
    fn extracts_timestamp_after_line_40_in_truncated_pretty_json() {
        let mut doc = String::from("{\n");
        for i in 0..48 {
            doc.push_str(&format!("  \"k{i}\": {i},\n"));
        }
        doc.push_str("  \"startTime\": \"2026-11-30T00:00:00Z\",\n");
        doc.push_str(&format!("  \"blob\": \"{}\"\n}}\n", "z".repeat(9000)));
        let probe = &doc.as_bytes()[..MAX_TRANSCRIPT_PROBE_BYTES as usize];
        assert_eq!(extract_timestamp_from_bytes(probe), Some(START_UNIX));
    }

    #[test]
    fn rejects_timestamp_values_truncated_at_probe_boundary() {
        let string_suffix = "\"startTime\":\"2026-11-30T00:00:00Z\"";
        let string_cut = "\"startTime\":\"2026-11-30T00:00:";
        let pad_len = MAX_TRANSCRIPT_PROBE_BYTES as usize
            - "{\"pad\":\"".len()
            - "\",".len()
            - string_cut.len();
        let string_doc = format!("{{\"pad\":\"{}\",{string_suffix}}}", "a".repeat(pad_len));
        let string_probe = &string_doc.as_bytes()[..MAX_TRANSCRIPT_PROBE_BYTES as usize];
        assert!(string_probe.ends_with(string_cut.as_bytes()));
        assert_eq!(extract_timestamp_from_bytes(string_probe), None);

        let num_suffix = "\"ts\":1795996800";
        let num_cut = "\"ts\":17959968";
        let num_pad_len =
            MAX_TRANSCRIPT_PROBE_BYTES as usize - "{\"pad\":\"".len() - "\",".len() - num_cut.len();
        let num_doc = format!("{{\"pad\":\"{}\",{num_suffix}}}", "b".repeat(num_pad_len));
        let num_probe = &num_doc.as_bytes()[..MAX_TRANSCRIPT_PROBE_BYTES as usize];
        assert!(num_probe.ends_with(num_cut.as_bytes()));
        assert_eq!(extract_timestamp_from_bytes(num_probe), None);
    }

    #[test]
    fn ignores_nested_and_later_message_timestamps_and_respects_key_precedence() {
        let padding = "x".repeat(9000);
        let nested_before_top = format!(
            "{{\n  \"messages\": [\n    {{\n      \"startTime\": \"2026-11-30T00:20:00Z\",\n      \"timestamp\": \"2026-11-30T00:20:00Z\"\n    }}\n  ],\n  \"timestamp\": \"2026-11-30T00:00:00Z\",\n  \"blob\": \"{padding}\"\n}}"
        );
        let probe = &nested_before_top.as_bytes()[..MAX_TRANSCRIPT_PROBE_BYTES as usize];
        assert_eq!(extract_timestamp_from_bytes(probe), Some(START_UNIX));

        let nested_only = format!(
            "{{\n  \"messages\": [\n    {{\n      \"timestamp\": \"2026-11-30T00:20:00Z\"\n    }}\n  ],\n  \"blob\": \"{padding}\"\n}}"
        );
        let nested_probe = &nested_only.as_bytes()[..MAX_TRANSCRIPT_PROBE_BYTES as usize];
        assert_eq!(extract_timestamp_from_bytes(nested_probe), None);

        let same_root_precedence = format!(
            "{{\"ts\":1795997400,\"startTime\":\"2026-11-30T00:00:00Z\",\"blob\":\"{padding}\"}}"
        );
        let prec_probe = &same_root_precedence.as_bytes()[..MAX_TRANSCRIPT_PROBE_BYTES as usize];
        assert_eq!(extract_timestamp_from_bytes(prec_probe), Some(START_UNIX));

        let jsonl = concat!(
            "{\"type\":\"meta\"}\n",
            "{\"type\":\"session\",\"timestamp\":\"2026-11-30T00:00:00Z\"}\n",
            "{\"type\":\"message\",\"startTime\":\"2026-11-30T00:20:00Z\"}\n"
        );
        assert_eq!(
            extract_timestamp_from_bytes(jsonl.as_bytes()),
            Some(START_UNIX)
        );
    }
}
