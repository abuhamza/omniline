mod common;

#[test]
fn capture_cursor_redacts_session_and_worktree_details() {
    let env = TestEnv::new();
    let path = env.root.path().join("captured.json");
    let res = common::run_cli(
        &[
            "capture",
            "--cli",
            "cursor",
            "--output",
            path.to_str().unwrap(),
        ],
        include_str!("fixtures/cursor-payload-sample.json"),
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("Private session title"));
    assert!(!saved.contains("example-session"));
    assert!(!saved.contains("feature-example"));
    assert!(!saved.contains("private-feature-label"));
    let json: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(json["model"]["display_name"], "Claude Opus 4.7");
    assert_eq!(json["render_width_chars"], 120);
    assert_eq!(json["output_style"]["name"], "default");
    assert_eq!(json["worktree"]["name"], "<redacted>");
}

use common::{TestEnv, run_cli, strip_ansi};
use omniline::env::RuntimeEnv;

const CCSTATUSLINE_FIXTURE: &str = include_str!("fixtures/ccstatusline-config.json");
const CLAUDE_FIXTURE: &str = include_str!("fixtures/claude-payload-sample.json");

#[test]
fn import_ccstatusline_fixture_produces_valid_toml_and_roundtrips_through_render() {
    let env = TestEnv::new();
    let src_path = env.root.path().join("ccstatusline-config.json");
    std::fs::write(&src_path, CCSTATUSLINE_FIXTURE).expect("write ccstatusline fixture");

    let res = run_cli(
        &[
            "import",
            "ccstatusline",
            "--path",
            src_path.to_str().unwrap(),
        ],
        "",
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);

    let cfg_path = env.config_dir().unwrap().join("config.toml");
    assert!(cfg_path.exists(), "imported config.toml must be written");
    let toml_text = std::fs::read_to_string(&cfg_path).expect("read imported config");
    let parsed: omniline::config::Config =
        toml::from_str(&toml_text).expect("imported TOML must parse cleanly");

    assert_eq!(parsed.git_cache_ttl_seconds, 5);
    assert_eq!(parsed.separator, " | ");
    assert_eq!(parsed.lines.len(), 3);
    assert_eq!(parsed.widgets.model.color.as_deref(), Some("cyan"));
    assert_eq!(parsed.widgets.git_branch.color.as_deref(), Some("magenta"));
    assert_eq!(parsed.widgets.git_diff.color.as_deref(), Some("yellow"));
    assert_eq!(parsed.widgets.quota.color.as_deref(), Some("magenta"));

    // Coalesced tokens-input/output/cached -> single `tokens` widget; session/weekly usage -> single `quota`
    assert!(parsed.lines[0].contains(&"model".to_string()));
    assert!(parsed.lines[0].contains(&"tokens".to_string()));
    assert_eq!(parsed.lines[0].iter().filter(|w| *w == "tokens").count(), 1);
    assert!(parsed.lines[1].contains(&"quota".to_string()));
    assert!(parsed.lines[1].contains(&"cost".to_string()));
    assert!(parsed.lines[1].contains(&"session_clock".to_string()));
    assert!(parsed.lines[1].contains(&"context_bar".to_string()));
    assert_eq!(parsed.lines[2], vec!["repo".to_string()]);

    // Round-trip through real render
    env.set_now_unix(1_796_000_400);
    let rendered = run_cli(&["render", "--cli", "claude"], CLAUDE_FIXTURE, &env);
    assert_eq!(rendered.code, 0);
    let plain = strip_ansi(&rendered.stdout);
    assert!(plain.contains("Claude Opus 4.6"));
    assert!(plain.contains("$1.42"));
    assert!(plain.contains("Context:"));
}

#[test]
fn import_ccstatusline_maps_powerline_and_warns_on_unsupported_api_widgets() {
    let env = TestEnv::new();
    let src_path = env.root.path().join("ccstatusline-api.json");
    std::fs::write(
        &src_path,
        r#"{
  "version": 4,
  "lines": [
    [
      { "id": "1", "type": "model", "color": "cyan" },
      { "id": "2", "type": "github-pr-status" },
      { "id": "3", "type": "custom-api-weather" },
      { "id": "4", "type": "git-branch" }
    ]
  ],
  "colorLevel": 3,
  "powerline": { "enabled": true }
}"#,
    )
    .expect("write fixture");

    let res = run_cli(
        &[
            "import",
            "ccstatusline",
            "--path",
            src_path.to_str().unwrap(),
        ],
        "",
        &env,
    );
    assert_eq!(
        res.code, 0,
        "unsupported widgets must warn, not fail: {}",
        res.stderr
    );
    assert!(
        res.stderr.contains("github-pr-status") && res.stderr.contains("custom-api-weather"),
        "expected stderr warnings for unmapped widgets: {}",
        res.stderr
    );

    let toml_text = std::fs::read_to_string(env.config_dir().unwrap().join("config.toml")).unwrap();
    let parsed: omniline::config::Config = toml::from_str(&toml_text).unwrap();
    assert_eq!(parsed.style, omniline::config::LayoutStyle::Powerline);
    assert!(parsed.nerd_fonts);
    assert_eq!(parsed.color_depth, omniline::theme::ColorDepth::TrueColor);
    assert_eq!(
        parsed.lines,
        vec![vec!["model".to_string(), "git_branch".to_string()]]
    );
}

#[test]
fn capture_sanitizes_emails_usernames_and_home_project_paths_while_keeping_telemetry() {
    let env = TestEnv::new().with_var("USER", "alice");
    let out_path = env.root.path().join("captured.json");

    let payload = serde_json::json!({
        "cwd": format!("{}/Work/secret-client-repo", env.home_dir().unwrap().display()),
        "email": "alice.dev@company.example",
        "username": "alice",
        "transcript_path": format!("{}/.claude/projects/secret-client-repo/sess.jsonl", env.home_dir().unwrap().display()),
        "workspace": {
            "current_dir": format!("{}/Work/secret-client-repo", env.home_dir().unwrap().display()),
            "project_dir": format!("{}/Work/secret-client-repo", env.home_dir().unwrap().display())
        },
        "model": { "id": "claude-opus-4-6", "display_name": "Claude Opus 4.6" },
        "context_window": { "context_window_size": 200000, "used_percentage": 42.5 },
        "agent_state": "thinking",
        "cycle_mode": "auto",
        "sandbox": { "enabled": true },
        "notes": "contact alice.dev@company.example inside /home/alice/Work/secret-client-repo"
    })
    .to_string();

    let res = run_cli(
        &[
            "capture",
            "--cli",
            "agy",
            "--output",
            out_path.to_str().unwrap(),
        ],
        &payload,
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert!(out_path.exists(), "captured file must exist");

    let saved = std::fs::read_to_string(&out_path).expect("read captured file");
    assert!(
        !saved.contains("alice.dev@company.example"),
        "email leaked: {saved}"
    );
    assert!(
        !saved.contains("secret-client-repo"),
        "project path leaked: {saved}"
    );
    assert!(
        !saved.contains(&env.root.path().to_string_lossy().to_string()),
        "temp home path leaked: {saved}"
    );

    let json: serde_json::Value = serde_json::from_str(&saved).expect("captured JSON valid");
    assert_eq!(json["model"]["display_name"], "Claude Opus 4.6");
    assert_eq!(json["context_window"]["used_percentage"], 42.5);
    assert_eq!(json["agent_state"], "thinking");
    assert_eq!(json["cycle_mode"], "auto");
    assert_eq!(json["sandbox"]["enabled"], true);
}

#[test]
fn import_refuses_overwrite_without_force_honors_default_separator_and_warns_on_hex_color() {
    let env = TestEnv::new();
    env.write_config("separator = \" KEEP \"\n");

    let src_path = env.root.path().join("cc.json");
    std::fs::write(
        &src_path,
        r#"{
  "defaultSeparator": "•",
  "lines": [
    [
      { "id": "1", "type": "model", "color": "hex:ff6600" },
      { "id": "2", "type": "git-branch", "color": "cyan" }
    ]
  ]
}"#,
    )
    .expect("write cc.json");

    // Must refuse overwrite without --force
    let blocked = run_cli(
        &[
            "import",
            "ccstatusline",
            "--path",
            src_path.to_str().unwrap(),
        ],
        "",
        &env,
    );
    assert_ne!(
        blocked.code, 0,
        "import without --force must refuse overwrite"
    );
    assert_eq!(
        std::fs::read_to_string(env.config_dir().unwrap().join("config.toml")).unwrap(),
        "separator = \" KEEP \"\n"
    );

    // With --force, imports defaultSeparator and warns on hex color
    let ok = run_cli(
        &[
            "import",
            "ccstatusline",
            "--path",
            src_path.to_str().unwrap(),
            "--force",
        ],
        "",
        &env,
    );
    assert_eq!(ok.code, 0, "stderr: {}", ok.stderr);
    assert!(
        ok.stderr.contains("hex:ff6600"),
        "expected unsupported color warning: {}",
        ok.stderr
    );
    let parsed: omniline::config::Config = toml::from_str(
        &std::fs::read_to_string(env.config_dir().unwrap().join("config.toml")).unwrap(),
    )
    .unwrap();
    assert_eq!(parsed.separator, " • ");
}

#[test]
fn capture_handles_gemini_working_directory_multiline_email_non_string_account_and_collision_safe_names()
 {
    let env = TestEnv::new();
    env.set_now_unix(1_800_000_000);

    // Project named "claude" outside home under /opt/work/claude must NOT corrupt model="claude-opus-4-6"
    let payload = serde_json::json!({
        "workingDirectory": "/opt/work/claude",
        "account_id": 987654,
        "account": { "org": "acme", "plan": "enterprise" },
        "model": { "id": "claude-opus-4-6", "display_name": "Claude Opus 4.6" },
        "notes": "Contact:\nreporter@example.com\tcc: other@domain.org"
    })
    .to_string();

    let r1 = run_cli(&["capture", "--cli", "gemini"], &payload, &env);
    assert_eq!(r1.code, 0, "stderr: {}", r1.stderr);
    let r2 = run_cli(&["capture", "--cli", "gemini"], &payload, &env);
    assert_eq!(r2.code, 0, "stderr: {}", r2.stderr);

    let captures_dir = env.cache_dir().unwrap().join("captures");
    let p1 = captures_dir.join("gemini-1800000000.json");
    let p2 = captures_dir.join("gemini-1800000000-1.json");
    assert!(
        p1.exists() && p2.exists(),
        "both captures must be retained without overwriting"
    );

    let saved = std::fs::read_to_string(&p1).unwrap();
    assert!(
        !saved.contains("/opt/work/claude"),
        "workingDirectory leaked: {saved}"
    );
    assert!(
        !saved.contains("reporter@example.com"),
        "newline-preceded email leaked: {saved}"
    );
    assert!(
        !saved.contains("other@domain.org"),
        "tab-preceded email leaked: {saved}"
    );
    assert!(
        !saved.contains("987654"),
        "numeric account_id leaked: {saved}"
    );
    assert!(!saved.contains("acme"), "object account leaked: {saved}");

    let json: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(json["model"]["id"], "claude-opus-4-6");
    assert_eq!(json["account_id"], "<redacted>");
    assert_eq!(json["account"], "<redacted>");
}
