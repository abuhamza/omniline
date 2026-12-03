use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::cache::TtlCache;
use crate::config::{Config, CustomWidgetConfig};
use crate::env::RuntimeEnv;
use crate::widgets::is_builtin_widget;

use super::process::{Cancellation, Output, ProcessBudget};

const MAX_CUSTOM_STDOUT_BYTES: usize = 4096;

pub fn collect_custom_outputs(
    cwd: Option<&Path>,
    config: &Config,
    env: &dyn RuntimeEnv,
    now_unix: i64,
) -> BTreeMap<String, String> {
    collect_custom_outputs_cancellable(cwd, config, env, now_unix, &Cancellation::default())
}

pub(super) fn collect_custom_outputs_cancellable(
    cwd: Option<&Path>,
    config: &Config,
    env: &dyn RuntimeEnv,
    now_unix: i64,
    cancellation: &Cancellation,
) -> BTreeMap<String, String> {
    if cancellation.is_cancelled() || config.custom.is_empty() {
        return BTreeMap::new();
    }

    let mut active_names: BTreeSet<&str> = BTreeSet::new();
    for widget_name in config.lines.iter().flatten() {
        if let Some(name) = widget_name.strip_prefix("custom.") {
            if config.custom.contains_key(name) {
                active_names.insert(name);
            }
        } else if !is_builtin_widget(widget_name.as_str())
            && config.custom.contains_key(widget_name.as_str())
        {
            active_names.insert(widget_name.as_str());
        }
    }

    if active_names.is_empty() {
        return BTreeMap::new();
    }

    let cache = TtlCache::new(env.cache_dir());
    let cwd_key = cwd
        .map(|p| {
            p.canonicalize()
                .unwrap_or_else(|_| p.to_path_buf())
                .to_string_lossy()
                .into_owned()
        })
        .unwrap_or_default();
    let path_override = env.env_var("PATH");

    let mut results = BTreeMap::new();
    for name in active_names {
        if cancellation.is_cancelled() {
            break;
        }
        let Some(cfg) = config.custom.get(name) else {
            continue;
        };
        if cfg.disabled || cfg.command.trim().is_empty() {
            continue;
        }
        if let Some(output) = evaluate_custom_widget(
            &format!("{name}|{cwd_key}"),
            cfg,
            cwd,
            path_override.as_deref(),
            &cache,
            now_unix,
            cancellation,
        ) {
            results.insert(name.to_string(), output);
        }
    }

    results
}

fn evaluate_custom_widget(
    cache_key: &str,
    cfg: &CustomWidgetConfig,
    cwd: Option<&Path>,
    path_override: Option<&str>,
    cache: &TtlCache,
    now_unix: i64,
    cancellation: &Cancellation,
) -> Option<String> {
    let fingerprint = serde_json::to_string(&(
        &cfg.command,
        cfg.when.as_deref().unwrap_or(""),
        path_override.unwrap_or(""),
    ))
    .unwrap_or_default();

    if let Some(cached) =
        cache.get::<Option<String>>("custom", cache_key, &fingerprint, cfg.ttl_seconds, now_unix)
    {
        return cached;
    }

    let timeout = Duration::from_millis(cfg.timeout_ms.clamp(20, 5000));

    if let Some(when_cmd) = cfg.when.as_deref().filter(|s| !s.trim().is_empty()) {
        match run_shell_command(when_cmd, cwd, path_override, timeout, cancellation) {
            Output::Success(out) => {
                let out = String::from_utf8_lossy(&out);
                let lower = out.trim().to_ascii_lowercase();
                if lower == "false" || lower == "0" {
                    if cfg.ttl_seconds > 0 {
                        cache.put("custom", cache_key, &fingerprint, now_unix, &None::<String>);
                    }
                    return None;
                }
            }
            Output::Failed => {
                if cfg.ttl_seconds > 0 {
                    cache.put("custom", cache_key, &fingerprint, now_unix, &None::<String>);
                }
                return None;
            }
            Output::TimedOut => return None,
        }
    }

    match run_shell_command(&cfg.command, cwd, path_override, timeout, cancellation) {
        Output::Success(out) => {
            let cleaned = sanitize_first_line(&String::from_utf8_lossy(&out));
            if cfg.ttl_seconds > 0 {
                cache.put("custom", cache_key, &fingerprint, now_unix, &cleaned);
            }
            cleaned
        }
        Output::Failed | Output::TimedOut => None,
    }
}

fn sanitize_first_line(raw: &str) -> Option<String> {
    for line in raw.lines() {
        let cleaned: String = line
            .chars()
            .filter(|&c| !c.is_control() || c == ' ')
            .collect();
        let trimmed = cleaned.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

fn run_shell_command(
    script: &str,
    cwd: Option<&Path>,
    path_override: Option<&str>,
    timeout: Duration,
    cancellation: &Cancellation,
) -> Output {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", script]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", script]);
        c
    };

    // Always bind to the supplied workspace path so nonexistent paths fail cleanly
    // instead of running in omniline's own working directory.
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    if let Some(path) = path_override {
        cmd.env("PATH", path);
    }

    ProcessBudget::new(timeout, cancellation).run(&mut cmd, MAX_CUSTOM_STDOUT_BYTES)
}
