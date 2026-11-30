pub mod custom;
pub mod git;
pub mod transcript;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::cache::TtlCache;
use crate::config::Config;
use crate::enrich::custom::collect_custom_outputs;
use crate::enrich::git::{GitInfo, query_git_info};
use crate::enrich::transcript::read_transcript_start_unix;
use crate::env::RuntimeEnv;
use crate::model::SessionSnapshot;

#[derive(Debug, Clone, Default)]
pub struct WorkspaceInfo {
    pub cwd: Option<PathBuf>,
    pub home_dir: Option<PathBuf>,
    pub git: Option<GitInfo>,
    pub transcript_start_unix: Option<i64>,
    pub custom_outputs: BTreeMap<String, String>,
}

pub fn enrich_workspace(
    snapshot: &SessionSnapshot,
    config: &Config,
    env: &dyn RuntimeEnv,
    now_unix: i64,
) -> WorkspaceInfo {
    let raw_cwd = snapshot
        .workspace
        .cwd
        .as_deref()
        .map(PathBuf::from)
        .or_else(|| env.current_dir());

    let cwd = raw_cwd.map(|p| {
        if p.is_relative()
            && let Some(base) = env.current_dir()
        {
            base.join(p)
        } else {
            p
        }
    });

    let home_dir = env.home_dir();

    let needs_git = config.lines.iter().flatten().any(|w| match w.as_str() {
        "git_branch" => !config.widgets.git_branch.disabled,
        "git_diff" => !config.widgets.git_diff.disabled,
        "repo" => !config.widgets.repo.disabled,
        "worktree" => !config.widgets.worktree.disabled,
        _ => false,
    });

    let git = if needs_git && let Some(dir) = cwd.as_deref() {
        let cache = TtlCache::new(env.cache_dir());
        query_git_info(dir, &cache, config.git_cache_ttl_seconds, now_unix)
    } else {
        None
    };

    let needs_session_clock = !config.widgets.session_clock.disabled
        && config.lines.iter().flatten().any(|w| w == "session_clock")
        && snapshot.session_duration_ms.is_none()
        && snapshot.session_start_unix.is_none();

    let transcript_start_unix =
        if needs_session_clock && let Some(path) = snapshot.transcript_path.as_deref() {
            read_transcript_start_unix(Path::new(path))
        } else {
            None
        };

    let custom_outputs = collect_custom_outputs(cwd.as_deref(), config, env, now_unix);

    WorkspaceInfo {
        cwd,
        home_dir,
        git,
        transcript_start_unix,
        custom_outputs,
    }
}
