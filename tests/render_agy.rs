mod common;

use common::{TestEnv, run_cli, strip_ansi};

const AGY_FIXTURE: &str = include_str!("fixtures/agy-payload-sample.json");
const AGY_CEILING_FIXTURE: &str = include_str!("fixtures/agy-payload-compaction-ceiling.json");
const AGY_CEILING_ZERO_USAGE_FIXTURE: &str =
    include_str!("fixtures/agy-payload-compaction-ceiling-zero-usage.json");

#[test]
fn render_agy_fixture_shows_base_widgets_and_hides_idle_agent_state() {
    let env = TestEnv::new();
    let res = run_cli(&["render", "--cli", "agy"], AGY_FIXTURE, &env);

    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert!(
        res.stdout.contains("\x1b["),
        "expected ANSI styling in output: {:?}",
        res.stdout
    );

    let plain = strip_ansi(&res.stdout);
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 2, "expected 2 lines, got: {lines:?}");

    assert!(lines[0].contains("Gemini 3.8 Flash (High)"));
    assert!(lines[0].contains("auto · sandbox"));
    assert!(lines[0].contains("↓0 ↑0"));
    assert!(!lines[0].contains("idle"));
    assert!(lines[0].contains(" | "));
    assert!(!lines[0].contains("|  |") && !lines[0].contains("||"));

    assert!(
        lines[1].contains("Context: [░░░░░░░░░░░░░░░░] 0/1.0M (0%)"),
        "line 2 mismatch: {}",
        lines[1]
    );
}

#[test]
fn null_empty_partial_and_malformed_inputs_exit_zero_with_graceful_fallback() {
    let env = TestEnv::new();
    for bad_input in [
        "",
        "   \n",
        "null",
        "{}",
        "[]",
        "\"str\"",
        "{not valid json",
    ] {
        let res = run_cli(&["render", "--cli", "agy"], bad_input, &env);
        assert_eq!(
            res.code, 0,
            "input {bad_input:?} must exit 0; stderr={}",
            res.stderr
        );
        let plain = strip_ansi(&res.stdout);
        assert!(
            !plain.trim().is_empty(),
            "input {bad_input:?} must produce graceful fallback output"
        );
    }
}

#[test]
fn active_agent_state_effort_cache_tokens_and_compact_warning_render_cleanly() {
    let env = TestEnv::new();
    let payload = r#"{
        "model": { "id": "claude-opus-4-6", "display_name": "Claude Opus 4.6", "effort": "high" },
        "agent_state": "thinking",
        "cycle_mode": "plan",
        "sandbox": { "enabled": false },
        "context_window": {
            "total_input_tokens": 168000,
            "total_output_tokens": 8400,
            "context_window_size": 200000,
            "used_percentage": 84,
            "current_usage": {
                "input_tokens": 120000,
                "cache_read_input_tokens": 45000,
                "cache_creation_input_tokens": 3000
            }
        }
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 2, "got: {lines:?}");

    assert!(lines[0].contains("Claude Opus 4.6 (high)"));
    assert!(lines[0].contains("plan"));
    assert!(!lines[0].contains("sandbox"));
    assert!(lines[0].contains("● thinking"));
    assert!(lines[0].contains("↓168.0k ↑8.4k ⚡45.0k"));

    assert!(
        lines[1].contains("Context: [█████████████░░░] 168.0k/200.0k (84%) ⚠ compact"),
        "line 2 mismatch: {}",
        lines[1]
    );
}

#[test]
fn exceeds_200k_tokens_flag_does_not_trigger_compact_warning_below_threshold() {
    let env = TestEnv::new();
    let payload = r#"{
        "model": { "id": "gemini-3", "display_name": "Gemini 3" },
        "exceeds_200k_tokens": true,
        "context_window": {
            "context_window_size": 1048576,
            "used_percentage": 41.015625,
            "total_input_tokens": 210000
        }
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    assert!(
        !plain.contains("⚠ compact"),
        "41% of the compaction ceiling must not warn: {plain}"
    );
}

#[test]
fn partial_payload_with_missing_and_unexpected_field_types_omits_absent_widgets_cleanly() {
    let env = TestEnv::new();
    let payload = r#"{
        "model": { "id": "gemini-flash" },
        "sandbox": "unexpected-type",
        "context_window": null
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    assert_eq!(plain.trim(), "gemini-flash");
}

#[test]
fn user_toml_config_overrides_lines_widget_options_and_thresholds() {
    let env = TestEnv::new();
    env.write_config(
        r#"
separator = " :: "
lines = [
  ["agent_state", "model"],
  ["context_bar"]
]

[widgets.model]
show_effort = false

[widgets.agent_state]
hide_when_idle = false

[widgets.context_bar]
width = 10
warn_threshold = 40
compact_label = "COMPACT!"
"#,
    );

    let payload = r#"{
        "model": { "id": "m1", "display_name": "Model One", "effort": "high" },
        "agent_state": "idle",
        "context_window": {
            "context_window_size": 100000,
            "used_percentage": 50
        }
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 2, "got: {lines:?}");
    assert_eq!(lines[0], "● idle :: Model One");
    assert_eq!(
        lines[1],
        "Context: [█████░░░░░] 50.0k/100.0k (50%) COMPACT!"
    );
}

#[test]
fn explicit_config_flag_overrides_default_config_location() {
    let env = TestEnv::new();
    let custom_path = env.root.path().join("custom.toml");
    std::fs::write(
        &custom_path,
        r#"
lines = [["model"]]
"#,
    )
    .expect("write custom config");

    let res = run_cli(
        &[
            "render",
            "--cli",
            "agy",
            "--config",
            custom_path.to_str().unwrap(),
        ],
        AGY_FIXTURE,
        &env,
    );
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    assert_eq!(plain.trim(), "Gemini 3.8 Flash (High)");
}

#[test]
fn context_bar_derives_percentage_from_current_usage_when_used_percentage_omitted() {
    let env = TestEnv::new();
    let payload = r#"{
        "model": { "id": "m1", "display_name": "Model One" },
        "context_window": {
            "context_window_size": 200000,
            "current_usage": {
                "input_tokens": 170000
            }
        }
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    assert!(
        plain.contains("170.0k/200.0k (85%) ⚠ compact"),
        "expected derived percentage and compact warning: {plain}"
    );
}

#[test]
fn context_bar_handles_overflowing_current_usage_without_panicking() {
    let env = TestEnv::new();
    let payload = r#"{
        "model": { "id": "m1", "display_name": "Model One" },
        "context_window": {
            "context_window_size": 200000,
            "used_percentage": 50,
            "current_usage": {
                "input_tokens": 18446744073709551615,
                "cache_read_input_tokens": 100
            }
        }
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    assert!(
        plain.contains("100.0k/200.0k (50%)"),
        "expected percentage fallback on token sum overflow: {plain}"
    );
}

#[test]
fn context_bar_matches_host_compaction_ceiling_from_live_1_5_30_payload() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["context_bar"]]"#);
    let res = run_cli(
        &["render", "--cli", "agy", "--width", "200"],
        AGY_CEILING_FIXTURE,
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert_eq!(
        strip_ansi(&res.stdout).trim(),
        "Context: [█░░░░░░░░░░░░░░░] 18.9k/512.0k (4%)"
    );
}

#[test]
fn context_bar_keeps_host_token_count_when_current_usage_is_zeroed() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["context_bar"]]"#);
    let res = run_cli(
        &["render", "--cli", "agy", "--width", "200"],
        AGY_CEILING_ZERO_USAGE_FIXTURE,
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert_eq!(
        strip_ansi(&res.stdout).trim(),
        "Context: [█░░░░░░░░░░░░░░░] 19.0k/512.0k (4%)"
    );
}

#[test]
fn context_bar_fraction_agrees_with_percentage_near_compaction_ceiling() {
    let env = TestEnv::new();
    env.write_config(r#"lines = [["context_bar"]]"#);
    let payload = r#"{
        "model": { "display_name": "Orchestrator (Neon)" },
        "exceeds_200k_tokens": true,
        "context_window": {
            "context_window_size": 1048576,
            "used_percentage": 93.7890625,
            "total_input_tokens": 480200,
            "total_output_tokens": 256100,
            "current_usage": { "input_tokens": 2200, "cache_read_input_tokens": 444100 }
        }
    }"#;
    let res = run_cli(&["render", "--cli", "agy", "--width", "200"], payload, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert_eq!(
        strip_ansi(&res.stdout).trim(),
        "Context: [███████████████░] 480.2k/512.0k (94%) ⚠ compact"
    );
}
