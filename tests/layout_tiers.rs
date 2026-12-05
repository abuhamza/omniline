//! Pins how rows shrink at common terminal widths: which widgets switch to
//! their compact form, which drop first, and how a lone widget is cut.

mod common;

use common::{TestEnv, run_cli};

const LAYOUT: &str = r#"color_depth = "none"
style = "plain"
lines = [
  ["model", "context_bar", "tokens", "cost", "session_clock", "cli"],
  ["quota", "git_branch", "git_diff"],
]
"#;

fn preview(config: &str, cli: &str, width: u16) -> String {
    let env = TestEnv::new();
    env.write_config(config);
    let res = run_cli(
        &["preview", "--cli", cli, "--width", &width.to_string()],
        "",
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    res.stdout
}

#[test]
fn claude_rows_shrink_by_priority_at_each_width_tier() {
    let tiers: [(u16, &str); 4] = [
        (
            120,
            "Claude Opus 4.6 (high) | Context: [█████████░░░░░░░] 108.0k/200.0k (54%) | ↓132.0k ↑14.2k | $1.42 | ⏱ 14m | [claude]\n\
             5h 58% ↻4h00m ▲pace | wk 24% ↻5d0h | ⎇ feat/v1 ↑2 ↓1 | (+42,-7)\n",
        ),
        (
            80,
            "Claude Opus 4.6 (high) | Ctx 54% | ↓132.0k ↑14.2k | $1.42 | ⏱ 14m | [claude]\n\
             5h 58% ↻4h00m ▲pace | wk 24% ↻5d0h | ⎇ feat/v1 ↑2 ↓1 | (+42,-7)\n",
        ),
        (
            60,
            "Claude Opus 4.6 | Ctx 54% | $1.42 | [claude]\n\
             5h 58% ↻4h00m ▲pace | wk 24% ↻5d0h | ⎇ feat/v1 | (+42,-7)\n",
        ),
        (
            50,
            "Claude Opus 4.6 | Ctx 54% | $1.42 | [claude]\n\
             5h 58% | wk 24% | ⎇ feat/v1 | (+42,-7)\n",
        ),
    ];
    for (width, expected) in tiers {
        assert_eq!(
            preview(LAYOUT, "claude", width),
            expected,
            "claude at {width} columns"
        );
    }
}

#[test]
fn later_quota_buckets_drop_before_earlier_ones() {
    assert_eq!(
        preview(LAYOUT, "agy", 80),
        "Gemini 3.8 Flash (High) | Ctx 38% | ↓412.0k ↑18.4k | [agy]\n\
         G 5h 27% ↻4h01m | G wk 11% ↻4d23h | 3P 5h 6% | 3P wk 3% | ⎇ feat/v1 | (+42,-7)\n"
    );
    assert_eq!(
        preview(LAYOUT, "agy", 50),
        "Gemini 3.8 Flash | Ctx 38% | [agy]\n\
         G 5h 27% | G wk 11% | 3P 5h 6% | ⎇ feat/v1\n"
    );
}

#[test]
fn a_lone_widget_is_cut_with_an_ellipsis() {
    let config = "color_depth = \"none\"\nlines = [[\"model\"]]\n";
    assert_eq!(preview(config, "claude", 12), "Claude Opus…\n");
    assert_eq!(preview(config, "claude", 8), "Claude …\n");
}
