mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use common::{TestEnv, run_cli, strip_ansi};
use serde_json::{Value, json};

fn parse_ndjson(output: &str) -> Vec<Value> {
    output
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("invalid json line {l:?}: {e}")))
        .collect()
}

struct LiveMcp {
    child: Child,
    replies: Receiver<Value>,
}

impl LiveMcp {
    fn start(env: &TestEnv) -> Self {
        let home = env.root.path().join("home");
        let mut child = Command::new(env!("CARGO_BIN_EXE_omniline"))
            .args(["mcp", "codex"])
            .env("CODEX_HOME", home.join(".codex"))
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_CACHE_HOME", home.join(".cache"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start Omniline");
        let output = child.stdout.take().expect("stdout pipe");
        let (sender, replies) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let line = line.expect("MCP response line");
                if sender
                    .send(serde_json::from_str(&line).expect("JSON response"))
                    .is_err()
                {
                    break;
                }
            }
        });
        Self { child, replies }
    }

    fn request(&mut self, request: &Value) -> Value {
        writeln!(self.child.stdin.as_mut().expect("stdin pipe"), "{request}")
            .expect("send MCP request");
        self.replies
            .recv_timeout(Duration::from_millis(800))
            .expect("MCP request must reply within the Codex deadline")
    }

    fn wait_for_footer(&mut self, request: &Value, expected: &str) -> Value {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let reply = self.request(request);
            let text = reply["result"]["contents"][0]["text"]
                .as_str()
                .expect("resource text");
            if text.contains(expected) {
                return reply;
            }
            assert!(Instant::now() < deadline, "missing {expected} in {text}");
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

impl Drop for LiveMcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn mcp_codex_speaks_jsonrpc_lifecycle_and_renders_statusline_with_local_session_telemetry() {
    let env = TestEnv::new();
    env.set_now_unix(1_796_000_400);
    env.write_config(
        r#"
lines = [
  ["cli", "model", "tokens"],
  ["session_clock", "context_bar"]
]

[overrides.codex]
separator = " | "
"#,
    );

    let codex_sessions = env
        .root
        .path()
        .join("home")
        .join(".codex")
        .join("sessions")
        .join("2026")
        .join("11")
        .join("30");
    std::fs::create_dir_all(&codex_sessions).expect("create codex sessions dir");
    let session_file = codex_sessions.join("rollout-2026-11-30-sess-codex-42.jsonl");
    std::fs::write(
        &session_file,
        concat!(
            "{\"timestamp\":\"2026-11-30T00:40:00Z\",\"type\":\"session_meta\",\"payload\":{\"id\":\"sess-codex-42\",\"model\":\"gpt-5.3-codex\",\"cwd\":\"/tmp/codex-proj\"}}\n",
            "{\"timestamp\":\"2026-11-30T00:59:00Z\",\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"input_tokens\":64000,\"cached_input_tokens\":22000,\"output_tokens\":4500},\"model_context_window\":256000}}}\n"
        ),
    )
    .expect("write codex session file");

    let requests = [
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "codex-cli", "version": "0.172.0" }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "render_statusline",
                "arguments": {
                    "session_id": "sess-codex-42",
                    "reasoning_effort": "high"
                }
            }
        }),
    ];
    let stdin_stream = requests
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";

    let res = run_cli(&["mcp", "codex"], &stdin_stream, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);

    let responses = parse_ndjson(&res.stdout);
    assert_eq!(responses.len(), 3, "got responses: {responses:?}");

    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "omniline");

    assert_eq!(responses[1]["id"], 2);
    let tools = responses[1]["result"]["tools"]
        .as_array()
        .expect("tools array");
    assert!(
        tools.iter().any(|t| t["name"] == "render_statusline"),
        "expected render_statusline tool: {tools:?}"
    );

    assert_eq!(responses[2]["id"], 3);
    assert_eq!(responses[2]["result"]["isError"], false);
    let rendered = responses[2]["result"]["content"][0]["text"]
        .as_str()
        .expect("rendered text");
    let plain = strip_ansi(rendered);
    assert!(plain.contains("[codex]"), "missing codex badge: {plain}");
    assert!(
        plain.contains("gpt-5.3-codex (high)"),
        "missing model/effort from local session + args: {plain}"
    );
    assert!(
        plain.contains("↓64.0k ↑4.5k ⚡22.0k"),
        "missing tokens from local session: {plain}"
    );
    assert!(
        plain.contains("⏱ 20m"),
        "missing session clock (20m elapsed): {plain}"
    );
    assert!(plain.contains("Context:"), "missing context bar: {plain}");
}

#[test]
fn mcp_codex_degrades_gracefully_when_session_missing_and_reports_jsonrpc_errors() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["cli", "model"]]"#);

    let stdin_stream = concat!(
        "{not valid json\n",
        "{\"jsonrpc\":\"2.0\",\"id\":10,\"method\":\"unknown/method\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":11,\"method\":\"tools/call\",\"params\":{\"name\":\"no_such_tool\",\"arguments\":{}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":12,\"method\":\"tools/call\",\"params\":{\"name\":\"render_statusline\",\"arguments\":{\"model\":\"o3\",\"session_id\":\"missing-session\"}}}\n"
    );

    let res = run_cli(&["mcp", "codex"], stdin_stream, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);

    let responses = parse_ndjson(&res.stdout);
    assert_eq!(responses.len(), 4, "got: {responses:?}");

    assert_eq!(responses[0]["error"]["code"], -32700);
    assert_eq!(responses[1]["id"], 10);
    assert_eq!(responses[1]["error"]["code"], -32601);
    assert_eq!(responses[2]["id"], 11);
    assert_eq!(responses[2]["error"]["code"], -32602);

    assert_eq!(responses[3]["id"], 12);
    let text = responses[3]["result"]["content"][0]["text"]
        .as_str()
        .expect("rendered text");
    assert_eq!(strip_ansi(text).trim(), "[codex] | o3");
}

#[test]
fn mcp_codex_supports_content_length_framing() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["cli", "model"]]"#);

    let body = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": {
            "name": "render_statusline",
            "arguments": { "model": "gpt-5.3-codex" }
        }
    })
    .to_string();
    let framed = format!("Content-Length: {}\r\n\r\n{body}", body.len());

    let res = run_cli(&["mcp", "codex"], &framed, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert!(
        res.stdout.starts_with("Content-Length: "),
        "expected Content-Length framed response, got: {:?}",
        res.stdout
    );
    let (_, json_part) = res
        .stdout
        .split_once("\r\n\r\n")
        .expect("Content-Length separator");
    let resp: Value = serde_json::from_str(json_part).expect("valid JSON response");
    assert_eq!(resp["id"], 7);
    let text = resp["result"]["content"][0]["text"].as_str().unwrap();
    assert_eq!(strip_ansi(text).trim(), "[codex] | gpt-5.3-codex");
}

#[test]
fn mcp_codex_exposes_statusline_resource_uses_turn_context_model_and_avoids_cache_double_count() {
    let env = TestEnv::new();
    env.set_now_unix(1_796_000_400);
    env.write_config(
        r#"
color_depth = "truecolor"
lines = [
  ["cli", "model", "tokens"],
  ["quota", "context_bar"]
]
"#,
    );

    let codex_sessions = env
        .root
        .path()
        .join("home")
        .join(".codex")
        .join("sessions")
        .join("2026")
        .join("11")
        .join("30");
    std::fs::create_dir_all(&codex_sessions).expect("create dir");
    let session_file = codex_sessions.join("rollout-2026-11-30-sess-turn-99.jsonl");
    std::fs::write(
        &session_file,
        concat!(
            "{\"timestamp\":\"2026-11-30T00:00:00Z\",\"type\":\"session_meta\",\"payload\":{\"id\":\"sess-turn-99\",\"model_provider\":\"openai\",\"cwd\":\"/tmp/p\"}}\n",
            "{\"timestamp\":\"2026-11-30T00:10:00Z\",\"type\":\"turn_context\",\"payload\":{\"model\":\"gpt-5.3-codex\"}}\n",
            "{\"timestamp\":\"2026-11-30T00:59:00Z\",\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"input_tokens\":64000,\"cached_input_tokens\":22000,\"output_tokens\":4500},\"model_context_window\":256000},\"rate_limits\":{\"primary\":{\"used_percent\":40.0,\"window_minutes\":10080,\"resets_in_seconds\":432000}}}}\n"
        ),
    )
    .expect("write rollout");

    let requests = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "resources/list", "params": {} }),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "resources/read",
            "params": {
                "uri": "ui://omniline/statusline",
                "_meta": {
                    "com.openai/codex-statusline-state": {
                        "account": { "rate_limits": [] },
                        "app": { "cli_version": "0.172.0", "display_mode": "standard" },
                        "config": { "statusline_items": [] },
                        "thread": {
                            "id": "sess-turn-99",
                            "name": null,
                            "agent": { "state": "ready" },
                            "model": { "provider": "openai" },
                            "workspace": { "cwd": "/tmp/p" },
                            "usage": {
                                "context": {
                                    "context_window_size": 256000,
                                    "used_tokens": 64000,
                                    "used_percentage": 25
                                }
                            }
                        }
                    }
                }
            }
        }),
        json!({}),
    ];
    let mut mcp = LiveMcp::start(&env);
    let responses = [
        mcp.request(&requests[0]),
        mcp.request(&requests[1]),
        mcp.wait_for_footer(&requests[2], "gpt-5.3-codex"),
        mcp.request(&requests[3]),
    ];
    assert_eq!(responses.len(), 4, "got: {responses:?}");

    assert_eq!(
        responses[0]["result"]["tools"][0]["_meta"]["openai/ui"]["entrypoints"][0],
        json!({ "type": "statusline", "resourceUri": "ui://omniline/statusline" })
    );
    assert_eq!(
        responses[1]["result"]["resources"][0]["uri"],
        "ui://omniline/statusline"
    );

    let ui_json: Value = serde_json::from_str(
        responses[2]["result"]["contents"][0]["text"]
            .as_str()
            .expect("resource text"),
    )
    .expect("ui json");
    let children = ui_json["children"].as_array().expect("Codex UI text spans");
    let plain: String = children
        .iter()
        .map(|child| {
            child
                .as_str()
                .unwrap_or_else(|| child["children"][0].as_str().unwrap())
        })
        .collect();
    assert!(!plain.contains('\x1b'));
    let (first, second) = plain.split_once('\n').expect("two configured rows");
    assert!(
        first.contains("gpt-5.3-codex") && !first.contains("openai"),
        "expected turn_context model, not model_provider: {plain}"
    );
    assert!(children.iter().any(|child| {
        child["props"]["color"] == "status-model" && child["children"][0] == "gpt-5.3-codex"
    }));
    assert!(
        second.contains("64.0k/256.0k (25%)"),
        "expected active context without double-counting cached tokens: {plain}"
    );
    assert!(
        second.contains("wk 40%"),
        "expected primary bucket with window_minutes=10080 classified as wk: {plain}"
    );
    assert_eq!(responses[3]["error"]["code"], -32600);
}

#[test]
fn mcp_codex_keeps_configured_rows_with_no_color() {
    let env = TestEnv::new().with_var("NO_COLOR", "1");
    env.write_config(r#"lines = [["cli"], ["model"]]"#);
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "resources/read",
        "params": {
            "uri": "ui://omniline/statusline",
            "arguments": { "model": "fixture-model" }
        }
    });
    let result = run_cli(&["mcp", "codex"], &format!("{request}\n"), &env);
    let responses = parse_ndjson(&result.stdout);
    let text = responses[0]["result"]["contents"][0]["text"]
        .as_str()
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(text).unwrap(),
        "[codex]\nfixture-model"
    );
}

#[cfg(unix)]
#[test]
fn live_codex_footer_stays_responsive_during_slow_widget_refresh() {
    let env = TestEnv::new();
    env.write_config(
        r#"
lines = [["model", "custom.workspace"]]

[custom.workspace]
command = 'sleep 1.3; printf "widget-%s" "${PWD##*/}"'
ttl_seconds = 0
timeout_ms = 2500
"#,
    );
    let first = env.root.path().join("first");
    let second = env.root.path().join("second");
    std::fs::create_dir(&first).expect("first workspace");
    std::fs::create_dir(&second).expect("second workspace");
    let request = |cwd: Option<&std::path::Path>, model: &str| {
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "resources/read",
            "params": {
                "uri": "ui://omniline/statusline",
                "_meta": { "com.openai/codex-statusline-state": {
                    "thread": { "id": "test-thread", "model": { "id": model },
                                "workspace": { "cwd": cwd } }
                }}
            }
        })
    };
    let sessions = env.root.path().join("home/.codex/sessions");
    std::fs::create_dir_all(&sessions).expect("rollout directory");
    let record_rollout = |cwd: &std::path::Path, model: &str| {
        let record = json!({"type": "turn_context", "payload": {"model": model, "cwd": cwd}});
        std::fs::write(
            sessions.join("rollout-test-thread.jsonl"),
            format!("{record}\n"),
        )
        .expect("write fixture rollout");
    };
    record_rollout(&first, "rollout-model");
    let mut mcp = LiveMcp::start(&env);
    let initial = mcp.wait_for_footer(&request(None, ""), "rollout-model");
    let initial_text = initial["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(!initial_text.contains("widget-first"));

    let updated = mcp.wait_for_footer(&request(None, "updated-model"), "widget-first");
    assert!(
        updated["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("updated-model")
    );

    record_rollout(&second, "other-model");
    let other = mcp.wait_for_footer(&request(None, ""), "other-model");
    assert!(
        !other["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("widget-first")
    );
    mcp.wait_for_footer(&request(None, ""), "widget-second");
    let explicit = mcp.request(&request(Some(&first), "explicit-model"));
    let text = explicit["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(text.contains("explicit-model"));
    assert!(!text.contains("widget-second"));

    env.write_config("lines = [[\"cli\"]]");
    let edited = mcp.wait_for_footer(&request(None, ""), "[codex]");
    let text = edited["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(!text.contains("other-model"));
    assert!(!text.contains("widget-second"));
}

#[cfg(any(unix, windows))]
#[test]
#[ignore]
fn slow_widget_descendant_fixture() {
    let Some(marker_path) = std::env::var_os("OMNILINE_TEST_WIDGET_STARTED") else {
        return;
    };
    let marker = std::path::PathBuf::from(marker_path);
    let tmp = marker.with_extension("tmp");
    std::fs::write(&tmp, std::process::id().to_string()).expect("write widget pid");
    std::fs::rename(&tmp, &marker).expect("publish widget pid");
    std::thread::sleep(Duration::from_secs(30));
}

#[cfg(any(unix, windows))]
#[test]
fn live_codex_mcp_stops_a_running_widget_when_stdin_closes() {
    let env = TestEnv::new();
    #[cfg(unix)]
    let command = "sh ./widget.sh";
    #[cfg(windows)]
    let command = r".\widget.cmd";
    env.write_config(&format!(
        r#"
lines = [["cli", "custom.slow"]]
[custom.slow]
command = '{command}'
timeout_ms = 5000
"#,
    ));
    let workspace = env.root.path().join("work");
    std::fs::create_dir(&workspace).expect("workspace");
    let test_exe = std::env::current_exe().expect("current test binary");
    let exe = test_exe.to_str().expect("utf-8 test binary path");
    #[cfg(unix)]
    {
        let escaped = exe.replace('\'', "'\\''");
        std::fs::write(
            workspace.join("widget.sh"),
            format!(
                "OMNILINE_TEST_WIDGET_STARTED=started '{escaped}' --ignored --exact slow_widget_descendant_fixture --nocapture; exit 0\n"
            ),
        )
        .expect("write Unix widget fixture");
    }
    #[cfg(windows)]
    {
        let exe = exe.strip_prefix(r"\\?\").unwrap_or(exe);
        std::fs::write(
            workspace.join("widget.cmd"),
            format!(
                "@echo off\r\nset \"OMNILINE_TEST_WIDGET_STARTED=started\"\r\n\"{exe}\" --ignored --exact slow_widget_descendant_fixture --nocapture\r\n"
            ),
        )
        .expect("write Windows widget fixture");
    }
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "resources/read",
        "params": {
            "uri": "ui://omniline/statusline",
            "_meta": { "com.openai/codex-statusline-state": {
                "thread": { "workspace": { "cwd": workspace } }
            }}
        }
    });
    let mut mcp = LiveMcp::start(&env);
    mcp.request(&request);
    let started = workspace.join("started");
    let deadline = Instant::now() + Duration::from_secs(4);
    let marker = loop {
        if let Ok(marker) = std::fs::read_to_string(&started)
            && !marker.trim().is_empty()
        {
            break marker;
        }
        assert!(Instant::now() < deadline, "widget did not start");
        std::thread::sleep(Duration::from_millis(10));
    };
    let pid = marker.trim().parse::<u32>().expect("widget descendant PID");
    assert_ne!(pid, mcp.child.id());
    #[cfg(windows)]
    let descendant = {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};

        // SAFETY: Win32 FFI call requesting PROCESS_SYNCHRONIZE on the spawned descendant PID.
        let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        assert!(!raw.is_null(), "open widget descendant process");
        // SAFETY: OpenProcess returned a non-null, exclusively owned handle.
        unsafe { OwnedHandle::from_raw_handle(raw) }
    };
    #[cfg(unix)]
    assert!(
        unix_process_alive(pid),
        "widget descendant was not alive before disconnect"
    );

    drop(mcp.child.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(status) = mcp.child.try_wait().expect("check process status") {
            assert!(status.success());
            break;
        }
        assert!(
            Instant::now() < deadline,
            "provider stayed alive after stdin closed"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::{
            Foundation::WAIT_OBJECT_0, System::Threading::WaitForSingleObject,
        };

        // SAFETY: descendant is an owned handle that stays live for the duration of the wait.
        let wait = unsafe { WaitForSingleObject(descendant.as_raw_handle(), 2000) };
        assert_eq!(
            wait, WAIT_OBJECT_0,
            "widget descendant remained alive after disconnect"
        );
    }
    #[cfg(unix)]
    {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if !unix_process_alive(pid) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "widget descendant remained alive after disconnect"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(unix)]
fn unix_process_alive(pid: u32) -> bool {
    let Ok(output) = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let state = String::from_utf8_lossy(&output.stdout);
    let trimmed = state.trim();
    !trimmed.is_empty() && !trimmed.starts_with('Z')
}

fn footer_plain_text(reply: &Value) -> String {
    let text = reply["result"]["contents"][0]["text"]
        .as_str()
        .expect("resource text");
    let ui_json: Value = serde_json::from_str(text).expect("ui json");
    if let Some(plain) = ui_json.as_str() {
        return plain.to_string();
    }
    ui_json["children"]
        .as_array()
        .expect("Codex UI text spans")
        .iter()
        .map(|child| {
            child
                .as_str()
                .unwrap_or_else(|| child["children"][0].as_str().unwrap())
        })
        .collect()
}

struct ChannelReader {
    rx: Receiver<Vec<u8>>,
    buf: Vec<u8>,
    pos: usize,
}

impl std::io::Read for ChannelReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let data = self.fill_buf()?;
        let n = data.len().min(out.len());
        out[..n].copy_from_slice(&data[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl BufRead for ChannelReader {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        while self.pos >= self.buf.len() {
            match self.rx.recv() {
                Ok(chunk) => {
                    self.buf = chunk;
                    self.pos = 0;
                }
                Err(_) => {
                    self.buf.clear();
                    self.pos = 0;
                    return Ok(&[]);
                }
            }
        }
        Ok(&self.buf[self.pos..])
    }

    fn consume(&mut self, amt: usize) {
        self.pos = (self.pos + amt).min(self.buf.len());
    }
}

struct ChannelWriter {
    tx: mpsc::Sender<Value>,
    buf: Vec<u8>,
}

impl Write for ChannelWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(data);
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line = self.buf.drain(..=pos).collect::<Vec<_>>();
            let text = String::from_utf8_lossy(&line);
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                let val: Value = serde_json::from_str(trimmed).expect("valid MCP JSON response");
                let _ = self.tx.send(val);
            }
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn with_in_process_mcp<F>(env: &TestEnv, f: F)
where
    F: FnOnce(&mut dyn FnMut(&Value) -> Value, &mut dyn FnMut(&Value, &str) -> String),
{
    let (req_tx, req_rx) = mpsc::channel::<Vec<u8>>();
    let (resp_tx, resp_rx) = mpsc::channel::<Value>();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let reader = ChannelReader {
                rx: req_rx,
                buf: Vec::new(),
                pos: 0,
            };
            let mut writer = ChannelWriter {
                tx: resp_tx,
                buf: Vec::new(),
            };
            let mut stderr = Vec::new();
            let code = omniline::mcp::serve_codex(reader, &mut writer, &mut stderr, None, env);
            assert_eq!(code, 0, "stderr: {}", String::from_utf8_lossy(&stderr));
        });

        let mut request = |payload: &Value| -> Value {
            let mut bytes = payload.to_string().into_bytes();
            bytes.push(b'\n');
            req_tx.send(bytes).expect("send MCP request");
            resp_rx
                .recv_timeout(Duration::from_secs(2))
                .expect("receive MCP response")
        };

        let mut wait_for_footer = |payload: &Value, expected: &str| -> String {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let mut bytes = payload.to_string().into_bytes();
                bytes.push(b'\n');
                req_tx.send(bytes).expect("send MCP request");
                let reply = resp_rx
                    .recv_timeout(Duration::from_secs(2))
                    .expect("receive MCP response");
                let plain = footer_plain_text(&reply);
                if plain.contains(expected) {
                    return plain;
                }
                assert!(
                    Instant::now() < deadline,
                    "missing {expected:?} in {plain:?}"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        };

        f(&mut request, &mut wait_for_footer);
        drop(req_tx);
    });
}

#[test]
fn mcp_codex_pre_prompt_renders_model_window_zero_tokens_and_switches_models() {
    let env = TestEnv::new();
    env.write_config(
        r#"
lines = [
  ["model", "context_bar", "tokens"],
  ["quota", "session_clock"],
  ["mode"]
]
"#,
    );
    let codex_home = env.root.path().join("home").join(".codex");
    std::fs::create_dir_all(&codex_home).expect("create codex home");
    std::fs::write(
        codex_home.join("models_cache.json"),
        json!({
            "models": [
                {
                    "slug": "gpt-6.2-sol",
                    "display_name": "GPT-6.2-Sol",
                    "context_window": 272000
                },
                {
                    "slug": "gpt-6-max",
                    "display_name": "GPT-6-Max",
                    "context_window": 1000000,
                    "effective_context_window_percent": 100
                }
            ]
        })
        .to_string(),
    )
    .expect("write models_cache.json");

    let make_request = |model_id: &str, display_name: &str| {
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "resources/read",
            "params": {
                "uri": "ui://omniline/statusline",
                "_meta": {
                    "com.openai/codex-statusline-state": {
                        "account": {
                            "rate_limits": [{
                                "limit_id": "codex",
                                "primary_limit": {
                                    "used_percent": 0.0,
                                    "window_minutes": 300,
                                    "resets_in_seconds": 17940
                                },
                                "secondary_limit": {
                                    "used_percent": 3.0,
                                    "window_minutes": 10080,
                                    "resets_in_seconds": 558000
                                }
                            }]
                        },
                        "thread": {
                            "id": null,
                            "model": {
                                "id": model_id,
                                "display_name": display_name,
                                "reasoning_level": "medium"
                            },
                            "approval": { "policy": "on-request" },
                            "permissions": { "type": "workspace-write" },
                            "usage": {
                                "context": {
                                    "context_window_size": null,
                                    "used_tokens": null,
                                    "used_percentage": null
                                },
                                "total": null
                            }
                        }
                    }
                }
            }
        })
    };

    let mut mcp = LiveMcp::start(&env);
    let initial_request = make_request("gpt-6.2-sol", "GPT-6.2-Sol");
    let deadline = Instant::now() + Duration::from_secs(5);
    let plain = loop {
        let reply = mcp.request(&initial_request);
        let text = footer_plain_text(&reply);
        if text == "loading status line" {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for statusline"
            );
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        assert!(
            !text.contains("–/–"),
            "first rendered frame must not flicker through –/– when models_cache.json defines the model: {text}"
        );
        break text;
    };
    let rows: Vec<&str> = plain.lines().collect();
    assert_eq!(rows.len(), 3, "expected 3 rows, got: {rows:?}");
    assert_eq!(
        rows[0],
        "GPT-6.2-Sol (medium) | Context: [░░░░░░░░░░░░░░░░] –/258.4k | ↓0 ↑0"
    );
    assert!(
        !rows[0].contains('⚡'),
        "cache should hide when 0: {rows:?}"
    );
    assert!(rows[1].contains("5h 0%"), "missing 5h quota: {}", rows[1]);
    assert!(rows[1].contains("wk 3%"), "missing wk quota: {}", rows[1]);
    assert!(
        rows[1].contains("⏱ "),
        "missing live session clock: {}",
        rows[1]
    );
    assert_eq!(rows[2], "on-request · sandbox");

    let switched = mcp.request(&make_request("gpt-6-max", "GPT-6-Max"));
    let switched_plain = footer_plain_text(&switched);
    let switched_rows: Vec<&str> = switched_plain.lines().collect();
    assert_eq!(
        switched_rows[0],
        "GPT-6-Max (medium) | Context: [░░░░░░░░░░░░░░░░] –/1.0M | ↓0 ↑0"
    );
}

#[test]
fn mcp_codex_pre_prompt_without_model_catalog_renders_unknown_window_and_compacts() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "resources/read",
        "params": {
            "uri": "ui://omniline/statusline",
            "_meta": {
                "com.openai/codex-statusline-state": {
                    "thread": {
                        "id": null,
                        "model": {
                            "id": "unlisted-model",
                            "display_name": "Unlisted Model",
                            "reasoning_level": "medium"
                        },
                        "usage": null
                    }
                }
            }
        }
    });

    let wide_env = TestEnv::new().with_var("COLUMNS", "160");
    wide_env.write_config(r#"lines = [["model", "context_bar", "tokens", "session_clock"]]"#);
    with_in_process_mcp(&wide_env, |_, wait_for_footer| {
        let plain = wait_for_footer(&request, "–/–");
        assert_eq!(
            plain,
            "Unlisted Model (medium) | Context: [░░░░░░░░░░░░░░░░] –/– | ↓0 ↑0 | ⏱ 0s"
        );
    });

    let narrow_env = TestEnv::new().with_var("COLUMNS", "30");
    narrow_env.write_config(r#"lines = [["model", "context_bar"]]"#);
    with_in_process_mcp(&narrow_env, |_, wait_for_footer| {
        let plain = wait_for_footer(&request, "Ctx –");
        assert!(plain.contains("Ctx –"), "{plain}");
        assert!(!plain.contains('%'), "{plain}");
    });
}

#[test]
fn mcp_codex_pre_prompt_clock_ticks_promotes_transitions_to_rollout_and_resets_on_new() {
    let env = TestEnv::new();
    env.set_now_unix(1_796_000_000);
    env.write_config(
        r#"
lines = [
  ["model", "context_bar", "tokens"],
  ["session_clock"]
]
"#,
    );
    let codex_home = env.root.path().join("home").join(".codex");
    std::fs::create_dir_all(&codex_home).expect("create codex home");
    std::fs::write(
        codex_home.join("models_cache.json"),
        json!({
            "models": [{
                "slug": "gpt-6-luna",
                "display_name": "GPT-6-Luna",
                "context_window": 272000,
                "effective_context_window_percent": 95
            }]
        })
        .to_string(),
    )
    .expect("write models_cache.json");

    let cwd = env.root.path().join("home").join("proj");
    std::fs::create_dir_all(&cwd).expect("create cwd");

    let pre_prompt = |thread_id: Option<&str>| {
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "resources/read",
            "params": {
                "uri": "ui://omniline/statusline",
                "_meta": {
                    "com.openai/codex-statusline-state": {
                        "thread": {
                            "id": thread_id,
                            "model": {
                                "id": "gpt-6-luna",
                                "display_name": "GPT-6-Luna",
                                "reasoning_level": "medium"
                            },
                            "workspace": { "cwd": cwd },
                            "usage": null
                        }
                    }
                }
            }
        })
    };

    with_in_process_mcp(&env, |request, wait_for_footer| {
        let initial = wait_for_footer(&pre_prompt(None), "–/258.4k");
        assert_eq!(
            initial,
            "GPT-6-Luna (medium) | Context: [░░░░░░░░░░░░░░░░] –/258.4k | ↓0 ↑0\n⏱ 0s"
        );

        env.advance(Duration::from_secs(37));
        let ticked = footer_plain_text(&request(&pre_prompt(None)));
        assert_eq!(
            ticked,
            "GPT-6-Luna (medium) | Context: [░░░░░░░░░░░░░░░░] –/258.4k | ↓0 ↑0\n⏱ 37s"
        );

        let promoted = footer_plain_text(&request(&pre_prompt(Some("sess-1"))));
        assert!(
            promoted.ends_with("⏱ 37s"),
            "expected promoted thread to preserve 37s clock: {promoted}"
        );

        let sessions_dir = codex_home
            .join("sessions")
            .join("2026")
            .join("11")
            .join("30");
        std::fs::create_dir_all(&sessions_dir).expect("create sessions dir");
        std::fs::write(
            sessions_dir.join("rollout-2026-11-30-sess-1.jsonl"),
            concat!(
                "{\"timestamp\":1795999979,\"type\":\"session_meta\",\"payload\":{\"id\":\"sess-1\",\"model\":\"gpt-6-luna\"}}\n",
                "{\"timestamp\":1796000037,\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"input_tokens\":171900,\"cached_input_tokens\":155000,\"output_tokens\":592},\"last_token_usage\":{\"input_tokens\":28300},\"model_context_window\":258400}}}\n"
            ),
        )
        .expect("write rollout");

        let post_prompt = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "resources/read",
            "params": {
                "uri": "ui://omniline/statusline",
                "_meta": {
                    "com.openai/codex-statusline-state": {
                        "thread": {
                            "id": "sess-1",
                            "model": {
                                "id": "gpt-6-luna",
                                "display_name": "GPT-6-Luna",
                                "reasoning_level": "medium"
                            },
                            "workspace": { "cwd": cwd },
                            "usage": {
                                "context": {
                                    "context_window_size": 258400,
                                    "used_tokens": 28300,
                                    "used_percentage": 7
                                },
                                "total": {
                                    "total_input_tokens": 171900,
                                    "output_tokens": 592,
                                    "cache_read_input_tokens": 155000
                                }
                            }
                        }
                    }
                }
            }
        });
        let after = wait_for_footer(&post_prompt, "⏱ 58s");
        assert_eq!(
            after,
            "GPT-6-Luna (medium) | Context: [█░░░░░░░░░░░░░░░] 28.3k/258.4k (7%) | ↓171.9k ↑592 ⚡155.0k\n⏱ 58s"
        );

        let new_thread = footer_plain_text(&request(&pre_prompt(Some("sess-2"))));
        assert_eq!(
            new_thread,
            "GPT-6-Luna (medium) | Context: [░░░░░░░░░░░░░░░░] –/258.4k | ↓0 ↑0\n⏱ 0s"
        );
    });
}

#[test]
fn mcp_codex_honors_config_window_clamp_and_custom_catalog() {
    let make_req = |model_id: &str| {
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "resources/read",
            "params": {
                "uri": "ui://omniline/statusline",
                "_meta": {
                    "com.openai/codex-statusline-state": {
                        "thread": {
                            "id": null,
                            "model": { "id": model_id },
                            "usage": null
                        }
                    }
                }
            }
        })
    };

    let env = TestEnv::new();
    env.set_now_unix(1_796_000_500);
    env.write_config(r#"lines = [["model", "context_bar", "session_clock"]]"#);
    let codex_home = env.root.path().join("home").join(".codex");
    std::fs::create_dir_all(&codex_home).expect("create codex home");
    std::fs::write(
        codex_home.join("custom-models.json"),
        json!({
            "models": [
                {
                    "slug": "gpt-6-sol",
                    "display_name": "GPT-6-Sol",
                    "context_window": 272000,
                    "max_context_window": 400000,
                    "effective_context_window_percent": 90
                },
                {
                    "slug": "gpt-6-open",
                    "display_name": "GPT-6-Open",
                    "context_window": 272000,
                    "effective_context_window_percent": 100
                }
            ]
        })
        .to_string(),
    )
    .expect("write custom catalog");
    std::fs::write(
        codex_home.join("config.toml"),
        "model_context_window = 500000\nmodel_catalog_json = \"custom-models.json\"\n",
    )
    .expect("write codex config.toml");

    with_in_process_mcp(&env, |request, wait_for_footer| {
        let clamped = wait_for_footer(&make_req("gpt-6-sol"), "–/360.0k");
        assert_eq!(
            clamped,
            "gpt-6-sol | Context: [░░░░░░░░░░░░░░░░] –/360.0k | ⏱ 0s"
        );

        let raised = footer_plain_text(&request(&make_req("gpt-6-open")));
        assert_eq!(
            raised,
            "gpt-6-open | Context: [░░░░░░░░░░░░░░░░] –/500.0k | ⏱ 0s"
        );
    });

    let fallback_env = TestEnv::new();
    fallback_env.write_config(r#"lines = [["model", "context_bar"]]"#);
    let fallback_codex_home = fallback_env.root.path().join("home").join(".codex");
    std::fs::create_dir_all(&fallback_codex_home).expect("create codex home");
    std::fs::write(
        fallback_codex_home.join("config.toml"),
        "model_context_window = 200000\n",
    )
    .expect("write codex config.toml");

    with_in_process_mcp(&fallback_env, |_, wait_for_footer| {
        let unlisted = wait_for_footer(&make_req("other-model"), "–/190.0k");
        assert_eq!(
            unlisted,
            "other-model | Context: [░░░░░░░░░░░░░░░░] –/190.0k"
        );
    });
}

#[test]
fn mcp_codex_lru_eviction_preserves_active_long_running_session_clock() {
    let env = TestEnv::new();
    env.set_now_unix(1_796_000_000);
    env.write_config(r#"lines = [["model", "session_clock"]]"#);

    let req_for = |thread_id: &str| {
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "resources/read",
            "params": {
                "uri": "ui://omniline/statusline",
                "_meta": {
                    "com.openai/codex-statusline-state": {
                        "thread": {
                            "id": thread_id,
                            "model": { "id": "gpt-6-luna", "display_name": "GPT-6-Luna" },
                            "usage": null
                        }
                    }
                }
            }
        })
    };

    with_in_process_mcp(&env, |request, wait_for_footer| {
        let initial = wait_for_footer(&req_for("long-lived"), "⏱ 0s");
        assert_eq!(initial, "GPT-6-Luna | ⏱ 0s");

        for i in 0..35 {
            env.advance(Duration::from_secs(1));
            let _ = request(&req_for(&format!("transient-{i}")));
            if i % 10 == 0 {
                let _ = request(&req_for("long-lived"));
            }
        }
        env.advance(Duration::from_secs(5));

        let active = footer_plain_text(&request(&req_for("long-lived")));
        assert_eq!(active, "GPT-6-Luna | ⏱ 40s");

        let evicted = footer_plain_text(&request(&req_for("transient-0")));
        assert_eq!(evicted, "GPT-6-Luna | ⏱ 0s");
    });
}

#[test]
fn mcp_codex_parses_rollout_record_starting_at_exact_tail_seek_boundary() {
    const TAIL_WINDOW_BYTES: usize = 512 * 1024;

    let env = TestEnv::new();
    env.set_now_unix(1_796_000_400);
    env.write_config(r#"lines = [["cli", "model", "tokens"]]"#);

    let codex_sessions = env
        .root
        .path()
        .join("home")
        .join(".codex")
        .join("sessions")
        .join("2026")
        .join("11")
        .join("30");
    std::fs::create_dir_all(&codex_sessions).expect("create codex sessions dir");

    let session_meta = "{\"timestamp\":\"2026-11-30T00:00:00Z\",\"type\":\"session_meta\",\"payload\":{\"id\":\"sess-boundary\",\"model\":\"gpt-5-initial\",\"cwd\":\"/tmp/p\"}}\n";
    let head_filler = "{\"timestamp\":\"2026-11-30T00:01:00Z\",\"type\":\"response_item\",\"payload\":{\"text\":\"filler-before-tail\"}}\n";
    let boundary_turn = "{\"timestamp\":\"2026-11-30T00:10:00Z\",\"type\":\"turn_context\",\"payload\":{\"model\":\"gpt-5.3-codex\"}}\n";
    let token_record = "{\"timestamp\":\"2026-11-30T00:11:00Z\",\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"input_tokens\":64000,\"cached_input_tokens\":22000,\"output_tokens\":4500},\"model_context_window\":256000}}}\n";
    let tail_prefix = "{\"timestamp\":\"2026-11-30T00:12:00Z\",\"type\":\"response_item\",\"payload\":{\"text\":\"";
    let tail_suffix = "\"}}\n";
    let tail_pad_len = TAIL_WINDOW_BYTES
        - boundary_turn.len()
        - token_record.len()
        - tail_prefix.len()
        - tail_suffix.len();
    let tail_filler = format!("{tail_prefix}{}{tail_suffix}", "x".repeat(tail_pad_len));
    assert_eq!(
        boundary_turn.len() + token_record.len() + tail_filler.len(),
        TAIL_WINDOW_BYTES
    );

    let exact_file = codex_sessions.join("rollout-2026-11-30-sess-boundary.jsonl");
    std::fs::write(
        &exact_file,
        format!("{session_meta}{head_filler}{boundary_turn}{token_record}{tail_filler}"),
    )
    .expect("write exact-boundary rollout");

    let req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "render_statusline",
            "arguments": { "session_id": "sess-boundary" }
        }
    })
    .to_string()
        + "\n";

    let res = run_cli(&["mcp", "codex"], &req, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    let responses = parse_ndjson(&res.stdout);
    let rendered = responses[0]["result"]["content"][0]["text"]
        .as_str()
        .expect("rendered text");
    let plain = strip_ansi(rendered);
    assert!(
        plain.contains("gpt-5.3-codex"),
        "expected boundary turn_context model to be preserved, got: {plain}"
    );
    assert!(
        plain.contains("↓64.0k ↑4.5k ⚡22.0k"),
        "expected token_count record in tail window, got: {plain}"
    );

    let mid_line_file = codex_sessions.join("rollout-2026-11-30-sess-midline.jsonl");
    let mid_tail_filler = format!("{tail_prefix}y{}{tail_suffix}", "x".repeat(tail_pad_len));
    std::fs::write(
        &mid_line_file,
        format!("{session_meta}{head_filler}{boundary_turn}{token_record}{mid_tail_filler}"),
    )
    .expect("write mid-line rollout");

    let mid_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "render_statusline",
            "arguments": { "session_id": "sess-midline" }
        }
    })
    .to_string()
        + "\n";

    let mid_res = run_cli(&["mcp", "codex"], &mid_req, &env);
    assert_eq!(mid_res.code, 0, "stderr: {}", mid_res.stderr);
    let mid_responses = parse_ndjson(&mid_res.stdout);
    let mid_rendered = mid_responses[0]["result"]["content"][0]["text"]
        .as_str()
        .expect("rendered text");
    let mid_plain = strip_ansi(mid_rendered);
    assert!(
        mid_plain.contains("gpt-5-initial"),
        "expected mid-line partial turn_context to be skipped cleanly, got: {mid_plain}"
    );
    assert!(
        mid_plain.contains("↓64.0k ↑4.5k ⚡22.0k"),
        "expected subsequent complete token_count record to be parsed, got: {mid_plain}"
    );
}
