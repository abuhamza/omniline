use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::config::Config;
use crate::enrich::WorkspaceInfo;
use crate::enrich::git::GitInfo;
use crate::env::RuntimeEnv;
use crate::model::{
    CliKind, ContextWindow, ModelInfo, QuotaBucket, QuotaWindow, SessionSnapshot, WorkspacePaths,
};
use crate::render::render_snapshot;

pub const ALL_CLIS: [CliKind; 5] = [
    CliKind::Agy,
    CliKind::Claude,
    CliKind::Gemini,
    CliKind::Codex,
    CliKind::Cursor,
];

pub fn sample_snapshot(cli: CliKind, now_unix: i64) -> (SessionSnapshot, WorkspaceInfo) {
    let home = PathBuf::from("/home/dev");
    let cwd = PathBuf::from("/home/dev/Work/omniline");
    let workspace = WorkspaceInfo {
        cwd: Some(cwd.clone()),
        home_dir: Some(home),
        git: Some(GitInfo {
            branch: Some("feat/v1".to_string()),
            ahead: 2,
            behind: 1,
            insertions: 42,
            deletions: 7,
            dirty: true,
            untracked: 0,
            repo_name: "omniline".to_string(),
            worktree_name: Some("wt-v1".to_string()),
        }),
        transcript_start_unix: None,
        custom_outputs: BTreeMap::new(),
    };

    let ws_paths = WorkspacePaths {
        cwd: Some(cwd.to_string_lossy().into_owned()),
        project_dir: Some(cwd.to_string_lossy().into_owned()),
    };

    let snapshot = match cli {
        CliKind::Agy => SessionSnapshot {
            cli: Some(CliKind::Agy),
            model: Some(ModelInfo {
                id: Some("Gemini 3.8 Flash (High)".to_string()),
                display_name: Some("Gemini 3.8 Flash (High)".to_string()),
                effort: Some("high".to_string()),
            }),
            workspace: ws_paths,
            context: Some(ContextWindow {
                size: 1_048_576,
                used_percentage: Some(38.0),
                total_input_tokens: 412_000,
                total_output_tokens: 18_400,
                current_input_tokens: 298_000,
                cache_read_tokens: 96_000,
                cache_creation_tokens: 4_000,
                active_tokens_override: None,
                exceeds_200k_tokens: false,
            }),
            quotas: vec![
                QuotaBucket {
                    key: "gemini-5h".to_string(),
                    label: "G 5h".to_string(),
                    window: QuotaWindow::FiveHour,
                    used_fraction: 0.27,
                    reset_in_seconds: Some(14_460),
                    reset_at_unix: Some(now_unix + 14_460),
                },
                QuotaBucket {
                    key: "gemini-weekly".to_string(),
                    label: "G wk".to_string(),
                    window: QuotaWindow::Weekly,
                    used_fraction: 0.11,
                    reset_in_seconds: Some(430_200),
                    reset_at_unix: Some(now_unix + 430_200),
                },
                QuotaBucket {
                    key: "3p-5h".to_string(),
                    label: "3P 5h".to_string(),
                    window: QuotaWindow::FiveHour,
                    used_fraction: 0.06,
                    reset_in_seconds: Some(16_860),
                    reset_at_unix: Some(now_unix + 16_860),
                },
                QuotaBucket {
                    key: "3p-weekly".to_string(),
                    label: "3P wk".to_string(),
                    window: QuotaWindow::Weekly,
                    used_fraction: 0.03,
                    reset_in_seconds: Some(603_600),
                    reset_at_unix: Some(now_unix + 603_600),
                },
            ],
            cost_usd: None,
            session_duration_ms: None,
            session_start_unix: None,
            agent_state: Some("thinking".to_string()),
            cycle_mode: Some("auto".to_string()),
            sandbox_enabled: Some(true),
            terminal_width: None,
            version: Some("1.5.20".to_string()),
            transcript_path: None,
        },
        CliKind::Claude => SessionSnapshot {
            cli: Some(CliKind::Claude),
            model: Some(ModelInfo {
                id: Some("claude-opus-4-6".to_string()),
                display_name: Some("Claude Opus 4.6".to_string()),
                effort: Some("high".to_string()),
            }),
            workspace: ws_paths,
            context: Some(ContextWindow {
                size: 200_000,
                used_percentage: Some(54.0),
                total_input_tokens: 132_000,
                total_output_tokens: 14_200,
                current_input_tokens: 68_000,
                cache_read_tokens: 38_000,
                cache_creation_tokens: 2_000,
                active_tokens_override: None,
                exceeds_200k_tokens: false,
            }),
            quotas: vec![
                QuotaBucket {
                    key: "five_hour".to_string(),
                    label: "5h".to_string(),
                    window: QuotaWindow::FiveHour,
                    used_fraction: 0.58,
                    reset_in_seconds: Some(14_400),
                    reset_at_unix: Some(now_unix + 14_400),
                },
                QuotaBucket {
                    key: "seven_day".to_string(),
                    label: "wk".to_string(),
                    window: QuotaWindow::Weekly,
                    used_fraction: 0.24,
                    reset_in_seconds: Some(432_000),
                    reset_at_unix: Some(now_unix + 432_000),
                },
            ],
            cost_usd: Some(1.42),
            session_duration_ms: Some(14 * 60 * 1000),
            session_start_unix: None,
            agent_state: None,
            cycle_mode: None,
            sandbox_enabled: None,
            terminal_width: None,
            version: Some("2.1.33".to_string()),
            transcript_path: None,
        },
        CliKind::Gemini => SessionSnapshot {
            cli: Some(CliKind::Gemini),
            model: Some(ModelInfo {
                id: Some("gemini-2.5-pro".to_string()),
                display_name: Some("Gemini 2.5 Pro".to_string()),
                effort: Some("medium".to_string()),
            }),
            workspace: ws_paths,
            context: Some(ContextWindow {
                size: 1_000_000,
                used_percentage: Some(28.0),
                total_input_tokens: 295_000,
                total_output_tokens: 16_500,
                current_input_tokens: 260_000,
                cache_read_tokens: 20_000,
                cache_creation_tokens: 0,
                active_tokens_override: None,
                exceeds_200k_tokens: false,
            }),
            quotas: Vec::new(),
            cost_usd: None,
            session_duration_ms: Some(18 * 60 * 1000),
            session_start_unix: None,
            agent_state: None,
            cycle_mode: None,
            sandbox_enabled: None,
            terminal_width: None,
            version: Some("0.19.0".to_string()),
            transcript_path: None,
        },
        CliKind::Codex => SessionSnapshot {
            cli: Some(CliKind::Codex),
            model: Some(ModelInfo {
                id: Some("gpt-5.3-codex".to_string()),
                display_name: Some("gpt-5.3-codex".to_string()),
                effort: Some("high".to_string()),
            }),
            workspace: ws_paths,
            context: Some(ContextWindow {
                size: 256_000,
                used_percentage: Some(41.0),
                total_input_tokens: 105_000,
                total_output_tokens: 9_800,
                current_input_tokens: 105_000,
                cache_read_tokens: 42_000,
                cache_creation_tokens: 0,
                active_tokens_override: Some(105_000),
                exceeds_200k_tokens: false,
            }),
            quotas: vec![
                QuotaBucket {
                    key: "primary".to_string(),
                    label: "5h".to_string(),
                    window: QuotaWindow::FiveHour,
                    used_fraction: 0.34,
                    reset_in_seconds: Some(12_600),
                    reset_at_unix: Some(now_unix + 12_600),
                },
                QuotaBucket {
                    key: "secondary".to_string(),
                    label: "wk".to_string(),
                    window: QuotaWindow::Weekly,
                    used_fraction: 0.19,
                    reset_in_seconds: Some(345_600),
                    reset_at_unix: Some(now_unix + 345_600),
                },
            ],
            cost_usd: None,
            session_duration_ms: Some(22 * 60 * 1000),
            session_start_unix: None,
            agent_state: None,
            cycle_mode: Some("on-request".to_string()),
            sandbox_enabled: Some(true),
            terminal_width: None,
            version: Some("0.172.0".to_string()),
            transcript_path: None,
        },
        CliKind::Cursor => SessionSnapshot {
            cli: Some(cli),
            model: Some(ModelInfo {
                id: Some("composer-2".to_string()),
                display_name: Some("Composer 2".to_string()),
                effort: Some("Thinking".to_string()),
            }),
            workspace: ws_paths,
            context: Some(ContextWindow {
                size: 200_000,
                used_percentage: Some(34.5),
                active_tokens_override: Some(69_000),
                ..ContextWindow::default()
            }),
            cycle_mode: Some("auto-run".to_string()),
            version: Some("2026.12.02-8b70b6c".to_string()),
            ..SessionSnapshot::default()
        },
    };

    (snapshot, workspace)
}

pub fn render_preview_for_cli(
    cli: CliKind,
    config: &Config,
    env: &dyn RuntimeEnv,
    width: Option<u16>,
    now_unix: i64,
) -> (String, Option<String>) {
    let (mut snapshot, workspace) = sample_snapshot(cli, now_unix);
    snapshot.terminal_width = width;
    let (effective, warning) = match config.resolve_for_cli(Some(cli)) {
        Ok(cfg) => (cfg, None),
        Err(msg) => (config.clone(), Some(msg)),
    };
    let rendered = render_snapshot(&snapshot, &workspace, &effective, env, now_unix);
    (rendered, warning)
}
