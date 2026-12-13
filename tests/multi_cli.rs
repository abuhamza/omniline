mod common;

use common::{TestEnv, run_cli, strip_ansi};

const AGY_FIXTURE: &str = include_str!("fixtures/agy-payload-sample.json");
const CLAUDE_FIXTURE: &str = include_str!("fixtures/claude-payload-sample.json");
const CLAUDE_AUTOCOMPACT_FIXTURE: &str =
    include_str!("fixtures/claude-payload-autocompact-400k.json");
const CLAUDE_PRE_PROMPT_FIXTURE: &str = include_str!("fixtures/claude-payload-pre-prompt.json");
const CURSOR_FIXTURE: &str = include_str!("fixtures/cursor-payload-sample.json");
const GEMINI_CAMEL_FIXTURE: &str = include_str!("fixtures/gemini-payload-camel.json");
const GEMINI_SNAKE_FIXTURE: &str = include_str!("fixtures/gemini-payload-snake.json");

#[test]
fn claude_adapter_renders_cost_unified_quota_pacing_session_clock_and_cli_badge() {
    let env = TestEnv::new();
    env.set_now_unix(1_796_000_400);
    env.write_config(
        r#"
lines = [
  ["cli", "model", "mode", "tokens"],
  ["quota", "cost", "session_clock", "context_bar"]
]
"#,
    );

    let res = run_cli(&["render", "--cli", "claude"], CLAUDE_FIXTURE, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    let plain = strip_ansi(&res.stdout);
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 2, "got: {lines:?}");

    assert!(
        lines[0].contains("[claude]"),
        "missing cli badge: {}",
        lines[0]
    );
    assert!(
        lines[0].contains("Claude Opus 4.6 (high)"),
        "missing model/effort: {}",
        lines[0]
    );
    assert!(
        lines[0].contains("↓92.0k ↑11.5k ⚡38.0k"),
        "missing tokens: {}",
        lines[0]
    );
    assert!(
        !lines[0].contains("|  |"),
        "dangling separator from absent mode: {}",
        lines[0]
    );

    assert!(
        lines[1].contains("5h 60% ↻4h00m ▲pace"),
        "missing Claude 5h quota with pacing: {}",
        lines[1]
    );
    assert!(
        lines[1].contains("wk 22%"),
        "missing Claude weekly quota: {}",
        lines[1]
    );
    assert!(lines[1].contains("$1.42"), "missing cost: {}", lines[1]);
    assert!(
        lines[1].contains("⏱ 9m"),
        "missing session_clock (540s = 9m): {}",
        lines[1]
    );
    assert!(
        lines[1].contains("Context: [███████░░░░░░░░░] 92.0k/200.0k (46%)"),
        "missing context bar: {}",
        lines[1]
    );
}

#[test]
fn session_clock_reads_local_transcript_start_timestamp_when_payload_omits_duration() {
    let env = TestEnv::new();
    let transcript = env.root.path().join("transcript.jsonl");
    std::fs::write(
        &transcript,
        "{\"type\":\"session_start\",\"timestamp\":\"2026-11-30T00:00:00Z\"}\n{\"type\":\"message\",\"text\":\"hello\"}\n",
    )
    .expect("write transcript");

    env.set_now_unix(1_795_996_800 + 4500);
    env.write_config(r#"lines = [["model", "session_clock"]]"#);

    let payload = serde_json::json!({
        "hook_event_name": "Status",
        "transcript_path": transcript.to_string_lossy(),
        "model": { "id": "claude-sonnet-4-6", "display_name": "Claude Sonnet 4.6" }
    })
    .to_string();

    let res = run_cli(&["render", "--cli", "claude"], &payload, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    let plain = strip_ansi(&res.stdout);
    assert_eq!(plain.trim(), "Claude Sonnet 4.6 | ⏱ 1h15m");
}

#[test]
fn gemini_adapter_supports_camel_case_and_snake_case_payloads() {
    let env = TestEnv::new();
    env.write_config(
        r#"
lines = [
  ["cli", "model", "tokens"],
  ["cost", "context_bar"]
]
"#,
    );

    let camel = run_cli(&["render", "--cli", "gemini"], GEMINI_CAMEL_FIXTURE, &env);
    assert_eq!(camel.code, 0, "stderr: {}", camel.stderr);
    let plain_camel = strip_ansi(&camel.stdout);
    let lines_camel: Vec<&str> = plain_camel.lines().collect();
    assert_eq!(lines_camel.len(), 2, "got: {lines_camel:?}");
    assert!(lines_camel[0].contains("[gemini]"));
    assert!(lines_camel[0].contains("Gemini 2.5 Pro (medium)"));
    assert!(lines_camel[0].contains("↓310.0k ↑18.5k ⚡20.0k"));
    assert!(
        lines_camel[1].starts_with("Context: [█████░░░░░░░░░░░] 320.0k/1.0M (32%)"),
        "cost should auto-hide cleanly: {}",
        lines_camel[1]
    );

    let snake = run_cli(&["render", "--cli", "gemini"], GEMINI_SNAKE_FIXTURE, &env);
    assert_eq!(snake.code, 0, "stderr: {}", snake.stderr);
    let plain_snake = strip_ansi(&snake.stdout);
    assert!(plain_snake.contains("[gemini]"));
    assert!(plain_snake.contains("Gemini 2.5 Flash"));
    assert!(plain_snake.contains("↓140.0k ↑9.0k ⚡15.0k"));
    assert!(plain_snake.contains("150.0k/1.0M (15%)"));
}

#[test]
fn cursor_adapter_renders_context_and_uses_the_host_width_without_showing_token_totals() {
    let env = TestEnv::new();
    env.write_config(
        r#"
lines = [["model"]]

[overrides.cursor]
lines = [["cli", "model", "mode", "context_bar", "tokens", "cost", "quota"]]
"#,
    );

    let res = run_cli(&["render", "--cli", "cursor"], CURSOR_FIXTURE, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert_eq!(
        strip_ansi(&res.stdout).trim(),
        "[cursor] | Claude Opus 4.7 (Thinking) | auto-run | Context: [██████░░░░░░░░░░] 69.0k/200.0k (34%)"
    );

    let narrow = CURSOR_FIXTURE.replace("120", "27");
    let rendered = run_cli(&["render", "--cli", "cursor"], &narrow, &env);
    let plain = strip_ansi(&rendered.stdout);
    assert!(plain.contains("Claude Opus 4.7"), "{plain}");
    assert!(
        unicode_width::UnicodeWidthStr::width(plain.trim_end()) <= 27,
        "{plain}"
    );
    let wide = run_cli(
        &["render", "--cli", "cursor", "--width", "120"],
        &narrow,
        &env,
    );
    assert_eq!(res.stdout, wide.stdout);
}

#[test]
fn cursor_adapter_handles_an_unstarted_context_window() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["model", "context_bar", "mode", "tokens"]]"#);
    let payload = r#"{"model":{"id":"auto"},"autorun":false,"context_window":{
        "context_window_size":null,"used_percentage":null,"total_input_tokens":null,
        "total_output_tokens":null,"current_usage":null
    }}"#;
    let res = run_cli(&["render", "--cli", "cursor"], payload, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert_eq!(strip_ansi(&res.stdout).trim(), "auto");
}

#[test]
fn auto_detection_prefers_cli_payload_shape_over_model_name_and_falls_back_on_unknown_schema() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["cli", "model", "cost"]]"#);

    let r_agy = run_cli(&["render"], AGY_FIXTURE, &env);
    assert_eq!(r_agy.code, 0);
    assert_eq!(
        strip_ansi(&r_agy.stdout).trim(),
        "[agy] | Gemini 3.8 Flash (High)"
    );

    let r_claude = run_cli(&["render"], CLAUDE_FIXTURE, &env);
    assert_eq!(r_claude.code, 0);
    assert_eq!(
        strip_ansi(&r_claude.stdout).trim(),
        "[claude] | Claude Opus 4.6 (high) | $1.42"
    );

    let r_gemini = run_cli(&["render"], GEMINI_CAMEL_FIXTURE, &env);
    assert_eq!(r_gemini.code, 0);
    assert_eq!(
        strip_ansi(&r_gemini.stdout).trim(),
        "[gemini] | Gemini 2.5 Pro (medium)"
    );

    let r_cursor = run_cli(&["render"], CURSOR_FIXTURE, &env);
    assert_eq!(r_cursor.code, 0);
    assert_eq!(
        strip_ansi(&r_cursor.stdout).trim(),
        "[cursor] | Claude Opus 4.7 (Thinking)"
    );

    let unknown = r#"{"model": {"display_name": "Custom Agent"}}"#;
    let r_unknown = run_cli(&["render"], unknown, &env);
    assert_eq!(r_unknown.code, 0);
    assert_eq!(strip_ansi(&r_unknown.stdout).trim(), "Custom Agent");
}

#[test]
fn per_cli_overrides_customize_target_cli_without_affecting_others() {
    let env = TestEnv::new();
    env.write_config(
        r#"
separator = " | "
lines = [["cli", "model", "cost"]]

[overrides.claude]
separator = " :: "
lines = [["model", "cost"]]

[overrides.claude.widgets.model]
show_effort = false
"#,
    );

    let r_claude = run_cli(&["render", "--cli", "claude"], CLAUDE_FIXTURE, &env);
    assert_eq!(r_claude.code, 0);
    assert_eq!(
        strip_ansi(&r_claude.stdout).trim(),
        "Claude Opus 4.6 :: $1.42"
    );

    let r_agy = run_cli(&["render", "--cli", "agy"], AGY_FIXTURE, &env);
    assert_eq!(r_agy.code, 0);
    assert_eq!(
        strip_ansi(&r_agy.stdout).trim(),
        "[agy] | Gemini 3.8 Flash (High)"
    );
}

#[test]
fn session_clock_reads_multiline_pretty_printed_gemini_transcript() {
    let env = TestEnv::new();
    let transcript = env.root.path().join("session.json");
    std::fs::write(
        &transcript,
        "{\n  \"sessionId\": \"gem-1\",\n  \"startTime\": \"2026-11-30T00:00:00Z\",\n  \"messages\": []\n}\n",
    )
    .expect("write pretty transcript");

    env.set_now_unix(1_795_996_800 + 1800);
    env.write_config(r#"lines = [["model", "session_clock"]]"#);

    let payload = serde_json::json!({
        "model": { "displayName": "Gemini 2.5 Pro" },
        "transcriptPath": transcript.to_string_lossy()
    })
    .to_string();

    let res = run_cli(&["render", "--cli", "gemini"], &payload, &env);
    assert_eq!(res.code, 0);
    assert_eq!(strip_ansi(&res.stdout).trim(), "Gemini 2.5 Pro | ⏱ 30m");
}

#[test]
fn session_clock_reads_large_minified_json_transcript_beyond_probe_cap() {
    let env = TestEnv::new();
    let transcript = env.root.path().join("large-minified.json");
    let big_body = "x".repeat(9000);
    std::fs::write(
        &transcript,
        format!(
            "{{\"sessionId\":\"gem-2\",\"messages\":[{{\"timestamp\":\"2026-11-30T00:25:00Z\"}}],\"startTime\":\"2026-11-30T00:00:00Z\",\"payload\":\"{big_body}\"}}"
        ),
    )
    .expect("write large minified transcript");

    env.set_now_unix(1_795_996_800 + 1800);
    env.write_config(r#"lines = [["model", "session_clock"]]"#);

    let payload = serde_json::json!({
        "model": { "displayName": "Gemini 2.5 Pro" },
        "transcriptPath": transcript.to_string_lossy()
    })
    .to_string();

    let res = run_cli(&["render", "--cli", "gemini"], &payload, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert_eq!(strip_ansi(&res.stdout).trim(), "Gemini 2.5 Pro | ⏱ 30m");
}

#[test]
fn claude_1m_context_does_not_prematurely_warn_on_exceeds_200k_flag() {
    let env = TestEnv::new();
    let payload = r#"{
        "hook_event_name": "Status",
        "model": { "id": "claude-opus-4-6", "display_name": "Claude Opus 4.6" },
        "exceeds_200k_tokens": true,
        "context_window": {
            "context_window_size": 1000000,
            "used_percentage": 22
        }
    }"#;

    let res = run_cli(&["render", "--cli", "claude"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    assert!(
        !plain.contains("⚠ compact"),
        "1M Claude session at 22% should not warn compact: {plain}"
    );
}

#[test]
fn invalid_per_cli_override_reports_diagnostic_and_falls_back_cleanly() {
    let env = TestEnv::new();
    env.write_config(
        r#"
lines = [["model"]]

[overrides.claude.widgets.model]
show_effort = "not-a-bool"
"#,
    );

    let res = run_cli(&["render", "--cli", "claude"], CLAUDE_FIXTURE, &env);
    assert_eq!(res.code, 0);
    assert!(
        res.stderr.contains("overrides.claude"),
        "expected override diagnostic on stderr: {}",
        res.stderr
    );
    assert!(strip_ansi(&res.stdout).contains("Claude Opus 4.6"));
}

#[test]
fn claude_pre_prompt_payload_shows_context_window_size_with_unknown_usage() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["model", "context_bar"]]"#);
    let res = run_cli(
        &["render", "--cli", "claude", "--width", "200"],
        CLAUDE_PRE_PROMPT_FIXTURE,
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert_eq!(
        strip_ansi(&res.stdout).trim(),
        "Opus 5.5 (medium) | Context: [░░░░░░░░░░░░░░░░] –/1.0M",
        "pre-prompt Claude Code 2.1.337 payload (null used_percentage/current_usage) must show window size"
    );
}

#[test]
fn claude_pre_prompt_context_bar_compacts_without_a_percentage() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["model", "context_bar"]]"#);
    let res = run_cli(
        &["render", "--cli", "claude", "--width", "30"],
        CLAUDE_PRE_PROMPT_FIXTURE,
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    let plain = strip_ansi(&res.stdout);
    assert!(plain.contains("Ctx –"), "{plain}");
    assert!(!plain.contains('%'), "{plain}");
}

#[test]
fn claude_context_bar_omits_model_capacity_when_percentage_uses_autocompact_window() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["model", "context_bar"]]"#);
    let res = run_cli(
        &["render", "--cli", "claude", "--width", "200"],
        CLAUDE_AUTOCOMPACT_FIXTURE,
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert_eq!(
        strip_ansi(&res.stdout).trim(),
        "Opus 5.5 (medium) | Context: [██░░░░░░░░░░░░░░] 48.8k (12%)"
    );
}

#[test]
fn claude_context_bar_keeps_model_capacity_when_percentage_matches_it() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["context_bar"]]"#);
    let payload = r#"{
        "model": { "display_name": "Opus 5.5" },
        "context_window": {
            "context_window_size": 1000000,
            "used_percentage": 5,
            "total_input_tokens": 48769,
            "current_usage": { "input_tokens": 2, "cache_creation_input_tokens": 48767 }
        }
    }"#;
    let res = run_cli(
        &["render", "--cli", "claude", "--width", "200"],
        payload,
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert_eq!(
        strip_ansi(&res.stdout).trim(),
        "Context: [█░░░░░░░░░░░░░░░] 48.8k/1.0M (5%)"
    );
}
