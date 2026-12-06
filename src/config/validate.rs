use std::io::{ErrorKind, Write};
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
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    location: Option<Location>,
}

#[derive(Serialize)]
struct Location {
    line: usize,
    column: usize,
}

impl Diagnostic {
    fn new(code: &'static str, path: String, message: impl Into<String>) -> Self {
        Self {
            code,
            path,
            message: message.into(),
            location: None,
        }
    }

    fn invalid_toml(error: toml::de::Error, raw: &str) -> Self {
        let location = error
            .span()
            .and_then(|span| raw.get(..span.start))
            .map(|before| Location {
                line: before.bytes().filter(|&byte| byte == b'\n').count() + 1,
                column: before.rsplit('\n').next().unwrap_or("").chars().count() + 1,
            });
        Self {
            location,
            ..Self::new("invalid_config", String::new(), error.to_string())
        }
    }
}

pub(crate) fn run_validation(
    explicit_path: Option<&Path>,
    json: bool,
    stdout: &mut impl Write,
    env: &dyn RuntimeEnv,
) -> i32 {
    let mut diagnostics = Vec::new();
    let using_defaults = match resolve_config_path(explicit_path, env) {
        Ok(path) => match std::fs::read_to_string(&path) {
            Ok(raw) => {
                validate(&raw, &mut diagnostics);
                false
            }
            Err(error) if explicit_path.is_none() && error.kind() == ErrorKind::NotFound => true,
            Err(error) => {
                diagnostics.push(Diagnostic::new(
                    "read_error",
                    String::new(),
                    format!("failed to read {}: {error}", path.display()),
                ));
                false
            }
        },
        // Resolving the implicit path can fail when there is no config directory.
        // The renderer uses built-in defaults in the same case.
        Err(_) => true,
    };

    let ok = diagnostics.is_empty();
    if json {
        let report = serde_json::json!({
            "ok": ok,
            "using_defaults": using_defaults,
            "diagnostics": diagnostics,
        });
        let _ = writeln!(stdout, "{report}");
    } else if using_defaults {
        let _ = writeln!(stdout, "No config file found. Using built-in defaults.");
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
            diagnostics.push(Diagnostic::invalid_toml(error, raw));
            return;
        }
    };

    check_widgets(&config, "", diagnostics);
    for (name, overlay) in &config.overrides {
        let path = format!("overrides.{name}");
        let Some(cli) = ALL_CLIS.into_iter().find(|cli| cli.to_string() == *name) else {
            diagnostics.push(Diagnostic::new("unknown_cli", path, "unknown CLI override"));
            continue;
        };
        let prefix = format!("{path}.");
        if overlay.contains_key("overrides") {
            diagnostics.push(Diagnostic::new(
                "unknown_key",
                format!("{prefix}overrides"),
                "an override cannot contain another override",
            ));
        }
        if let Err(error) = parse_fields(toml::Value::Table(overlay.clone()), &prefix, diagnostics)
        {
            diagnostics.push(Diagnostic::new("invalid_config", path, error.to_string()));
            continue;
        }
        match config.resolve_for_cli(Some(cli)) {
            Ok(effective) if overlay.contains_key("lines") => {
                check_widgets(&effective, &prefix, diagnostics);
            }
            Ok(_) => {}
            Err(message) => diagnostics.push(Diagnostic::new("invalid_config", path, message)),
        }
    }
}

fn parse_fields<'de, D: Deserializer<'de>>(
    deserializer: D,
    prefix: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Config, D::Error> {
    serde_ignored::deserialize(deserializer, |key| {
        diagnostics.push(Diagnostic::new(
            "unknown_key",
            format!("{prefix}{key}"),
            "unknown configuration key",
        ));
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
                diagnostics.push(Diagnostic::new(
                    "unknown_widget",
                    format!("{prefix}lines[{row}][{index}]"),
                    format!("unknown widget {name:?}"),
                ));
            }
        }
    }
}
