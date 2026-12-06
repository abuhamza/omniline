mod common;

use common::TestEnv;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use omniline::config::Config;
use omniline::theme::ThemeName;
use omniline::tui::{EditorApp, run_with_backend};
use ratatui::backend::TestBackend;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn shift_key(ch: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(ch), KeyModifiers::SHIFT)
}

fn buffer_text(terminal: &ratatui::Terminal<TestBackend>) -> String {
    let buf = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

#[test]
fn tui_renders_3_pane_layout_and_updates_live_preview_on_cli_width_theme_style_nf_and_preset() {
    let env = TestEnv::new();
    let mut app = EditorApp::load(None, &env).expect("load default editor app");

    // 1. Initial frame check (no keys yet)
    let term = run_with_backend(&mut app, TestBackend::new(110, 28), [], &env).expect("render");
    let frame = buffer_text(&term);
    assert!(
        frame.contains("Live Preview"),
        "missing top preview pane:\n{frame}"
    );
    assert!(
        frame.contains("Lines & Widgets"),
        "missing bottom-left tree pane:\n{frame}"
    );
    assert!(
        frame.contains("Inspector"),
        "missing bottom-right inspector pane:\n{frame}"
    );
    assert!(
        frame.contains("[s] Save"),
        "missing footer keybindings:\n{frame}"
    );
    assert!(
        frame.contains("CLI: agy"),
        "expected initial CLI=agy:\n{frame}"
    );
    assert!(
        frame.contains("Gemini 3.8 Flash"),
        "expected live agy preview:\n{frame}"
    );

    // 2. Cycle CLI (c -> claude), decrease width (-), cycle theme (t -> catppuccin),
    //    cycle style (y -> powerline), toggle nerd fonts (n -> true)
    let mut app2 = EditorApp::load(None, &env).expect("load app");
    let term2 = run_with_backend(
        &mut app2,
        TestBackend::new(110, 28),
        [
            key(KeyCode::Char('c')),
            key(KeyCode::Char('-')),
            key(KeyCode::Char('t')),
            key(KeyCode::Char('y')),
            key(KeyCode::Char('n')),
        ],
        &env,
    )
    .expect("run keys");
    let frame2 = buffer_text(&term2);
    assert!(
        frame2.contains("CLI: claude"),
        "CLI must switch to claude:\n{frame2}"
    );
    assert!(
        frame2.contains("Claude Opus 4.6"),
        "live preview must render Claude payload:\n{frame2}"
    );
    assert!(
        frame2.contains("Width: 98"),
        "width must decrement by 10:\n{frame2}"
    );
    assert!(
        frame2.contains("Theme: catppuccin"),
        "theme must cycle:\n{frame2}"
    );
    assert!(
        frame2.contains("Style: powerline"),
        "style must cycle:\n{frame2}"
    );
    assert!(
        frame2.contains("NF: on"),
        "nerd fonts must toggle on:\n{frame2}"
    );

    // 3. Cycle preset (p -> compact/nord, p -> powerline/tokyo-night) updates layout and look
    let mut app3 = EditorApp::load(None, &env).expect("load app");
    let _ = run_with_backend(
        &mut app3,
        TestBackend::new(110, 28),
        [key(KeyCode::Char('p'))],
        &env,
    )
    .expect("cycle preset to compact");
    assert_eq!(app3.config.theme, ThemeName::Nord);
    let _ = run_with_backend(
        &mut app3,
        TestBackend::new(110, 28),
        [key(KeyCode::Char('p'))],
        &env,
    )
    .expect("cycle preset to powerline");
    assert_eq!(app3.config.theme, ThemeName::TokyoNight);
}

#[test]
fn narrow_editor_keeps_actions_visible_and_can_reset_to_pane_width() {
    let env = TestEnv::new();
    let mut app = EditorApp::load(None, &env).expect("load editor");
    let term = run_with_backend(&mut app, TestBackend::new(55, 20), [], &env).expect("render");
    let frame = buffer_text(&term);
    for label in ["Width: 53", "[s] Save", "[q] Quit", "[p] Preset"] {
        assert!(frame.contains(label), "missing {label}:\n{frame}");
    }
    let term = run_with_backend(
        &mut app,
        TestBackend::new(55, 20),
        [key(KeyCode::Char('+'))],
        &env,
    )
    .expect("simulate a wider preview");
    assert!(buffer_text(&term).contains("Width: 63"));
    let term = run_with_backend(
        &mut app,
        TestBackend::new(57, 20),
        [key(KeyCode::Char('0'))],
        &env,
    )
    .expect("fit the preview to the resized pane");
    assert!(buffer_text(&term).contains("Width: 55"));
}

#[test]
fn tui_adds_reorders_toggles_deletes_widgets_and_saves_preserving_overrides_and_custom() {
    let env = TestEnv::new();
    let cfg_path = env.write_config(
        r#"
theme = "ansi"
style = "plain"
lines = [
  ["model", "mode"],
  ["context_bar"]
]

[custom.demo]
command = "echo hi"
ttl_seconds = 30

[overrides.claude]
separator = " :: "
"#,
    );

    let mut app = EditorApp::load(Some(&cfg_path), &env).expect("load config");
    // Add first widget, reorder it above `mode`, toggle/delete `mode`, switch theme, save, and quit.
    let _term = run_with_backend(
        &mut app,
        TestBackend::new(110, 28),
        [
            key(KeyCode::Char('a')),
            key(KeyCode::Enter), // adds widget to line 1 (now: model, mode, <added>)
            shift_key('K'),      // moves newly added widget up (now: model, <added>, mode)
            key(KeyCode::Down),  // moves cursor to `mode`
            key(KeyCode::Char(' ')), // toggles `mode.disabled = true`
            key(KeyCode::Char('d')), // deletes `mode` from line 1
            key(KeyCode::Char('t')), // theme -> catppuccin
            key(KeyCode::Char('s')), // saves to disk
            key(KeyCode::Char('q')), // exits
        ],
        &env,
    )
    .expect("run edit journey");

    let saved_raw = std::fs::read_to_string(&cfg_path).expect("read saved config");
    let saved: Config = toml::from_str(&saved_raw).expect("saved TOML must parse cleanly");
    assert_eq!(saved.theme, ThemeName::Catppuccin);
    assert_eq!(
        saved.lines[0].len(),
        2,
        "expected 2 widgets on line 1: {:?}",
        saved.lines[0]
    );
    assert_eq!(saved.lines[0][0], "model");
    assert!(saved.widgets.mode.disabled, "Space toggle must persist");
    assert!(
        saved.custom.contains_key("demo"),
        "[custom.demo] must be preserved"
    );
    assert!(
        saved.overrides.contains_key("claude"),
        "[overrides.claude] must be preserved"
    );
}

#[test]
fn tui_quit_without_saving_leaves_existing_config_file_untouched() {
    let env = TestEnv::new();
    let original = "theme = \"nord\"\nstyle = \"plain\"\nlines = [[\"model\"]]\n";
    let cfg_path = env.write_config(original);

    let mut app = EditorApp::load(Some(&cfg_path), &env).expect("load config");
    let _term = run_with_backend(
        &mut app,
        TestBackend::new(110, 28),
        [
            key(KeyCode::Char('t')),
            key(KeyCode::Char('y')),
            key(KeyCode::Char('d')),
            key(KeyCode::Char('q')),
        ],
        &env,
    )
    .expect("quit without saving");

    let on_disk = std::fs::read_to_string(&cfg_path).expect("read config");
    assert_eq!(
        on_disk, original,
        "quitting without save must leave config untouched"
    );
}

#[test]
fn tui_preserves_comments_shows_override_warning_scrolls_picker_and_fits_footer_at_80_cols() {
    let env = TestEnv::new();
    let cfg_path = env.write_config(
        r#"# User's personal header comment
theme = "ansi"
style = "pills"
color_depth = "ansi16"
# keep this line order
lines = [
  ["model", "mode"],
  ["context_bar"]
]

[overrides.claude.widgets.model]
disabled = false
"#,
    );

    // 1. At 80x16: footer keeps [s] Save & [q] Quit visible; Up in add_picker scrolls to `cli`;
    //    switching CLI to claude surfaces [overrides.claude] mask warning when toggling model;
    //    saving preserves `# User's personal header comment`.
    let mut app = EditorApp::load(Some(&cfg_path), &env).expect("load");
    let term = run_with_backend(
        &mut app,
        TestBackend::new(80, 16),
        [
            key(KeyCode::Char('c')), // -> claude
            key(KeyCode::Char(' ')), // disable model in base while [overrides.claude] forces disabled=false
            key(KeyCode::Char('a')), // open add picker
            key(KeyCode::Up),        // wrap to last item (`cli`), must scroll into view!
            key(KeyCode::Enter),     // add `cli`
            key(KeyCode::Char('s')), // save preserving comments
        ],
        &env,
    )
    .expect("run 80x16 journey");

    let frame = buffer_text(&term);
    assert!(
        frame.contains("[s] Save") && frame.contains("[q] Quit"),
        "80-col footer must keep Save and Quit visible:\n{frame}"
    );
    assert!(
        frame.contains("override!"),
        "expected override indicator when [overrides.claude] masks base edit:\n{frame}"
    );

    // Verify ANSI-16 pill background color actually landed on the preview cell style
    let buf = term.backend().buffer();
    let has_non_default_bg =
        (1..5).any(|y| (1..79).any(|x| buf[(x, y)].bg != ratatui::style::Color::Reset));
    assert!(
        has_non_default_bg,
        "ANSI-16 pills preview must paint non-default bg cells"
    );

    let saved_raw = std::fs::read_to_string(&cfg_path).unwrap();
    assert!(
        saved_raw.contains("# User's personal header comment")
            && saved_raw.contains("# keep this line order"),
        "saving must preserve existing TOML comments:\n{saved_raw}"
    );
    let parsed: Config = toml::from_str(&saved_raw).unwrap();
    assert!(parsed.lines[0].contains(&"cli".to_string()));
}
