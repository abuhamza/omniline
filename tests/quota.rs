mod common;

use common::{TestEnv, run_cli, strip_ansi};

const AGY_FIXTURE: &str = include_str!("fixtures/agy-payload-sample.json");

#[test]
fn agy_fixture_renders_all_four_quota_buckets_with_used_percent_and_countdown() {
    let env = TestEnv::new();
    // Reference time for the synthetic agy quota reset windows.
    env.set_now_unix(1_735_689_600);
    let res = run_cli(&["render", "--cli", "agy"], AGY_FIXTURE, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);

    let plain = strip_ansi(&res.stdout);
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 2, "got: {lines:?}");

    let l2 = lines[1];
    assert!(l2.contains("G 5h 27% ↻4h01m"), "missing G 5h: {l2}");
    assert!(l2.contains("G wk 11% ↻4d23h"), "missing G wk: {l2}");
    assert!(l2.contains("3P 5h 6% ↻4h41m"), "missing 3P 5h: {l2}");
    assert!(l2.contains("3P wk 3% ↻6d23h"), "missing 3P wk: {l2}");
    assert!(
        !l2.contains("▲pace"),
        "normal fixture buckets should not trigger over-pace: {l2}"
    );
    assert!(
        !l2.contains("⚠ G") && !l2.contains("⚠ 3P"),
        "normal fixture buckets should not trigger quota warning: {l2}"
    );
}

#[test]
fn fake_clock_drives_warning_resets_soon_and_over_pace_states() {
    let env = TestEnv::new();
    // Base timestamp: 2026-11-30T00:00:00Z = 1795996800
    let base_unix: u64 = 1_795_996_800;
    // Set clock to 2026-11-30T01:00:00Z (1h into a 5h window, 4h left before 05:00:00Z)
    env.set_now_unix(base_unix + 3600);

    let payload = r#"{
        "model": { "id": "m1", "display_name": "Gemini" },
        "quota": {
            "gemini-5h": {
                "remaining_fraction": 0.45,
                "reset_time": "2026-11-30T05:00:00Z"
            },
            "3p-5h": {
                "remaining_fraction": 0.05,
                "reset_time": "2026-11-30T01:20:00Z"
            },
            "gemini-weekly": {
                "remaining_fraction": 0.04,
                "reset_time": "2026-12-03T01:00:00Z"
            }
        }
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);

    assert!(
        plain.contains("G 5h 55% ↻4h00m ▲pace"),
        "expected over-pace on G 5h: {plain}"
    );
    assert!(
        plain.contains("⚠ 3P 5h 95% ↻20m (resets soon)"),
        "expected warning + resets soon on 3P 5h: {plain}"
    );
    assert!(
        plain.contains("⚠ G wk 96% ↻3d0h ▲pace"),
        "expected warning + over-pace on G wk: {plain}"
    );
    assert!(
        !plain.contains("G wk 96% ↻3d0h ▲pace (resets soon)"),
        "3d remaining should not show resets soon: {plain}"
    );

    // Advance fake clock by 3h45m -> gemini-5h now has 15m left (95% elapsed, 55% used -> on pace!)
    // Also 3p-5h reset time has passed -> its usage is stale, so it shows "reset".
    env.advance(std::time::Duration::from_secs(3 * 3600 + 45 * 60));
    let res2 = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res2.code, 0);
    let plain2 = strip_ansi(&res2.stdout);
    assert!(
        plain2.contains("G 5h 55% ↻15m") && !plain2.contains("G 5h 55% ↻15m ▲pace"),
        "after advancing clock near reset, G 5h should no longer be over-pace: {plain2}"
    );
    assert!(
        plain2.contains("3P 5h reset") && !plain2.contains("95%"),
        "past reset must show reset instead of stale usage: {plain2}"
    );
}

#[test]
fn missing_or_empty_quota_hides_widget_without_dangling_separators() {
    let env = TestEnv::new();
    for payload in [
        r#"{"model": {"display_name": "M"}, "context_window": {"context_window_size": 1000, "used_percentage": 10}}"#,
        r#"{"model": {"display_name": "M"}, "quota": {}, "context_window": {"context_window_size": 1000, "used_percentage": 10}}"#,
        r#"{"model": {"display_name": "M"}, "quota": null, "context_window": {"context_window_size": 1000, "used_percentage": 10}}"#,
    ] {
        let res = run_cli(&["render", "--cli", "agy"], payload, &env);
        assert_eq!(res.code, 0);
        let plain = strip_ansi(&res.stdout);
        let lines: Vec<&str> = plain.lines().collect();
        assert_eq!(lines.len(), 2, "payload={payload}, got: {lines:?}");
        assert!(
            lines[1].starts_with("Context:"),
            "dangling separator before context_bar: {:?}",
            lines[1]
        );
    }
}

#[test]
fn quota_thresholds_and_pacing_are_configurable_via_toml_and_inclusive() {
    let env = TestEnv::new();
    env.set_now_unix(1_795_996_800 + 3600);
    env.write_config(
        r#"
lines = [["quota"]]

[widgets.quota]
warn_threshold = 45
resets_soon_seconds = 14400
pacing_enabled = false
"#,
    );

    // 1.0 - 0.55 = 0.44999999999999996 in f64; inclusive threshold 45 must still trigger warning
    let payload = r#"{
        "quota": {
            "gemini-5h": {
                "remaining_fraction": 0.55,
                "reset_time": "2026-11-30T05:00:00+00:00"
            }
        }
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    assert_eq!(plain.trim(), "⚠ G 5h 45% ↻4h00m (resets soon)");
}

#[test]
fn malformed_multibyte_reset_time_falls_back_to_reset_in_seconds_without_panicking() {
    let env = TestEnv::new();
    let payload = r#"{
        "quota": {
            "gemini-5h": {
                "remaining_fraction": 0.7,
                "reset_time": "2026-11-30T05:00:0éZ",
                "reset_in_seconds": 3600
            }
        }
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    assert!(
        plain.contains("G 5h 30% ↻1h00m"),
        "expected fallback to reset_in_seconds: {plain}"
    );
}

#[test]
fn quota_bucket_whose_reset_time_has_passed_shows_reset_instead_of_stale_usage() {
    let env = TestEnv::new();
    // 2026-11-30T06:00:00Z: one hour after the 5h window reset.
    env.set_now_unix(1_795_996_800 + 6 * 3600);

    let payload = r#"{
        "model": { "id": "m1", "display_name": "Gemini" },
        "quota": {
            "gemini-5h": {
                "remaining_fraction": 0.40,
                "reset_time": "2026-11-30T05:00:00Z"
            }
        }
    }"#;

    let res = run_cli(&["render", "--cli", "agy"], payload, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    let plain = strip_ansi(&res.stdout);
    assert!(
        plain.contains("G 5h reset"),
        "expected reset label: {plain}"
    );
    assert!(
        !plain.contains("60%"),
        "stale usage must not render after reset: {plain}"
    );
    assert!(!plain.contains("↻0m"), "no zero countdown: {plain}");
}
