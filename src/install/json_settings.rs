//! Adds and removes the `statusLine` entry in JSON settings files (Claude Code, Antigravity, Cursor Agent).

use super::*;

pub(super) fn patch_json_settings(
    cli: CliKind,
    existing: Option<&str>,
    bin_str: &str,
) -> Result<String, String> {
    let mut root = match existing {
        Some(raw) if !raw.trim().is_empty() => {
            let v: Value = serde_json::from_str(raw)
                .map_err(|err| format!("invalid JSON in {cli} settings: {err}"))?;
            v.as_object()
                .cloned()
                .ok_or_else(|| format!("expected top-level JSON object in {cli} settings"))?
        }
        _ => Map::new(),
    };

    let command = format_statusline_command(cli, bin_str)?;
    let status_line = match cli {
        CliKind::Agy => json!({
            "type": "command",
            "command": command,
            "padding": 0,
            "enabled": true,
            "stack_with_default": false
        }),
        CliKind::Claude => json!({
            "type": "command",
            "command": command,
            "padding": 0
        }),
        CliKind::Cursor => {
            let mut hook = root
                .get("statusLine")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            hook.insert("type".to_string(), json!("command"));
            hook.insert("command".to_string(), json!(command));
            hook.entry("padding").or_insert(json!(0));
            Value::Object(hook)
        }
        CliKind::Gemini | CliKind::Codex => unreachable!(),
    };

    root.insert("statusLine".to_string(), status_line);
    let mut pretty = serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|err| format!("failed to serialize JSON settings: {err}"))?;
    pretty.push('\n');
    Ok(pretty)
}

pub(super) fn unpatch_json_settings(
    existing: &str,
    cli: CliKind,
    env: &dyn RuntimeEnv,
) -> Result<Option<String>, String> {
    let mut val = serde_json::from_str::<Value>(existing)
        .map_err(|err| format!("invalid JSON in {cli} settings: {err}"))?;
    let Some(obj) = val.as_object_mut() else {
        return Err(format!("expected top-level JSON object in {cli} settings"));
    };
    let is_omniline = obj
        .get("statusLine")
        .and_then(|sl| sl.get("command"))
        .and_then(Value::as_str)
        .is_some_and(|cmd| is_owned_statusline_command(cmd, cli, env));
    if !is_omniline {
        return Ok(None);
    }
    obj.remove("statusLine");
    let mut pretty = serde_json::to_string_pretty(&val)
        .map_err(|err| format!("failed to serialize JSON settings: {err}"))?;
    pretty.push('\n');
    Ok(Some(pretty))
}
