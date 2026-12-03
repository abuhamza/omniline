mod background;

use std::io::{BufRead, Write};
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::adapters::codex;
use crate::config::{Config, load_config};
use crate::enrich::{Cancellation, enrich_workspace};
use crate::env::RuntimeEnv;
use crate::model::{CliKind, SessionSnapshot};
use crate::render::render_snapshot;
use crate::theme::ColorDepth;
use crate::time_util::system_time_to_unix;

use background::Background;

const DEFAULT_PROTOCOL_VERSION: &str = "2025-03-26";
const STATUSLINE_RESOURCE_URI: &str = "ui://omniline/statusline";
const MAX_FRAME_BYTES: usize = 1024 * 1024;
const MAX_HEADER_LINE_BYTES: usize = 16 * 1024;
const MAX_STATUSLINE_TEXT_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framing {
    NewlineDelimited,
    ContentLength,
}

enum ReadFrameResult {
    Message(String, Framing),
    Eof,
    RecoverableError(String, Framing),
    FatalError(String, Framing),
}

enum BoundedLine {
    Eof,
    Line(String),
    TooLong,
    IoError(std::io::Error),
}

pub fn serve_codex<R: BufRead, W: Write, E: Write>(
    stdin: R,
    stdout: &mut W,
    stderr: &mut E,
    config_path: Option<&Path>,
    env: &dyn RuntimeEnv,
) -> i32 {
    let cancellation = Cancellation::default();
    std::thread::scope(|scope| {
        let mut background = Background::start(scope, config_path, env, &cancellation);
        let code = serve_messages(stdin, stdout, stderr, config_path, env, &mut background);
        cancellation.cancel();
        code
    })
}

fn serve_messages<R: BufRead, W: Write, E: Write>(
    mut stdin: R,
    stdout: &mut W,
    stderr: &mut E,
    config_path: Option<&Path>,
    env: &dyn RuntimeEnv,
    background: &mut Background,
) -> i32 {
    loop {
        match read_frame(&mut stdin) {
            ReadFrameResult::Eof => return 0,
            ReadFrameResult::RecoverableError(msg, framing) => {
                let err_resp = jsonrpc_error(Value::Null, -32700, &msg);
                if write_frame(stdout, &err_resp, framing).is_err() {
                    return 0;
                }
            }
            ReadFrameResult::FatalError(msg, framing) => {
                let err_resp = jsonrpc_error(Value::Null, -32700, &msg);
                let _ = write_frame(stdout, &err_resp, framing);
                return 0;
            }
            ReadFrameResult::Message(raw, framing) => {
                if let Some(resp) = handle_message(&raw, config_path, stderr, env, background)
                    && write_frame(stdout, &resp, framing).is_err()
                {
                    return 0;
                }
            }
        }
    }
}

fn read_bounded_line<R: BufRead>(reader: &mut R, max_bytes: usize) -> BoundedLine {
    let mut buf = Vec::new();
    let mut exceeded = false;

    loop {
        let available = match reader.fill_buf() {
            Ok([]) => {
                if exceeded {
                    return BoundedLine::TooLong;
                }
                if buf.is_empty() {
                    return BoundedLine::Eof;
                }
                return BoundedLine::Line(String::from_utf8_lossy(&buf).into_owned());
            }
            Ok(chunk) => chunk,
            Err(e) => return BoundedLine::IoError(e),
        };

        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if !exceeded && buf.len() + take <= max_bytes {
                buf.extend_from_slice(&available[..take]);
            } else {
                exceeded = true;
            }
            reader.consume(take);
            return if exceeded {
                BoundedLine::TooLong
            } else {
                BoundedLine::Line(String::from_utf8_lossy(&buf).into_owned())
            };
        }

        let len = available.len();
        if !exceeded && buf.len() + len <= max_bytes {
            buf.extend_from_slice(available);
        } else {
            exceeded = true;
            buf.clear();
        }
        reader.consume(len);
    }
}

fn read_frame<R: BufRead>(reader: &mut R) -> ReadFrameResult {
    loop {
        let line = match read_bounded_line(reader, MAX_FRAME_BYTES) {
            BoundedLine::Eof => return ReadFrameResult::Eof,
            BoundedLine::TooLong => {
                return ReadFrameResult::RecoverableError(
                    "message exceeds maximum frame size".to_string(),
                    Framing::NewlineDelimited,
                );
            }
            BoundedLine::IoError(e) => {
                return ReadFrameResult::FatalError(
                    format!("failed to read stdin: {e}"),
                    Framing::NewlineDelimited,
                );
            }
            BoundedLine::Line(l) => l,
        };

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some(len_str) = strip_content_length(trimmed) {
            let Ok(content_len) = len_str.trim().parse::<usize>() else {
                return ReadFrameResult::FatalError(
                    "invalid Content-Length header".to_string(),
                    Framing::ContentLength,
                );
            };
            if content_len > MAX_FRAME_BYTES {
                // Close stream after reporting error to avoid desynchronizing over unconsumed body.
                return ReadFrameResult::FatalError(
                    "Content-Length exceeds maximum frame size".to_string(),
                    Framing::ContentLength,
                );
            }
            loop {
                match read_bounded_line(reader, MAX_HEADER_LINE_BYTES) {
                    BoundedLine::Eof => return ReadFrameResult::Eof,
                    BoundedLine::TooLong => {
                        return ReadFrameResult::FatalError(
                            "header line exceeds limit".to_string(),
                            Framing::ContentLength,
                        );
                    }
                    BoundedLine::IoError(e) => {
                        return ReadFrameResult::FatalError(
                            format!("failed to read header: {e}"),
                            Framing::ContentLength,
                        );
                    }
                    BoundedLine::Line(hdr) if hdr.trim().is_empty() => break,
                    BoundedLine::Line(_) => {}
                }
            }
            let mut body = vec![0u8; content_len];
            if let Err(e) = reader.read_exact(&mut body) {
                return ReadFrameResult::FatalError(
                    format!("failed to read framed body: {e}"),
                    Framing::ContentLength,
                );
            }
            let text = String::from_utf8_lossy(&body).into_owned();
            return ReadFrameResult::Message(text, Framing::ContentLength);
        }

        return ReadFrameResult::Message(trimmed.to_string(), Framing::NewlineDelimited);
    }
}

fn strip_content_length(line: &str) -> Option<&str> {
    let (name, value) = line.split_once(':')?;
    if name.trim().eq_ignore_ascii_case("content-length") {
        Some(value)
    } else {
        None
    }
}

fn write_frame<W: Write>(writer: &mut W, payload: &Value, framing: Framing) -> std::io::Result<()> {
    let serialized = payload.to_string();
    match framing {
        Framing::NewlineDelimited => {
            writer.write_all(serialized.as_bytes())?;
            writer.write_all(b"\n")?;
        }
        Framing::ContentLength => {
            write!(
                writer,
                "Content-Length: {}\r\n\r\n{}",
                serialized.len(),
                serialized
            )?;
        }
    }
    writer.flush()
}

fn handle_message<E: Write>(
    raw: &str,
    config_path: Option<&Path>,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
    background: &mut Background,
) -> Option<Value> {
    let value: Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(err) => {
            return Some(jsonrpc_error(
                Value::Null,
                -32700,
                &format!("parse error: {err}"),
            ));
        }
    };

    let Some(obj) = value.as_object() else {
        return Some(jsonrpc_error(
            Value::Null,
            -32600,
            "invalid request: expected JSON object",
        ));
    };

    let id = obj.get("id").cloned();
    let version_ok = obj.get("jsonrpc").and_then(Value::as_str) == Some("2.0");
    let method = obj
        .get("method")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());

    // Validate the JSON-RPC 2.0 envelope before treating an ID-less message as a notification.
    let (true, Some(method)) = (version_ok, method) else {
        return Some(jsonrpc_error(
            id.unwrap_or(Value::Null),
            -32600,
            "invalid JSON-RPC 2.0 request",
        ));
    };

    // Valid JSON-RPC 2.0 notifications omit `id` and must not receive a response.
    let req_id = id?;

    let params = obj.get("params").and_then(Value::as_object);

    let resp = match method {
        "initialize" => {
            let protocol = params
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);
            jsonrpc_result(
                req_id,
                json!({
                    "protocolVersion": protocol,
                    "capabilities": {
                        "tools": {
                            "listChanged": false
                        },
                        "resources": {
                            "subscribe": false,
                            "listChanged": false
                        }
                    },
                    "serverInfo": {
                        "name": "omniline",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            )
        }
        "ping" => jsonrpc_result(req_id, json!({})),
        "tools/list" => jsonrpc_result(
            req_id,
            json!({
                "tools": [
                    {
                        "name": "render_statusline",
                        "title": "Omniline",
                        "description": "Render the unified omniline statusline for Codex CLI",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "cwd": { "type": "string" },
                                "model": { "type": "string" },
                                "reasoning_effort": { "type": "string" },
                                "session_id": { "type": "string" },
                                "session_path": { "type": "string" },
                                "terminal_width": { "type": "integer" },
                                "context_window": { "type": "object" },
                                "rate_limits": { "type": "object" }
                            },
                            "additionalProperties": true
                        },
                        "_meta": {
                            "openai/ui": {
                                "entrypoints": [{
                                    "type": "statusline",
                                    "resourceUri": STATUSLINE_RESOURCE_URI
                                }]
                            }
                        }
                    }
                ]
            }),
        ),
        "resources/list" => jsonrpc_result(
            req_id,
            json!({
                "resources": [
                    {
                        "uri": STATUSLINE_RESOURCE_URI,
                        "name": "omniline statusline",
                        "description": "Unified omniline statusline UI resource for Codex CLI",
                        "mimeType": "application/json"
                    }
                ]
            }),
        ),
        "resources/templates/list" => jsonrpc_result(req_id, json!({"resourceTemplates": []})),
        "resources/read" => {
            handle_resource_read(req_id, params, config_path, stderr, env, background)
        }
        "tools/call" => handle_tool_call(req_id, params, config_path, stderr, env),
        _ => jsonrpc_error(req_id, -32601, &format!("method not found: {method}")),
    };

    Some(resp)
}

fn load_codex_config<E: Write>(
    config_path: Option<&Path>,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
    plain_text: bool,
) -> Config {
    let base_config = match load_config(config_path, env) {
        Ok(cfg) => cfg,
        Err(msg) => {
            let _ = writeln!(stderr, "omniline: {msg}");
            Config::default()
        }
    };
    let mut effective_config = match base_config.resolve_for_cli(Some(CliKind::Codex)) {
        Ok(cfg) => cfg,
        Err(msg) => {
            let _ = writeln!(stderr, "omniline: {msg}");
            base_config
        }
    };

    if plain_text {
        effective_config.color_depth = ColorDepth::None;
    }
    effective_config
}

fn render_codex_snapshot<E: Write>(
    snapshot: &SessionSnapshot,
    config_path: Option<&Path>,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
    plain_text: bool,
) -> String {
    let effective_config = load_codex_config(config_path, stderr, env, plain_text);
    let now_unix = system_time_to_unix(env.now());
    let workspace = enrich_workspace(snapshot, &effective_config, env, now_unix);
    render_snapshot(snapshot, &workspace, &effective_config, env, now_unix)
}

fn handle_resource_read<E: Write>(
    req_id: Value,
    params: Option<&Map<String, Value>>,
    config_path: Option<&Path>,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
    background: &mut Background,
) -> Value {
    let Some(params) = params else {
        return jsonrpc_error(req_id, -32602, "missing params for resources/read");
    };
    let Some(uri) = params.get("uri").and_then(Value::as_str) else {
        return jsonrpc_error(req_id, -32602, "missing uri in resources/read");
    };
    if uri != STATUSLINE_RESOURCE_URI {
        return jsonrpc_error(req_id, -32602, &format!("unknown resource uri: {uri}"));
    }

    let empty = Map::new();
    let metadata = params.get("_meta").and_then(Value::as_object);
    let rendered = match metadata
        .and_then(|m| m.get("com.openai/codex-statusline-state"))
        .and_then(Value::as_object)
    {
        Some(state) => background.render(state, stderr, env),
        None => {
            let args = metadata
                .and_then(|m| {
                    m.get("openai/thread")
                        .or_else(|| m.get("thread"))
                        .or_else(|| m.get("snapshot"))
                })
                .or_else(|| params.get("arguments"))
                .and_then(Value::as_object)
                .unwrap_or(&empty);
            let snapshot = codex::parse(args, Some(env));
            render_codex_snapshot(&snapshot, config_path, stderr, env, true)
        }
    };

    let mut footer = rendered.lines().collect::<Vec<_>>().join(" · ");
    footer.truncate(footer.floor_char_boundary(MAX_STATUSLINE_TEXT_BYTES));

    jsonrpc_result(
        req_id,
        json!({
            "contents": [
                {
                    "uri": STATUSLINE_RESOURCE_URI,
                    "mimeType": "application/json",
                    "text": Value::String(footer).to_string()
                }
            ]
        }),
    )
}

fn handle_tool_call<E: Write>(
    req_id: Value,
    params: Option<&Map<String, Value>>,
    config_path: Option<&Path>,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
) -> Value {
    let Some(params) = params else {
        return jsonrpc_error(req_id, -32602, "missing params for tools/call");
    };
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return jsonrpc_error(req_id, -32602, "missing tool name in tools/call");
    };
    if !matches!(name, "render_statusline" | "statusline" | "get_statusline") {
        return jsonrpc_error(req_id, -32602, &format!("unknown tool: {name}"));
    }

    let empty = Map::new();
    let arguments = params
        .get("arguments")
        .and_then(Value::as_object)
        .unwrap_or(&empty);

    let snapshot = codex::parse(arguments, Some(env));
    let rendered = render_codex_snapshot(&snapshot, config_path, stderr, env, false);
    let lines: Vec<&str> = rendered.lines().collect();

    jsonrpc_result(
        req_id,
        json!({
            "content": [
                {
                    "type": "text",
                    "text": rendered
                }
            ],
            "structuredContent": {
                "statusline": rendered,
                "lines": lines
            },
            "isError": false
        }),
    )
}

fn jsonrpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn jsonrpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}
