use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::Scope;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use crate::adapters::codex::{
    LocalCodexSession, load_statusline_session, parse_statusline_snapshot,
};
use crate::adapters::get_str;
use crate::config::Config;
use crate::enrich::{WorkspaceInfo, enrich_workspace};
use crate::env::RuntimeEnv;
use crate::model::{SessionSnapshot, WorkspacePaths};
use crate::render::render_snapshot;
use crate::theme::ColorDepth;
use crate::time_util::system_time_to_unix;

use super::load_codex_config;

const REFRESH_INTERVAL: Duration = Duration::from_secs(1);
const STALE_AFTER: Duration = Duration::from_secs(5);
const EXPIRE_AFTER: Duration = Duration::from_secs(30);
const MAX_CACHED_VIEWS: usize = 32;

#[derive(Clone, PartialEq, Eq, Hash)]
struct ViewKey {
    thread_id: Option<String>,
    cwd: Option<String>,
}

struct CachedView {
    local: LocalCodexSession,
    workspace: WorkspaceInfo,
    updated: Instant,
}

enum Update {
    Config(Box<Config>, Vec<u8>),
    View(ViewKey, Box<CachedView>),
}

pub(super) struct Background {
    jobs: SyncSender<ViewKey>,
    updates: Receiver<Update>,
    config: Config,
    pending: HashSet<ViewKey>,
    cache: HashMap<ViewKey, Box<CachedView>>,
    base_dir: Option<PathBuf>,
    home_dir: Option<PathBuf>,
}

impl Background {
    pub(super) fn start<'scope, 'env>(
        scope: &'scope Scope<'scope, 'env>,
        config_path: Option<&'env Path>,
        env: &'env dyn RuntimeEnv,
    ) -> Self {
        let (jobs, requests) = mpsc::sync_channel(1);
        let (sender, updates) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("codex-statusline".into())
            .spawn_scoped(scope, move || refresh(requests, sender, config_path, env));
        Self {
            jobs,
            updates,
            config: Config {
                color_depth: ColorDepth::None,
                ..Config::default()
            },
            pending: HashSet::new(),
            cache: HashMap::new(),
            base_dir: env.current_dir(),
            home_dir: env.home_dir(),
        }
    }

    pub(super) fn render(
        &mut self,
        state: &Map<String, Value>,
        stderr: &mut impl Write,
        env: &dyn RuntimeEnv,
    ) -> String {
        self.collect_updates(stderr);
        let thread = state.get("thread").and_then(Value::as_object);
        let key = ViewKey {
            thread_id: thread.and_then(|thread| get_str(thread, "id")),
            cwd: thread
                .and_then(|thread| thread.get("workspace"))
                .and_then(Value::as_object)
                .and_then(|workspace| get_str(workspace, "cwd")),
        };
        let cached = self.cache.get(&key);
        if cached.is_none_or(|entry| entry.updated.elapsed() >= REFRESH_INTERVAL)
            && !self.pending.contains(&key)
            && self.jobs.try_send(key.clone()).is_ok()
        {
            self.pending.insert(key.clone());
        }
        let cached = cached.filter(|entry| entry.updated.elapsed() < EXPIRE_AFTER);
        let empty_session = LocalCodexSession::default();
        let snapshot =
            parse_statusline_snapshot(state, cached.map_or(&empty_session, |v| &v.local));
        let fallback = WorkspaceInfo {
            cwd: key.cwd.as_deref().map_or_else(
                || self.base_dir.clone(),
                |cwd| {
                    Some(
                        self.base_dir
                            .as_deref()
                            .unwrap_or_else(|| Path::new(""))
                            .join(cwd),
                    )
                },
            ),
            home_dir: self.home_dir.clone(),
            ..WorkspaceInfo::default()
        };
        let workspace = cached.map_or(&fallback, |v| &v.workspace);
        let now_unix = system_time_to_unix(env.now());
        let mut footer = render_snapshot(&snapshot, workspace, &self.config, env, now_unix);
        if cached.is_some_and(|entry| entry.updated.elapsed() >= STALE_AFTER)
            && (workspace.git.is_some() || !workspace.custom_outputs.is_empty())
        {
            footer.push_str(" · cached");
        }
        footer
    }

    fn collect_updates(&mut self, stderr: &mut impl Write) {
        for update in self.updates.try_iter() {
            match update {
                Update::Config(config, diagnostics) => {
                    self.config = *config;
                    self.cache.clear();
                    let _ = stderr.write_all(&diagnostics);
                }
                Update::View(key, view) => {
                    self.pending.remove(&key);
                    if self.cache.len() == MAX_CACHED_VIEWS
                        && !self.cache.contains_key(&key)
                        && let Some(oldest) = self.cache.iter().min_by_key(|(_, view)| view.updated)
                    {
                        let oldest = oldest.0.clone();
                        self.cache.remove(&oldest);
                    }
                    self.cache.insert(key, view);
                }
            }
        }
    }
}

fn refresh(
    requests: Receiver<ViewKey>,
    updates: mpsc::Sender<Update>,
    config_path: Option<&Path>,
    env: &dyn RuntimeEnv,
) {
    let mut previous_config = None;
    for key in requests {
        let mut diagnostics = Vec::new();
        let config = load_codex_config(config_path, &mut diagnostics, env, true);
        let fingerprint = (serde_json::to_value(&config).ok(), diagnostics.clone());
        if previous_config.as_ref() != Some(&fingerprint) {
            previous_config = Some(fingerprint);
            if updates
                .send(Update::Config(Box::new(config.clone()), diagnostics))
                .is_err()
            {
                break;
            }
        }
        let local = load_statusline_session(key.thread_id.as_deref(), env);
        let snapshot = SessionSnapshot {
            workspace: WorkspacePaths {
                cwd: key.cwd.clone().or_else(|| local.cwd.clone()),
                project_dir: None,
            },
            ..SessionSnapshot::default()
        };
        let workspace = enrich_workspace(&snapshot, &config, env, system_time_to_unix(env.now()));
        let view = CachedView {
            local,
            workspace,
            updated: Instant::now(),
        };
        if updates.send(Update::View(key, Box::new(view))).is_err() {
            break;
        }
    }
}
