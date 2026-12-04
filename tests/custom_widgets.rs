mod common;

use std::time::Duration;

use common::{TestEnv, run_cli, strip_ansi};

#[test]
fn custom_widget_executes_filters_via_when_and_hides_empty_cleanly() {
    let env = TestEnv::new();
    let project_dir = env.root.path().join("rust-proj");
    std::fs::create_dir_all(&project_dir).expect("create project dir");
    std::fs::write(
        project_dir.join("Cargo.toml"),
        "[package]\nname = \"demo\"\n",
    )
    .expect("write Cargo.toml");

    let (when_present, when_absent, empty_cmd) = if cfg!(windows) {
        (
            "if exist Cargo.toml (exit /b 0) else (exit /b 1)",
            "if exist package.json (exit /b 0) else (exit /b 1)",
            "echo.",
        )
    } else {
        (
            "test -f Cargo.toml",
            "test -f package.json",
            "printf '   \\n'",
        )
    };

    env.write_config(&format!(
        r#"
lines = [["model", "custom.toolchain", "custom.missing_guard", "custom.empty_out", "tokens"]]

[custom.toolchain]
command = "echo rust-1.100"
when = "{when_present}"
prefix = "🦀 "
color = "yellow"
ttl_seconds = 30

[custom.missing_guard]
command = "echo should-not-show"
when = "{when_absent}"

[custom.empty_out]
command = "{empty_cmd}"
"#
    ));

    let payload = serde_json::json!({
        "model": { "display_name": "Gemini" },
        "workspace": { "current_dir": project_dir.to_string_lossy() },
        "context_window": { "total_input_tokens": 100, "total_output_tokens": 50 }
    })
    .to_string();

    let res = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    let plain = strip_ansi(&res.stdout);
    assert_eq!(plain.trim(), "Gemini | 🦀 rust-1.100 | ↓100 ↑50");
}

#[test]
fn custom_widget_caches_output_by_ttl_and_refreshes_after_fake_clock_expiry() {
    let env = TestEnv::new();
    let work_dir = env.root.path().join("cache-proj");
    std::fs::create_dir_all(&work_dir).expect("create dir");
    let data_file = work_dir.join("status.txt");
    std::fs::write(&data_file, "v1\n").expect("write v1");

    let read_cmd = if cfg!(windows) {
        "type status.txt"
    } else {
        "cat status.txt"
    };

    env.write_config(&format!(
        r#"
lines = [["custom.ctx"]]

[custom.ctx]
command = "{read_cmd}"
ttl_seconds = 10
"#
    ));

    let payload = serde_json::json!({
        "workspace": { "current_dir": work_dir.to_string_lossy() }
    })
    .to_string();

    env.set_now_unix(1_800_000_000);
    let r1 = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(strip_ansi(&r1.stdout).trim(), "v1");

    // Mutate file on disk; within 10s TTL, cached value must be reused
    std::fs::write(&data_file, "v2\n").expect("write v2");
    env.advance(Duration::from_secs(5));
    let r2 = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(
        strip_ansi(&r2.stdout).trim(),
        "v1",
        "expected cached custom output within TTL"
    );

    // Advance past 10s TTL -> command re-executes and returns v2
    env.advance(Duration::from_secs(6));
    let r3 = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(
        strip_ansi(&r3.stdout).trim(),
        "v2",
        "expected refreshed custom output after TTL expiry"
    );
}

#[test]
fn timed_out_and_failing_custom_commands_degrade_cleanly_without_crashing() {
    let env = TestEnv::new();
    let slow_cmd = if cfg!(windows) {
        "ping -n 6 127.0.0.1 >nul && echo late"
    } else {
        "sleep 5 && echo late"
    };
    let disable_bg = cfg!(windows);

    env.write_config(&format!(
        r#"
lines = [["model", "custom.slow", "custom.bg", "custom.broken", "custom.false_when"]]

[custom.slow]
command = "{slow_cmd}"
timeout_ms = 80
ttl_seconds = 0

[custom.bg]
command = "echo ready; sleep 2 &"
disabled = {disable_bg}
timeout_ms = 80
ttl_seconds = 0

[custom.broken]
command = "exit 42"
ttl_seconds = 0

[custom.false_when]
command = "echo hidden"
when = "echo false"
ttl_seconds = 0
"#
    ));

    let payload = r#"{"model": {"display_name": "Gemini"}}"#;
    let started = std::time::Instant::now();
    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    let elapsed = started.elapsed();

    // Leave room for Windows shell startup while staying below the slow fixture's five seconds.
    let render_limit = Duration::from_secs(if cfg!(windows) { 3 } else { 1 });
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert!(
        elapsed < render_limit,
        "custom widgets blocked rendering for {elapsed:?} (limit: {render_limit:?})"
    );
    assert_eq!(strip_ansi(&res.stdout).trim(), "Gemini");
}

#[test]
fn custom_widget_drains_long_output_and_skips_control_only_lines() {
    if cfg!(windows) {
        return;
    }
    let env = TestEnv::new();
    env.write_config(
        r#"
lines = [["custom.long", "custom.ctrl"]]

[custom.long]
command = "echo ready; seq 1 20000"
ttl_seconds = 0

[custom.ctrl]
command = "printf '\\001\\002\\nvisible\\n'"
ttl_seconds = 0
"#,
    );

    let res = run_cli(&["render", "--cli", "agy"], "{}", &env);
    assert_eq!(res.code, 0);
    assert_eq!(strip_ansi(&res.stdout).trim(), "ready | visible");
}
