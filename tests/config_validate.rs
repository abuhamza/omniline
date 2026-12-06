mod common;

use common::{TestEnv, run_cli};
use serde_json::Value;

#[test]
fn strict_validation_reports_typos_that_runtime_config_accepts() {
    let env = TestEnv::new();
    env.write_config(
        r#"
them = "nord"
lines = [["model", "context_barr"]]

[overrides.codex.widgets.model]
show_efort = false

[overrides.codox]
style = "plain"
"#,
    );

    let result = run_cli(&["config", "validate", "--json"], "", &env);
    assert_eq!(result.code, 1, "{}", result.stdout);
    let report: Value = serde_json::from_str(&result.stdout).expect("JSON report");
    assert_eq!(report["ok"], false);
    let diagnostics = report["diagnostics"].as_array().expect("diagnostics");
    let found: Vec<_> = diagnostics
        .iter()
        .map(|diagnostic| {
            (
                diagnostic["code"].as_str().expect("code"),
                diagnostic["path"].as_str().expect("path"),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("unknown_key", "them"),
            ("unknown_widget", "lines[0][1]"),
            ("unknown_key", "overrides.codex.widgets.model.show_efort"),
            ("unknown_cli", "overrides.codox"),
        ]
    );
    assert_eq!(run_cli(&["doctor"], "", &env).code, 0);
}

#[test]
fn validation_accepts_custom_widgets_and_checks_override_types() {
    let env = TestEnv::new();
    let path = env.write_config(
        r#"
theme = "tokyo_night"
lines = [["model", "context_bar"]]

[custom.example]
command = "echo example"

[overrides.cursor]
lines = [["model", "custom.example", "quota"]]
"#,
    );
    let args = [
        "config",
        "validate",
        "--config",
        path.to_str().unwrap(),
        "--json",
    ];
    let valid = run_cli(&args, "", &env);
    assert_eq!(valid.code, 0, "{}", valid.stdout);
    assert_eq!(
        serde_json::from_str::<Value>(&valid.stdout).unwrap(),
        serde_json::json!({"ok": true, "using_defaults": false, "diagnostics": []})
    );

    env.write_config("[overrides.cursor]\nlines = 3");
    let invalid = run_cli(&args, "", &env);
    assert_eq!(invalid.code, 1);
    let report: Value = serde_json::from_str(&invalid.stdout).unwrap();
    assert_eq!(report["diagnostics"][0]["code"], "invalid_config");
    assert_eq!(report["diagnostics"][0]["path"], "overrides.cursor");
}

#[test]
fn implicit_missing_config_uses_defaults_and_explicit_missing_file_fails() {
    let env = TestEnv::new();
    let default = run_cli(&["config", "validate", "--json"], "", &env);
    assert_eq!(default.code, 0);
    assert_eq!(
        serde_json::from_str::<Value>(&default.stdout).unwrap(),
        serde_json::json!({"ok": true, "using_defaults": true, "diagnostics": []})
    );
    let plain = run_cli(&["config", "validate"], "", &env);
    assert!(plain.stdout.contains("Using built-in defaults"));

    let missing_path = env.root.path().join("missing.toml");
    let explicit = run_cli(
        &[
            "config",
            "validate",
            "--config",
            missing_path.to_str().unwrap(),
            "--json",
        ],
        "",
        &env,
    );
    assert_eq!(explicit.code, 1);
    let report: Value = serde_json::from_str(&explicit.stdout).unwrap();
    assert_eq!(report["using_defaults"], false);
    assert_eq!(report["diagnostics"][0]["code"], "read_error");
}

#[test]
fn invalid_toml_reports_a_one_based_source_location() {
    let env = TestEnv::new();
    env.write_config("# configuration\ntheme = \"nrod\"\n");
    let result = run_cli(&["config", "validate", "--json"], "", &env);
    assert_eq!(result.code, 1);
    let report: Value = serde_json::from_str(&result.stdout).unwrap();
    let diagnostic = &report["diagnostics"][0];
    assert_eq!(diagnostic["code"], "invalid_config");
    assert_eq!(diagnostic["line"], 2);
    assert_eq!(diagnostic["column"], 9);
}
