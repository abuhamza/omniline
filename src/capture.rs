use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::config::{write_config_atomically, write_config_create_new};
use crate::env::RuntimeEnv;
use crate::model::CliKind;
use crate::time_util::system_time_to_unix;

const SENSITIVE_KEYS: &[&str] = &[
    "email",
    "user",
    "username",
    "user_name",
    "account",
    "account_id",
    "accountid",
    "token",
    "api_key",
    "apikey",
    "authorization",
    "cookie",
    "conversation_id",
    "conversationId",
    "session_id",
    "sessionId",
    "session_name",
    "thread_id",
    "threadId",
];

const STRUCTURED_TELEMETRY_ROOTS: [&str; 10] = [
    "model",
    "context_window",
    "contextWindow",
    "quota",
    "rate_limits",
    "rateLimits",
    "cost",
    "agent_state",
    "cycle_mode",
    "version",
];

struct RedactContext {
    home_prefixes: Vec<String>,
    project_paths: Vec<String>,
    project_names: Vec<String>,
    usernames: Vec<String>,
}

pub fn capture_to_disk(
    cli: CliKind,
    raw: &str,
    explicit_output: Option<&Path>,
    env: &dyn RuntimeEnv,
) -> Result<PathBuf, String> {
    let sanitized = sanitize_payload(raw, env)?;
    let pretty = serde_json::to_string_pretty(&sanitized)
        .map_err(|err| format!("failed to serialize captured payload: {err}"))?;
    let body = format!("{pretty}\n");

    if let Some(path) = explicit_output {
        write_config_atomically(path, &body)?;
        return Ok(path.to_path_buf());
    }

    let cache_dir = env
        .cache_dir()
        .ok_or_else(|| "unable to determine capture output directory".to_string())?;
    let captures_dir = cache_dir.join("captures");
    let ts = system_time_to_unix(env.now()).max(0);

    for seq in 0u32..1000 {
        let filename = if seq == 0 {
            format!("{cli}-{ts}.json")
        } else {
            format!("{cli}-{ts}-{seq}.json")
        };
        let candidate = captures_dir.join(filename);
        match write_config_create_new(&candidate, &body) {
            Ok(()) => return Ok(candidate),
            Err(msg) if msg.contains("already exists") => continue,
            Err(msg) => return Err(msg),
        }
    }

    Err("failed to allocate unique capture filename".to_string())
}

pub fn sanitize_payload(raw: &str, env: &dyn RuntimeEnv) -> Result<Value, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("empty payload on stdin".to_string());
    }
    let mut value: Value = serde_json::from_str(trimmed)
        .map_err(|err| format!("invalid JSON payload on stdin: {err}"))?;

    let ctx = build_redact_context(&value, env);
    redact_value(&mut value, None, false, &ctx);
    if let Some(name) = value
        .get_mut("worktree")
        .and_then(|worktree| worktree.get_mut("name"))
        .filter(|name| !name.is_null())
    {
        *name = Value::String("<redacted>".to_string());
    }
    Ok(value)
}

fn build_redact_context(value: &Value, env: &dyn RuntimeEnv) -> RedactContext {
    let mut home_prefixes = Vec::new();
    if let Some(home) = env.home_dir() {
        let s = home.to_string_lossy().into_owned();
        if !s.is_empty() && s != "/" {
            home_prefixes.push(s);
        }
    }

    let mut usernames = Vec::new();
    for key in ["USER", "USERNAME", "LOGNAME"] {
        if let Some(u) = env.env_var(key).map(|s| s.trim().to_string())
            && u.len() >= 2
            && !usernames.contains(&u)
        {
            home_prefixes.push(format!("/home/{u}"));
            home_prefixes.push(format!("/Users/{u}"));
            home_prefixes.push(format!("C:\\Users\\{u}"));
            usernames.push(u);
        }
    }

    let mut project_paths = Vec::new();
    let mut project_names = Vec::new();
    if let Some(obj) = value.as_object() {
        collect_path_candidates(obj, &mut project_paths, &mut project_names);
    }

    project_paths.sort_by_key(|p| std::cmp::Reverse(p.len()));
    home_prefixes.sort_by_key(|p| std::cmp::Reverse(p.len()));
    project_names.sort_by_key(|p| std::cmp::Reverse(p.len()));
    usernames.sort_by_key(|u| std::cmp::Reverse(u.len()));

    RedactContext {
        home_prefixes,
        project_paths,
        project_names,
        usernames,
    }
}

fn collect_path_candidates(
    obj: &Map<String, Value>,
    project_paths: &mut Vec<String>,
    project_names: &mut Vec<String>,
) {
    let mut push_path = |raw: &str| {
        let trimmed = raw.trim();
        if trimmed.is_empty() || Path::new(trimmed).parent().is_none() {
            return;
        }
        if !project_paths.contains(&trimmed.to_string()) {
            project_paths.push(trimmed.to_string());
        }
        if let Some(name) = Path::new(trimmed)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| n.len() >= 3)
            && !project_names.contains(&name.to_string())
        {
            project_names.push(name.to_string());
        }
    };

    for key in [
        "cwd",
        "workingDirectory",
        "working_directory",
        "projectDir",
        "project_dir",
    ] {
        if let Some(p) = obj.get(key).and_then(Value::as_str) {
            push_path(p);
        }
    }

    if let Some(ws) = obj.get("workspace").and_then(Value::as_object) {
        for key in [
            "current_dir",
            "currentDir",
            "workingDirectory",
            "working_directory",
            "project_dir",
            "projectDir",
        ] {
            if let Some(p) = ws.get(key).and_then(Value::as_str) {
                push_path(p);
            }
        }
    }

    if let Some(worktree) = obj.get("worktree").and_then(Value::as_object)
        && let Some(path) = worktree.get("path").and_then(Value::as_str)
    {
        push_path(path);
    }
}

fn redact_value(val: &mut Value, key_name: Option<&str>, in_telemetry: bool, ctx: &RedactContext) {
    if let Some(k) = key_name
        && SENSITIVE_KEYS
            .iter()
            .any(|sens| k.eq_ignore_ascii_case(sens))
        && !val.is_null()
    {
        *val = Value::String("<redacted>".to_string());
        return;
    }

    if let Some(k) = key_name
        && (k == "transcript_path"
            || k == "transcriptPath"
            || k == "session_path"
            || k == "sessionPath")
        && val.is_string()
    {
        *val = Value::String("<home>/transcript.jsonl".to_string());
        return;
    }

    let child_in_telemetry =
        in_telemetry || key_name.is_some_and(|k| STRUCTURED_TELEMETRY_ROOTS.contains(&k));

    match val {
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                redact_value(v, Some(k.as_str()), child_in_telemetry, ctx);
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                redact_value(item, key_name, child_in_telemetry, ctx);
            }
        }
        Value::String(s) => {
            *s = sanitize_string(s, !child_in_telemetry, ctx);
        }
        _ => {}
    }
}

fn sanitize_string(input: &str, redact_project_names: bool, ctx: &RedactContext) -> String {
    let mut out = input.to_string();
    for proj in &ctx.project_paths {
        if out.contains(proj.as_str()) {
            out = out.replace(proj.as_str(), "<home>/project");
        }
    }
    for home in &ctx.home_prefixes {
        if out.contains(home.as_str()) {
            out = out.replace(home.as_str(), "<home>");
        }
    }
    if redact_project_names {
        for name in &ctx.project_names {
            if out.contains(name.as_str()) {
                out = out.replace(name.as_str(), "<project>");
            }
        }
    }
    out = redact_emails(&out);
    if redact_project_names {
        for user in &ctx.usernames {
            out = redact_username_token(&out, user);
        }
    }
    out
}

fn redact_username_token(input: &str, user: &str) -> String {
    if user.is_empty() || !input.contains(user) {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find(user) {
        let before = rest[..idx].chars().next_back();
        let after = rest[idx + user.len()..].chars().next();
        let boundary_before = before.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
        let boundary_after = after.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
        out.push_str(&rest[..idx]);
        if boundary_before && boundary_after {
            out.push_str("<user>");
        } else {
            out.push_str(user);
        }
        rest = &rest[idx + user.len()..];
    }
    out.push_str(rest);
    out
}

fn redact_emails(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut word_start = None;

    for (idx, ch) in input.char_indices() {
        if ch.is_whitespace() {
            if let Some(start) = word_start.take() {
                out.push_str(&redact_email_token(&input[start..idx]));
            }
            out.push(ch);
        } else if word_start.is_none() {
            word_start = Some(idx);
        }
    }
    if let Some(start) = word_start {
        out.push_str(&redact_email_token(&input[start..]));
    }
    out
}

fn redact_email_token(tok: &str) -> String {
    let trimmed = tok.trim_matches(|c: char| matches!(c, ',' | ';' | '<' | '>' | '"' | '\''));
    if looks_like_email(trimmed) {
        tok.replace(trimmed, "<email>")
    } else {
        tok.to_string()
    }
}

fn looks_like_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !local.contains(char::is_whitespace)
        && !domain.contains(char::is_whitespace)
}
