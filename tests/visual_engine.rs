mod common;

use common::{TestEnv, run_cli, strip_ansi};
use unicode_width::UnicodeWidthStr;

const AGY_FIXTURE: &str = include_str!("fixtures/agy-payload-sample.json");

fn contains_nerd_font_pua(s: &str) -> bool {
    s.chars()
        .any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c) || ('\u{f0000}'..='\u{ffffd}').contains(&c))
}

#[test]
fn plain_powerline_and_pills_styles_render_clean_transitions_with_auto_hidden_segments() {
    let env = TestEnv::new();
    env.set_now_unix(1_735_689_600);

    for (style, nerd_fonts, expected_glyph) in [
        ("plain", false, " | "),
        ("powerline", true, "\u{e0b0}"),
        ("pills", true, "\u{e0b6}"),
        ("powerline", false, "▸"),
        ("pills", false, "["),
    ] {
        env.write_config(&format!(
            r#"
style = "{style}"
theme = "catppuccin"
color_depth = "truecolor"
nerd_fonts = {nerd_fonts}
lines = [["model", "agent_state", "cost", "mode", "tokens"]]
"#
        ));

        let res = run_cli(&["render", "--cli", "agy"], AGY_FIXTURE, &env);
        assert_eq!(res.code, 0, "style={style} stderr: {}", res.stderr);
        let plain = strip_ansi(&res.stdout);
        assert!(
            plain.contains(expected_glyph),
            "style={style} nerd_fonts={nerd_fonts} expected {expected_glyph:?} in {plain:?}"
        );
        assert!(
            plain.contains("Gemini 3.8 Flash (High)") && plain.contains("auto · sandbox"),
            "missing visible widgets for style={style}: {plain:?}"
        );
        if !nerd_fonts {
            assert!(
                !contains_nerd_font_pua(&plain),
                "nerd_fonts=false must not emit PUA glyphs for style={style}: {plain:?}"
            );
        }
        assert!(
            !plain.contains("\u{e0b0}\u{e0b0}") && !plain.contains(" |  | "),
            "broken transition in style={style}: {plain:?}"
        );
    }
}

#[test]
fn all_six_curated_themes_render_distinct_palettes_and_degrade_across_color_depths() {
    let env = TestEnv::new();
    let themes = [
        "catppuccin",
        "tokyo-night",
        "nord",
        "dracula",
        "gruvbox",
        "ansi",
    ];
    let mut outputs = Vec::new();

    for theme in themes {
        env.write_config(&format!(
            r#"
theme = "{theme}"
color_depth = "truecolor"
lines = [["model", "mode", "tokens"]]
"#
        ));
        let res = run_cli(&["render", "--cli", "agy"], AGY_FIXTURE, &env);
        assert_eq!(res.code, 0, "theme={theme} stderr: {}", res.stderr);
        if theme != "ansi" {
            assert!(
                res.stdout.contains("\x1b[38;2;"),
                "truecolor theme {theme} must emit 24-bit RGB ANSI codes: {:?}",
                res.stdout
            );
        }
        outputs.push((theme, res.stdout));
    }

    for i in 0..outputs.len() {
        for j in (i + 1)..outputs.len() {
            assert_ne!(
                outputs[i].1, outputs[j].1,
                "themes {} and {} produced identical ANSI output",
                outputs[i].0, outputs[j].0
            );
        }
    }

    env.write_config(
        r#"
theme = "catppuccin"
color_depth = "ansi256"
lines = [["model", "mode"]]
"#,
    );
    let r256 = run_cli(&["render", "--cli", "agy"], AGY_FIXTURE, &env);
    assert!(
        r256.stdout.contains("\x1b[38;5;") && !r256.stdout.contains("\x1b[38;2;"),
        "expected 256-color SGR codes: {:?}",
        r256.stdout
    );

    env.write_config(
        r#"
theme = "catppuccin"
color_depth = "ansi16"
lines = [["model", "mode"]]
"#,
    );
    let r16 = run_cli(&["render", "--cli", "agy"], AGY_FIXTURE, &env);
    assert!(
        !r16.stdout.contains("\x1b[38;2;")
            && !r16.stdout.contains("\x1b[38;5;")
            && r16.stdout.contains("\x1b["),
        "expected 16-color SGR codes: {:?}",
        r16.stdout
    );
}

#[test]
fn responsive_width_truncation_shortens_and_drops_lower_priority_widgets_to_fit_columns() {
    let env = TestEnv::new();
    env.set_now_unix(1_735_689_600);
    env.write_config(
        r#"
style = "plain"
lines = [
  ["model", "mode", "tokens"],
  ["quota", "context_bar"]
]
"#,
    );

    let wide = run_cli(
        &["render", "--cli", "agy", "--width", "200"],
        AGY_FIXTURE,
        &env,
    );
    assert_eq!(wide.code, 0, "stderr: {}", wide.stderr);
    let wide_plain = strip_ansi(&wide.stdout);
    assert!(wide_plain.contains("auto · sandbox"));
    assert!(wide_plain.contains("Context: [░░░░░░░░░░░░░░░░]"));

    let narrow = run_cli(
        &["render", "--cli", "agy", "--width", "35"],
        AGY_FIXTURE,
        &env,
    );
    assert_eq!(narrow.code, 0, "stderr: {}", narrow.stderr);
    let narrow_plain = strip_ansi(&narrow.stdout);
    for line in narrow_plain.lines() {
        let w = UnicodeWidthStr::width(line);
        assert!(w <= 35, "line exceeded 35 columns (got {w}): {line:?}");
    }
    assert!(
        narrow_plain.contains("Gemini 3.8 Flash"),
        "high-priority model should be kept: {narrow_plain:?}"
    );
    assert!(
        !narrow_plain.contains("auto · sandbox"),
        "low-priority mode should drop at 35 cols: {narrow_plain:?}"
    );

    for style in ["powerline", "pills"] {
        env.write_config(&format!(
            r#"
style = "{style}"
theme = "tokyo-night"
nerd_fonts = true
lines = [["model", "mode", "tokens"], ["quota", "context_bar"]]
"#
        ));
        let res = run_cli(
            &["render", "--cli", "agy", "--width", "36"],
            AGY_FIXTURE,
            &env,
        );
        assert_eq!(res.code, 0);
        let plain = strip_ansi(&res.stdout);
        for line in plain.lines() {
            let w = UnicodeWidthStr::width(line);
            assert!(
                w <= 36,
                "style={style} exceeded 36 columns (got {w}): {line:?}"
            );
        }
    }

    env.write_config(r#"lines = [["model", "mode", "tokens"]]"#);
    let tiny = run_cli(
        &["render", "--cli", "agy", "--width", "18"],
        AGY_FIXTURE,
        &env,
    );
    assert_eq!(tiny.code, 0);
    let tiny_plain = strip_ansi(&tiny.stdout);
    for line in tiny_plain.lines() {
        let w = UnicodeWidthStr::width(line);
        assert!(w <= 18, "line exceeded 18 columns (got {w}): {line:?}");
    }
}

#[test]
fn ansi16_pills_keep_contrast_no_color_disables_fallback_escapes_and_tiny_widths_fit() {
    let env = TestEnv::new().with_var("TERM", "linux");
    env.write_config(
        r#"
theme = "catppuccin"
style = "pills"
color_depth = "auto"
lines = [["model", "mode"]]
"#,
    );
    let res = run_cli(&["render", "--cli", "agy"], AGY_FIXTURE, &env);
    assert_eq!(res.code, 0);
    assert!(
        !res.stdout.contains("\x1b[38;2;"),
        "TERM=linux auto depth must not emit truecolor: {:?}",
        res.stdout
    );
    assert!(
        !res.stdout.contains("90;100m"),
        "ANSI-16 mode text must not collide with bright-black surface: {:?}",
        res.stdout
    );

    let no_color_env = TestEnv::new().with_var("NO_COLOR", "1");
    let fb = run_cli(&["render", "--cli", "agy"], "", &no_color_env);
    assert_eq!(fb.code, 0);
    assert!(
        !fb.stdout.contains("\x1b["),
        "NO_COLOR must suppress fallback escapes: {:?}",
        fb.stdout
    );

    let emoji_payload = r#"{"model":{"display_name":"☀️☀️☀️☀️☀️☀️"}}"#;
    let r5 = run_cli(
        &["render", "--cli", "agy", "--width", "5"],
        emoji_payload,
        &env,
    );
    assert_eq!(r5.code, 0);
    let p5 = strip_ansi(&r5.stdout);
    let w5 = UnicodeWidthStr::width(p5.trim());
    assert!(w5 <= 5, "emoji line exceeded 5 cols (got {w5}): {p5:?}");

    let r2 = run_cli(
        &["render", "--cli", "agy", "--width", "2"],
        AGY_FIXTURE,
        &env,
    );
    assert_eq!(r2.code, 0);
    let p2 = strip_ansi(&r2.stdout);
    for line in p2.lines() {
        let w2 = UnicodeWidthStr::width(line);
        assert!(
            w2 <= 2,
            "pills at width=2 exceeded 2 cols (got {w2}): {line:?}"
        );
    }
}

#[test]
fn narrow_truncation_preserves_extended_grapheme_clusters_without_splitting() {
    let env = TestEnv::new();
    env.write_config(
        r#"
style = "plain"
color_depth = "none"
lines = [["model"]]
"#,
    );

    let cases = [
        ("☀️XY", "2", "…"),
        ("☀️XY", "3", "☀️…"),
        ("🇫🇷XY", "2", "…"),
        ("🇫🇷XY", "3", "🇫🇷…"),
        ("👩‍💻XY", "2", "…"),
        ("👩‍💻XY", "3", "👩‍💻…"),
        ("👨‍👩‍👧‍👦XY", "2", "…"),
        ("👨‍👩‍👧‍👦XY", "3", "👨‍👩‍👧‍👦…"),
        ("e\u{0301}a\u{0308}XY", "2", "e\u{0301}…"),
        ("e\u{0301}a\u{0308}XY", "3", "e\u{0301}a\u{0308}…"),
    ];

    for (model_name, width, expected) in cases {
        let payload = serde_json::json!({
            "model": { "display_name": model_name }
        })
        .to_string();
        let res = run_cli(
            &["render", "--cli", "agy", "--width", width],
            &payload,
            &env,
        );
        assert_eq!(
            res.code, 0,
            "model={model_name:?} width={width} stderr: {}",
            res.stderr
        );
        let rendered = res.stdout.trim_end_matches('\n');
        let limit: usize = width.parse().expect("numeric width");
        assert!(
            UnicodeWidthStr::width(rendered) <= limit,
            "model={model_name:?} width={width} exceeded limit: {rendered:?}"
        );
        assert_eq!(
            rendered, expected,
            "model={model_name:?} width={width} produced split cluster"
        );
    }
}
