use std::io::Write;
use std::path::Path;

use serde::{Deserializer, Serialize};

use crate::env::RuntimeEnv;
use crate::preview::ALL_CLIS;
use crate::widgets::is_builtin_widget;

use super::{Config, resolve_config_path};

#[derive(Serialize)]
struct Diagnostic {
    code: &'static str,
    path: String,
    message: String,
}

pub(crate) fn run_validation(
    explicit_path: Option<&Path>,
    json: bool,
    stdout: &mut impl Write,
    env: &dyn RuntimeEnv,
) -> i32 {
    let mut diagnostics = Vec::new();
    let result = resolve_config_path(explicit_path, env).and_then(|path| {
        std::fs::read_to_string(&path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))
    });
    match result {
        Ok(raw) => validate(&raw, &mut diagnostics),
        Err(message) => diagnostics.push(Diagnostic {
            code: "read_error",
            path: String::new(),
            message,
        }),
    }

    let ok = diagnostics.is_empty();
    if json {
        let report = serde_json::json!({
            "ok": ok,
            "diagnostics": diagnostics,
        });
        let _ = writeln!(stdout, "{report}");
    } else if ok {
        let _ = writeln!(stdout, "Configuration is valid.");
    } else {
        for diagnostic in diagnostics {
            if diagnostic.path.is_empty() {
                let _ = writeln!(stdout, "{}", diagnostic.message);
            } else {
                let _ = writeln!(stdout, "{}: {}", diagnostic.path, diagnostic.message);
            }
        }
    }
    i32::from(!ok)
}

fn validate(raw: &str, diagnostics: &mut Vec<Diagnostic>) {
    let base = toml::Deserializer::parse(raw)
        .and_then(|deserializer| parse_fields(deserializer, "", diagnostics));
    let config = match base {
        Ok(config) => config,
        Err(error) => {
            diagnostics.push(Diagnostic {
                code: "invalid_config",
                path: String::new(),
                message: error.to_string(),
            });
            return;
        }
    };

    check_widgets(&config, "", diagnostics);
    for (name, overlay) in &config.overrides {
        let path = format!("overrides.{name}");
        let Some(cli) = ALL_CLIS.into_iter().find(|cli| cli.to_string() == *name) else {
            diagnostics.push(Diagnostic {
                code: "unknown_cli",
                path,
                message: "unknown CLI override".to_string(),
            });
            continue;
        };
        let prefix = format!("{path}.");
        if overlay.contains_key("overrides") {
            diagnostics.push(Diagnostic {
                code: "unknown_key",
                path: format!("{prefix}overrides"),
                message: "an override cannot contain another override".to_string(),
            });
        }
        if let Err(error) = parse_fields(toml::Value::Table(overlay.clone()), &prefix, diagnostics)
        {
            diagnostics.push(Diagnostic {
                code: "invalid_config",
                path,
                message: error.to_string(),
            });
            continue;
        }
        match config.resolve_for_cli(Some(cli)) {
            Ok(effective) if overlay.contains_key("lines") => {
                check_widgets(&effective, &prefix, diagnostics);
            }
            Ok(_) => {}
            Err(message) => diagnostics.push(Diagnostic {
                code: "invalid_config",
                path,
                message,
            }),
        }
    }
}

fn parse_fields<'de, D: Deserializer<'de>>(
    deserializer: D,
    prefix: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Config, D::Error> {
    serde_ignored::deserialize(deserializer, |key| {
        diagnostics.push(Diagnostic {
            code: "unknown_key",
            path: format!("{prefix}{key}"),
            message: "unknown configuration key".to_string(),
        });
    })
}

fn check_widgets(config: &Config, prefix: &str, diagnostics: &mut Vec<Diagnostic>) {
    for (row, widgets) in config.lines.iter().enumerate() {
        for (index, name) in widgets.iter().enumerate() {
            let exists = match name.strip_prefix("custom.") {
                Some(custom) => config.custom.contains_key(custom),
                None => is_builtin_widget(name) || config.custom.contains_key(name),
            };
            if !exists {
                diagnostics.push(Diagnostic {
                    code: "unknown_widget",
                    path: format!("{prefix}lines[{row}][{index}]"),
                    message: format!("unknown widget {name:?}"),
                });
            }
        }
    }
}
