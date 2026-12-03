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
    env.set_now_unix(1_796_000_400); // 2026-11-30T01:00:00Z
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

    // Create a realistic local Codex session JSONL under $HOME/.codex/sessions/2026/11/30/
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
    // Notification must not produce a response -> exactly 3 responses (ids 1, 2, 3)
    assert_eq!(responses.len(), 3, "got responses: {responses:?}");

    // 1. initialize
    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "omniline");

    // 2. tools/list
    assert_eq!(responses[1]["id"], 2);
    let tools = responses[1]["result"]["tools"]
        .as_array()
        .expect("tools array");
    assert!(
        tools.iter().any(|t| t["name"] == "render_statusline"),
        "expected render_statusline tool: {tools:?}"
    );

    // 3. tools/call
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

    // Server recovered from errors and rendered gracefully despite missing session file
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
        json!({}), // invalid JSON-RPC envelope -> must reply with -32600, not silently drop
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

        // Request a handle that only waits on the descendant being tested.
        let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        assert!(!raw.is_null(), "open widget descendant process");
        // OpenProcess returned a new, owned handle.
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

        // The owned handle remains live through the wait.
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
