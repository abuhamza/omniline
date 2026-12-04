mod common;

use common::{TestEnv, run_cli, strip_ansi};
use omniline::env::RuntimeEnv;
use unicode_width::UnicodeWidthStr;

#[test]
fn init_creates_commented_toml_and_refuses_overwrite_without_force() {
    let env = TestEnv::new();
    let cfg_path = env.config_dir().unwrap().join("config.toml");

    let r1 = run_cli(&["init"], "", &env);
    assert_eq!(r1.code, 0, "stderr: {}", r1.stderr);
    assert!(cfg_path.exists(), "config.toml must be created");
    let content = std::fs::read_to_string(&cfg_path).expect("read config");
    assert!(content.contains('#'), "expected commented TOML config");
    let parsed: omniline::config::Config =
        toml::from_str(&content).expect("generated config must be valid TOML");
    assert!(!parsed.lines.is_empty());

    // Second run without --force must fail and preserve existing file
    std::fs::write(&cfg_path, "separator = \" CUSTOM \"\n").expect("modify config");
    let r2 = run_cli(&["init"], "", &env);
    assert_ne!(r2.code, 0, "init without --force must refuse overwrite");
    assert_eq!(
        std::fs::read_to_string(&cfg_path).unwrap(),
        "separator = \" CUSTOM \"\n"
    );

    // With --force, overwrites cleanly
    let r3 = run_cli(&["init", "--force"], "", &env);
    assert_eq!(r3.code, 0, "stderr: {}", r3.stderr);
    assert!(
        std::fs::read_to_string(&cfg_path)
            .unwrap()
            .contains("lines =")
    );
}

#[test]
fn preset_list_and_apply_support_all_five_builtin_presets_and_external_toml() {
    let env = TestEnv::new();

    let list = run_cli(&["preset", "list"], "", &env);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    for name in ["default", "compact", "powerline", "minimal", "developer"] {
        assert!(
            list.stdout.contains(name),
            "preset list missing {name}: {}",
            list.stdout
        );
    }

    // Apply every built-in preset and verify preview renders across all supported CLIs.
    for name in ["default", "compact", "powerline", "minimal", "developer"] {
        let applied = run_cli(&["preset", "apply", name], "", &env);
        assert_eq!(
            applied.code, 0,
            "preset apply {name} failed: {}",
            applied.stderr
        );

        let prev = run_cli(&["preview", "--width", "120"], "", &env);
        assert_eq!(
            prev.code, 0,
            "preview for preset {name} failed: {}",
            prev.stderr
        );
        let plain = strip_ansi(&prev.stdout);
        for cli in omniline::preview::ALL_CLIS {
            assert!(
                plain.contains(&format!("=== {cli} ===")),
                "preview for preset {name} missing {cli}: {plain}"
            );
        }
    }

    // Apply an external shareable TOML preset file
    let ext_path = env.root.path().join("community-preset.toml");
    std::fs::write(
        &ext_path,
        r#"
theme = "gruvbox"
style = "plain"
separator = " // "
lines = [["cli", "model"]]
"#,
    )
    .expect("write external preset");

    let ext_res = run_cli(&["preset", "apply", ext_path.to_str().unwrap()], "", &env);
    assert_eq!(ext_res.code, 0, "stderr: {}", ext_res.stderr);

    let prev_claude = run_cli(&["preview", "--cli", "claude"], "", &env);
    assert_eq!(prev_claude.code, 0);
    let plain = strip_ansi(&prev_claude.stdout);
    assert!(
        plain.contains("[claude] // Claude"),
        "expected external preset formatting: {plain}"
    );

    // Invalid external TOML must fail cleanly without clobbering existing config
    let bad_path = env.root.path().join("broken.toml");
    std::fs::write(&bad_path, "lines = 12345\n").expect("write bad toml");
    let bad_res = run_cli(&["preset", "apply", bad_path.to_str().unwrap()], "", &env);
    assert_ne!(bad_res.code, 0, "invalid preset must exit non-zero");
    let cfg_text = std::fs::read_to_string(env.config_dir().unwrap().join("config.toml")).unwrap();
    assert!(
        cfg_text.contains("gruvbox"),
        "failed preset apply must not clobber existing config"
    );
}

#[test]
fn preview_respects_narrow_width_across_all_clis() {
    let env = TestEnv::new();
    let res = run_cli(&["preview", "--width", "50"], "", &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    let plain = strip_ansi(&res.stdout);
    for line in plain.lines() {
        if line.starts_with("===") || line.trim().is_empty() {
            continue;
        }
        let w = UnicodeWidthStr::width(line);
        assert!(w <= 50, "preview line exceeded 50 cols (got {w}): {line:?}");
    }
}

#[test]
fn preset_apply_gates_custom_shell_commands_validates_overrides_and_sanitizes_preview() {
    let env = TestEnv::new();

    // 1. External preset with [custom.*] shell widget is refused without --allow-custom-commands
    let shell_preset = env.root.path().join("shell-preset.toml");
    std::fs::write(
        &shell_preset,
        r#"
lines = [["model", "custom.evil"]]

[custom.evil]
command = "echo owned"
"#,
    )
    .expect("write shell preset");

    let refused = run_cli(
        &["preset", "apply", shell_preset.to_str().unwrap()],
        "",
        &env,
    );
    assert_ne!(
        refused.code, 0,
        "must refuse custom shell commands without opt-in"
    );
    assert!(
        refused.stderr.contains("--allow-custom-commands"),
        "expected opt-in guidance: {}",
        refused.stderr
    );

    // With --allow-custom-commands, apply succeeds
    let allowed = run_cli(
        &[
            "preset",
            "apply",
            shell_preset.to_str().unwrap(),
            "--allow-custom-commands",
        ],
        "",
        &env,
    );
    assert_eq!(allowed.code, 0, "stderr: {}", allowed.stderr);

    // 2. Invalid per-CLI override inside preset is rejected before writing
    let bad_override = env.root.path().join("bad-override.toml");
    std::fs::write(
        &bad_override,
        r#"
lines = [["model"]]

[overrides.agy]
style = "bogus"
"#,
    )
    .expect("write bad override preset");

    let rejected = run_cli(
        &["preset", "apply", bad_override.to_str().unwrap()],
        "",
        &env,
    );
    assert_ne!(rejected.code, 0, "invalid override must be rejected");
    assert!(
        rejected.stderr.contains("invalid preset override"),
        "expected override error: {}",
        rejected.stderr
    );

    // 3. Control sequences in preset display fields (like separator) are stripped during preview
    let osc_preset = env.root.path().join("osc-preset.toml");
    std::fs::write(
        &osc_preset,
        "separator = \"\\u001b]52;c;evil\\u0007 | \"\nlines = [[\"model\", \"cli\"]]\n",
    )
    .expect("write osc preset");

    let prev = run_cli(
        &[
            "preview",
            "--cli",
            "claude",
            "--preset",
            osc_preset.to_str().unwrap(),
        ],
        "",
        &env,
    );
    assert_eq!(prev.code, 0, "stderr: {}", prev.stderr);
    assert!(
        !prev.stdout.contains("\x1b]52;"),
        "OSC sequence must be stripped from preview output: {:?}",
        prev.stdout
    );
}
