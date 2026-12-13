use omniline::model::ContextWindow;

fn window(size: u64, used_percentage: Option<f64>, tokens: u64) -> ContextWindow {
    ContextWindow {
        size,
        used_percentage,
        active_tokens_override: (tokens > 0).then_some(tokens),
        ..ContextWindow::default()
    }
}

#[test]
fn usage_limit_follows_the_window_the_percentage_is_measured_against() {
    let cases = [
        (
            "agy exact compaction ceiling",
            window(1_048_576, Some(3.685_156_25), 18_868),
            Some(512_000),
        ),
        (
            "agy issue case near the ceiling",
            window(1_048_576, Some(93.789_062_5), 480_200),
            Some(512_000),
        ),
        (
            "fractional pct measured against the model window",
            window(1_048_576, Some(14.24), 149_318),
            Some(1_048_576),
        ),
        (
            "claude integer pct on a 1M auto-compact window",
            window(1_000_000, Some(5.0), 48_769),
            Some(1_000_000),
        ),
        (
            "claude integer pct on a 400k auto-compact window",
            window(1_000_000, Some(12.0), 48_769),
            None,
        ),
        (
            "claude 0% coincidence at very low usage",
            window(1_000_000, Some(0.0), 1_000),
            Some(1_000_000),
        ),
        (
            "codex baseline-adjusted pct",
            window(258_400, Some(7.0), 28_300),
            None,
        ),
        (
            "unknown size with fractional pct",
            window(0, Some(3.685_156_25), 18_868),
            Some(512_000),
        ),
        (
            "unknown size with integer pct",
            window(0, Some(12.0), 48_769),
            None,
        ),
        (
            "derived limit above the model window",
            window(400_000, Some(3.685_156_25), 18_868),
            None,
        ),
        (
            "no percentage falls back to the model window",
            window(200_000, None, 170_000),
            Some(200_000),
        ),
        ("no percentage and no size", window(0, None, 170_000), None),
        (
            "zero tokens at zero percent",
            window(1_048_576, Some(0.0), 0),
            Some(1_048_576),
        ),
    ];
    for (name, ctx, expected) in cases {
        assert_eq!(ctx.usage_limit(), expected, "{name}");
    }
}
