use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::cache::TtlCache;
use crate::config::{Config, CustomWidgetConfig};
use crate::env::RuntimeEnv;
use crate::widgets::is_builtin_widget;

const MAX_CUSTOM_STDOUT_BYTES: usize = 4096;

enum ExecOutcome {
    Success(String),
    Failed,
    TimedOut,
}

pub fn collect_custom_outputs(
    cwd: Option<&Path>,
    config: &Config,
    env: &dyn RuntimeEnv,
    now_unix: i64,
) -> BTreeMap<String, String> {
    if config.custom.is_empty() {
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
        let Some(cfg) = config.custom.get(name) else {
            continue;
        };
        if cfg.disabled || cfg.command.trim().is_empty() {
            continue;
        }
        if let Some(output) = evaluate_custom_widget(
            name,
            cfg,
            cwd,
            &cwd_key,
            path_override.as_deref(),
            &cache,
            now_unix,
        ) {
            results.insert(name.to_string(), output);
        }
    }

    results
}

fn evaluate_custom_widget(
    name: &str,
    cfg: &CustomWidgetConfig,
    cwd: Option<&Path>,
    cwd_key: &str,
    path_override: Option<&str>,
    cache: &TtlCache,
    now_unix: i64,
) -> Option<String> {
    let cache_key = format!("{name}|{cwd_key}");
    let fingerprint = serde_json::to_string(&(
        &cfg.command,
        cfg.when.as_deref().unwrap_or(""),
        path_override.unwrap_or(""),
    ))
    .unwrap_or_default();

    if let Some(cached) = cache.get::<Option<String>>(
        "custom",
        &cache_key,
        &fingerprint,
        cfg.ttl_seconds,
        now_unix,
    ) {
        return cached;
    }

    let timeout = Duration::from_millis(cfg.timeout_ms.clamp(20, 5000));

    if let Some(when_cmd) = cfg.when.as_deref().filter(|s| !s.trim().is_empty()) {
        match run_shell_command(when_cmd, cwd, path_override, timeout) {
            ExecOutcome::Success(out) => {
                let lower = out.trim().to_ascii_lowercase();
                if lower == "false" || lower == "0" {
                    if cfg.ttl_seconds > 0 {
                        cache.put(
                            "custom",
                            &cache_key,
                            &fingerprint,
                            now_unix,
                            &None::<String>,
                        );
                    }
                    return None;
                }
            }
            ExecOutcome::Failed => {
                if cfg.ttl_seconds > 0 {
                    cache.put(
                        "custom",
                        &cache_key,
                        &fingerprint,
                        now_unix,
                        &None::<String>,
                    );
                }
                return None;
            }
            ExecOutcome::TimedOut => return None,
        }
    }

    match run_shell_command(&cfg.command, cwd, path_override, timeout) {
        ExecOutcome::Success(out) => {
            let cleaned = sanitize_first_line(&out);
            if cfg.ttl_seconds > 0 {
                cache.put("custom", &cache_key, &fingerprint, now_unix, &cleaned);
            }
            cleaned
        }
        ExecOutcome::Failed | ExecOutcome::TimedOut => None,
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

fn terminate_process_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let pid = child.id();
        if pid > 1 {
            let pgid = format!("-{pid}");
            let _ = Command::new("kill")
                .args(["-s", "KILL", "--", &pgid])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn run_shell_command(
    script: &str,
    cwd: Option<&Path>,
    path_override: Option<&str>,
    timeout: Duration,
) -> ExecOutcome {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", script]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", script]);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
        }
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

    let Ok(mut child) = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return ExecOutcome::Failed;
    };

    let Some(mut stdout) = child.stdout.take() else {
        terminate_process_tree(&mut child);
        return ExecOutcome::Failed;
    };

    // Retain at most MAX_CUSTOM_STDOUT_BYTES while draining the remainder so commands
    // producing long output do not abort with SIGPIPE.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        let mut chunk = [0u8; 1024];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if kept.len() < MAX_CUSTOM_STDOUT_BYTES {
                        let remaining = MAX_CUSTOM_STDOUT_BYTES - kept.len();
                        kept.extend_from_slice(&chunk[..n.min(remaining)]);
                    }
                }
            }
        }
        let _ = tx.send(kept);
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    terminate_process_tree(&mut child);
                    return ExecOutcome::TimedOut;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => {
                terminate_process_tree(&mut child);
                return ExecOutcome::Failed;
            }
        }
    };

    if !status.success() {
        return ExecOutcome::Failed;
    }

    let remaining = deadline.saturating_duration_since(Instant::now());
    match rx.recv_timeout(remaining) {
        Ok(bytes) => ExecOutcome::Success(String::from_utf8_lossy(&bytes).into_owned()),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            terminate_process_tree(&mut child);
            ExecOutcome::TimedOut
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => ExecOutcome::Failed,
    }
}
