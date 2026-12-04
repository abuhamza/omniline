mod common;

use common::{TestEnv, run_cli};
use omniline::env::RuntimeEnv;

fn create_fake_bin(dir: &std::path::Path, name: &str) {
    std::fs::create_dir_all(dir).expect("create bin dir");
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write fake bin");
}

#[test]
fn install_detects_clis_creates_backups_preserves_json_and_toml_comments_and_is_idempotent() {
    let bin_dir = tempfile::TempDir::new().expect("bin temp dir");
    for bin in ["agy", "claude", "gemini", "codex", "omniline"] {
        create_fake_bin(bin_dir.path(), bin);
    }
    let fake_omniline = bin_dir.path().join("omniline");

    let env = TestEnv::new()
        .with_var("PATH", bin_dir.path().to_str().unwrap())
        .with_binary(&fake_omniline);
    env.set_now_unix(1_800_000_000);

    let home = env.home_dir().unwrap();

    // Pre-populate agy settings.json with unrelated keys
    let agy_dir = home.join(".gemini").join("antigravity-cli");
    std::fs::create_dir_all(&agy_dir).unwrap();
    let agy_settings = agy_dir.join("settings.json");
    std::fs::write(
        &agy_settings,
        r#"{
  "theme": "dark",
  "statusLine": { "type": "command", "command": "python3 old.py" }
}
"#,
    )
    .unwrap();

    // Pre-populate codex config.toml with user comments & unrelated settings + existing [mcp_servers.omniline] options
    let codex_dir = home.join(".codex");
    std::fs::create_dir_all(&codex_dir).unwrap();
    let codex_cfg = codex_dir.join("config.toml");
    let original_codex = "# Personal Codex Configuration\nmodel = \"gpt-5.3-codex\"\n\n[tui]\n# keep animations\nanimations = true\n\n[mcp_servers.omniline]\nstartup_timeout_sec = 10\n";
    std::fs::write(&codex_cfg, original_codex).unwrap();

    let res = run_cli(&["install", "--all"], "", &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);

    // 1. Timestamped backup created for existing files
    let agy_backup = agy_dir.join("settings.json.omniline-backup-1800000000.bak");
    let codex_backup = codex_dir.join("config.toml.omniline-backup-1800000000.bak");
    assert!(agy_backup.exists(), "expected agy backup");
    assert!(codex_backup.exists(), "expected codex backup");

    // 2. agy & claude settings patched preserving unrelated keys and wiring direct binary
    let agy_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&agy_settings).unwrap()).unwrap();
    assert_eq!(agy_json["theme"], "dark");
    assert_eq!(
        agy_json["statusLine"]["command"],
        format!("{} render --cli agy", fake_omniline.display())
    );
    assert_eq!(agy_json["statusLine"]["enabled"], true);

    let claude_json: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(home.join(".claude").join("settings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        claude_json["statusLine"]["command"],
        format!("{} render --cli claude", fake_omniline.display())
    );

    // Stock Gemini CLI is reported honestly as unsupported without mutating ~/.gemini/settings.json
    assert!(
        !home.join(".gemini").join("settings.json").exists(),
        "stock gemini settings.json must not be fabricated"
    );
    assert!(
        res.stdout.contains("gemini") && res.stdout.contains("unsupported"),
        "expected honest gemini notice: {}",
        res.stdout
    );

    // 3. codex config.toml patched preserving comments, existing tables, and startup_timeout_sec
    let codex_after = std::fs::read_to_string(&codex_cfg).unwrap();
    assert!(codex_after.contains("# Personal Codex Configuration"));
    assert!(codex_after.contains("# keep animations"));
    assert!(codex_after.contains("tui_extensions_statusline = true"));
    assert!(codex_after.contains("startup_timeout_sec = 10"));
    assert!(codex_after.contains(&fake_omniline.to_string_lossy().to_string()));
    let doc: toml::Value = toml::from_str(&codex_after).unwrap();
    assert_eq!(
        doc["tui"]["status_line_provider"]["server"].as_str(),
        Some("omniline")
    );
    assert_eq!(
        doc["tui"]["status_line_provider"]["tool"].as_str(),
        Some("render_statusline")
    );
    assert!(res.stdout.contains("Omniline selected"));

    // 4. Idempotency: advance clock and re-run install --all -> NO second backup, unchanged files
    env.advance(std::time::Duration::from_secs(60));
    let r2 = run_cli(&["install", "--all"], "", &env);
    assert_eq!(r2.code, 0, "stderr: {}", r2.stderr);
    assert!(
        !agy_dir
            .join("settings.json.omniline-backup-1800000060.bak")
            .exists(),
        "idempotent re-run must not create redundant backup"
    );
    assert_eq!(std::fs::read_to_string(&codex_cfg).unwrap(), codex_after);
}

#[test]
fn install_offers_and_performs_ccstatusline_import_and_honors_claude_config_dir_and_spaces() {
    let space_dir = tempfile::TempDir::new().expect("temp dir");
    let spaced_bin_dir = space_dir.path().join("my tools");
    create_fake_bin(&spaced_bin_dir, "claude");
    create_fake_bin(&spaced_bin_dir, "omniline");
    let spaced_omniline = spaced_bin_dir.join("omniline");

    let custom_claude_dir = space_dir.path().join("custom-claude");
    std::fs::create_dir_all(&custom_claude_dir).unwrap();

    let env = TestEnv::new()
        .with_var("PATH", spaced_bin_dir.to_str().unwrap())
        .with_var("CLAUDE_CONFIG_DIR", custom_claude_dir.to_str().unwrap())
        .with_binary(&spaced_omniline);
    let home = env.home_dir().unwrap();

    // Place a ccstatusline config in home
    std::fs::write(
        home.join("ccstatusline-config.json"),
        include_str!("fixtures/ccstatusline-config.json"),
    )
    .unwrap();

    // Closed stdin cancels interactive install cleanly
    let eof_res = run_cli(&["install"], "", &env);
    assert_eq!(eof_res.code, 0);
    assert!(!custom_claude_dir.join("settings.json").exists());

    // Interactive prompt: confirm install ("y") and confirm ccstatusline import ("y")
    let res = run_cli(&["install"], "y\ny\n", &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    assert!(res.stdout.contains("ccstatusline"));

    let claude_settings = custom_claude_dir.join("settings.json");
    assert!(claude_settings.exists(), "must honor CLAUDE_CONFIG_DIR");
    let claude_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&claude_settings).unwrap()).unwrap();
    let cmd = claude_json["statusLine"]["command"].as_str().unwrap();
    assert!(
        cmd.starts_with('\'') || cmd.starts_with('"'),
        "binary path with spaces must be quoted: {cmd}"
    );
    assert!(
        !home.join(".claude").join("settings.json").exists(),
        "default ~/.claude must stay untouched when CLAUDE_CONFIG_DIR is set"
    );

    let cfg_path = env.config_dir().unwrap().join("config.toml");
    assert!(cfg_path.exists(), "imported config.toml must be written");
}

#[test]
fn uninstall_cleans_wiring_preserves_shared_codex_feature_and_restores_missing_config_from_backup()
{
    let bin_dir = tempfile::TempDir::new().expect("bin temp dir");
    for bin in ["agy", "codex", "omniline"] {
        create_fake_bin(bin_dir.path(), bin);
    }
    let fake_omniline = bin_dir.path().join("omniline");

    let env = TestEnv::new()
        .with_var("PATH", bin_dir.path().to_str().unwrap())
        .with_binary(&fake_omniline);
    env.set_now_unix(1_800_000_000);
    let home = env.home_dir().unwrap();

    let agy_dir = home.join(".gemini").join("antigravity-cli");
    std::fs::create_dir_all(&agy_dir).unwrap();
    let agy_orig = "{\n  \"theme\": \"dark\"\n}\n";
    let agy_path = agy_dir.join("settings.json");
    std::fs::write(&agy_path, agy_orig).unwrap();

    let codex_dir = home.join(".codex");
    std::fs::create_dir_all(&codex_dir).unwrap();
    let codex_orig = "# Codex config\nmodel = \"o3\"\n";
    std::fs::write(codex_dir.join("config.toml"), codex_orig).unwrap();

    assert_eq!(run_cli(&["install", "--all"], "", &env).code, 0);

    // Uninstall codex: strips [mcp_servers.omniline], preserves comments & shared feature flag
    let u1 = run_cli(&["uninstall", "--cli", "codex"], "", &env);
    assert_eq!(u1.code, 0, "stderr: {}", u1.stderr);
    let codex_uninstalled = std::fs::read_to_string(codex_dir.join("config.toml")).unwrap();
    assert!(codex_uninstalled.contains("# Codex config"));
    assert!(codex_uninstalled.contains("model = \"o3\""));
    assert!(codex_uninstalled.contains("tui_extensions_statusline = true"));
    assert!(!codex_uninstalled.contains("[mcp_servers.omniline]"));
    assert!(!codex_uninstalled.contains("status_line_provider"));

    // Delete live agy settings.json and verify --restore-backup recovers it from backup
    std::fs::remove_file(&agy_path).unwrap();
    let u2 = run_cli(&["uninstall", "--cli", "agy", "--restore-backup"], "", &env);
    assert_eq!(u2.code, 0, "stderr: {}", u2.stderr);
    assert_eq!(std::fs::read_to_string(&agy_path).unwrap(), agy_orig);
}

#[test]
fn install_and_uninstall_preserve_explicit_codex_provider_choices() {
    let bin_dir = tempfile::TempDir::new().unwrap();
    create_fake_bin(bin_dir.path(), "omniline");
    let env = TestEnv::new().with_binary(bin_dir.path().join("omniline"));
    let codex_dir = env.home_dir().unwrap().join(".codex");
    std::fs::create_dir_all(&codex_dir).unwrap();
    let config = codex_dir.join("config.toml");

    for existing in [
        r#"tui = { status_line_provider = "default", animations = true }"#,
        "[tui.status_line_provider]\nserver = \"another\"\ntool = \"footer\"\n",
    ] {
        std::fs::write(&config, existing).unwrap();
        let before: toml::Value = toml::from_str(existing).unwrap();
        let result = run_cli(&["install", "--cli", "codex"], "", &env);
        assert_eq!(result.code, 0, "{}", result.stderr);
        assert!(result.stdout.contains("Omniline registered."));

        let doctor = run_cli(&["doctor"], "", &env);
        assert!(doctor.stdout.contains("cli codex: Omniline registered."));
        let installed: toml::Value =
            toml::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(installed["tui"], before["tui"]);

        let result = run_cli(&["uninstall", "--cli", "codex"], "", &env);
        assert_eq!(result.code, 0, "{}", result.stderr);
        let uninstalled: toml::Value =
            toml::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(uninstalled["tui"], before["tui"]);
    }
}

#[test]
fn doctor_validates_healthy_setup_and_flags_missing_binary_or_disabled_circuit_breaker() {
    let bin_dir = tempfile::TempDir::new().expect("bin temp dir");
    for bin in ["agy", "claude", "codex", "omniline"] {
        create_fake_bin(bin_dir.path(), bin);
    }
    let fake_omniline = bin_dir.path().join("omniline");

    let env = TestEnv::new()
        .with_var("PATH", bin_dir.path().to_str().unwrap())
        .with_binary(&fake_omniline);

    assert_eq!(run_cli(&["init"], "", &env).code, 0);
    assert_eq!(run_cli(&["install", "--all"], "", &env).code, 0);

    let ok = run_cli(&["doctor"], "", &env);
    assert_eq!(ok.code, 0, "stderr: {}\nstdout: {}", ok.stderr, ok.stdout);
    assert!(ok.stdout.contains("config:"), "{}", ok.stdout);
    assert!(ok.stdout.contains("latency:"), "{}", ok.stdout);
    assert!(
        ok.stdout
            .contains("cli codex: Omniline registered and selected"),
        "{}",
        ok.stdout
    );

    // Disable agy statusLine.enabled (circuit breaker) -> doctor must flag and exit non-zero
    let agy_settings = env
        .home_dir()
        .unwrap()
        .join(".gemini")
        .join("antigravity-cli")
        .join("settings.json");
    std::fs::write(
        &agy_settings,
        serde_json::json!({
            "statusLine": {
                "type": "command",
                "command": format!("{} render --cli agy", fake_omniline.display()),
                "enabled": false
            }
        })
        .to_string(),
    )
    .unwrap();

    let flagged = run_cli(&["doctor"], "", &env);
    assert_ne!(flagged.code, 0, "disabled agy statusLine must fail doctor");
    assert!(
        flagged.stdout.contains("/statusline enable")
            || flagged.stderr.contains("/statusline enable"),
        "expected circuit breaker advice: {} {}",
        flagged.stdout,
        flagged.stderr
    );

    // Re-enable agy, then remove the installed omniline binary -> doctor must detect missing launcher
    assert_eq!(run_cli(&["install", "--cli", "agy"], "", &env).code, 0);
    std::fs::remove_file(&fake_omniline).unwrap();
    let missing_bin = run_cli(&["doctor"], "", &env);
    assert_ne!(missing_bin.code, 0, "missing launcher must fail doctor");
    assert!(
        missing_bin.stderr.contains("does not exist"),
        "expected missing launcher diagnostic: {}",
        missing_bin.stderr
    );
}
