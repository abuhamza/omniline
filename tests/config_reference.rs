//! Keeps docs/configuration.md in step with the configuration the code accepts.

use std::collections::BTreeSet;

use omniline::config::{Config, CustomWidgetConfig};
use omniline::presets::BUILTIN_PRESETS;
use omniline::preview::ALL_CLIS;
use omniline::theme::ThemeName;
use omniline::widgets::BUILTIN_WIDGETS;

fn reference() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/configuration.md");
    // Windows checkouts may convert the file to CRLF line endings.
    std::fs::read_to_string(path)
        .expect("docs/configuration.md exists")
        .replace("\r\n", "\n")
}

/// The text under `heading` up to the next heading of the same or a higher level.
fn section<'a>(doc: &'a str, heading: &str) -> &'a str {
    let start = doc
        .find(&format!("\n{heading}\n"))
        .unwrap_or_else(|| panic!("missing heading {heading:?}"));
    let level = heading.chars().take_while(|&c| c == '#').count();
    let body = &doc[start + heading.len() + 2..];
    let end = body
        .match_indices("\n#")
        .find(|(i, _)| body[i + 1..].chars().take_while(|&c| c == '#').count() <= level)
        .map_or(body.len(), |(i, _)| i);
    &body[..end]
}

fn keys_of(value: serde_json::Value) -> Vec<String> {
    value
        .as_object()
        .expect("serializes to an object")
        .keys()
        .cloned()
        .collect()
}

fn assert_documents_option(section: &str, key: &str, context: &str) {
    assert!(
        section.contains(&format!("| `{key}` |")),
        "{context}: option `{key}` is missing from its table in docs/configuration.md"
    );
}

#[test]
fn every_builtin_widget_has_exactly_one_section() {
    let doc = reference();
    let widgets = section(&doc, "## Widgets");
    let documented: BTreeSet<&str> = widgets
        .lines()
        .filter_map(|l| l.strip_prefix("### `"))
        .filter_map(|l| l.strip_suffix('`'))
        .collect();
    let builtin: BTreeSet<&str> = BUILTIN_WIDGETS.iter().copied().collect();
    assert_eq!(
        documented, builtin,
        "widget sections in docs/configuration.md must match BUILTIN_WIDGETS"
    );
}

#[test]
fn every_widget_option_is_documented_in_its_section() {
    let doc = reference();
    let shared = section(&doc, "## Widgets");
    let widgets = serde_json::to_value(Config::default().widgets).unwrap();
    for name in BUILTIN_WIDGETS {
        let options = widgets
            .get(name)
            .unwrap_or_else(|| panic!("WidgetsConfig has no `{name}` field"));
        let own = section(&doc, &format!("### `{name}`"));
        for key in keys_of(options.clone()) {
            if key == "disabled" || key == "color" {
                assert_documents_option(shared, &key, "shared widget options");
            } else {
                assert_documents_option(own, &key, name);
            }
        }
    }
}

#[test]
fn every_top_level_key_is_documented() {
    let doc = reference();
    let top = section(&doc, "## Top-level keys");
    let mut keys = keys_of(serde_json::to_value(Config::default()).unwrap());
    // Empty maps are skipped when serializing, but both are valid keys.
    keys.extend(["custom".to_string(), "overrides".to_string()]);
    for key in keys {
        assert_documents_option(top, &key, "top-level keys");
    }
}

#[test]
fn every_custom_widget_option_is_documented() {
    let doc = reference();
    let custom = section(&doc, "## Custom widgets");
    for key in keys_of(serde_json::to_value(CustomWidgetConfig::default()).unwrap()) {
        assert_documents_option(custom, &key, "custom widgets");
    }
}

#[test]
fn every_theme_cli_and_preset_name_is_listed() {
    let doc = reference();
    let top = section(&doc, "## Top-level keys");
    for theme in ThemeName::ALL {
        assert!(
            top.contains(&format!("`{}`", theme.as_str())),
            "theme `{}` is missing from the `theme` row",
            theme.as_str()
        );
    }
    let overrides = section(&doc, "## Per-CLI overrides");
    for cli in ALL_CLIS {
        assert!(
            overrides.contains(&format!("`{cli}`")),
            "CLI `{cli}` is missing from the overrides section"
        );
    }
    let presets = section(&doc, "## Presets");
    for preset in BUILTIN_PRESETS {
        assert!(
            presets.contains(&format!("`{}`", preset.name)),
            "preset `{}` is missing from the presets section",
            preset.name
        );
    }
}

/// The Default cell of the `| `key` | type | default | description |` row in `section`.
fn documented_default<'a>(section: &'a str, key: &str, context: &str) -> &'a str {
    let row = section
        .lines()
        .find(|l| l.starts_with(&format!("| `{key}` |")))
        .unwrap_or_else(|| panic!("{context}: no table row for `{key}`"));
    row.split(" | ")
        .nth(2)
        .unwrap_or_else(|| panic!("{context}: row for `{key}` has no default cell"))
        .trim()
}

fn expected_default(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => "none".to_string(),
        other => format!("`{other}`"),
    }
}

fn assert_defaults_match(section: &str, defaults: serde_json::Value, skip: &[&str], context: &str) {
    for (key, value) in defaults.as_object().expect("serializes to an object") {
        if skip.contains(&key.as_str()) {
            continue;
        }
        assert_eq!(
            documented_default(section, key, context),
            expected_default(value),
            "{context}: documented default for `{key}` differs from the code"
        );
    }
}

#[test]
fn documented_defaults_match_the_code() {
    let doc = reference();
    let widgets = serde_json::to_value(Config::default().widgets).unwrap();
    for name in BUILTIN_WIDGETS {
        let own = section(&doc, &format!("### `{name}`"));
        // `disabled` and `color` live in the shared table; `color` varies per widget.
        assert_defaults_match(own, widgets[name].clone(), &["disabled", "color"], name);
    }

    let custom = section(&doc, "## Custom widgets");
    assert_defaults_match(
        custom,
        serde_json::to_value(CustomWidgetConfig::default()).unwrap(),
        // `color` is unset in code and falls back to cyan when rendering.
        &["color"],
        "custom widgets",
    );

    let top = section(&doc, "## Top-level keys");
    assert_defaults_match(
        top,
        serde_json::to_value(Config::default()).unwrap(),
        // Tables and the multi-line layout are described in prose; the
        // separator cell escapes its pipe for Markdown.
        &["lines", "widgets", "separator"],
        "top-level keys",
    );
}
