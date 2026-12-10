use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::Scope;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use unicode_width::UnicodeWidthStr;

use crate::adapters::codex::{
    CodexCatalogCache, CodexModelCatalog, LocalCodexSession, load_statusline_session,
    parse_statusline_snapshot,
};
use crate::adapters::get_str;
use crate::config::Config;
use crate::enrich::{Cancellation, WorkspaceInfo, enrich_workspace_cancellable};
use crate::env::RuntimeEnv;
use crate::model::{SessionSnapshot, WorkspacePaths};
use crate::render::statusline_width;
use crate::time_util::system_time_to_unix;
use crate::widgets::{ColorToken, StyledSpan};

use super::{footer, load_codex_config};

const REFRESH_INTERVAL: Duration = Duration::from_secs(1);
const STALE_AFTER: Duration = Duration::from_secs(5);
const EXPIRE_AFTER: Duration = Duration::from_secs(30);
const MAX_CACHED_VIEWS: usize = 32;

#[derive(Clone, PartialEq, Eq, Hash)]
struct ViewKey {
    thread_id: Option<String>,
    cwd: Option<String>,
}

struct Cached<T> {
    value: T,
    updated: Instant,
}

impl<T> Cached<T> {
    fn new(value: T) -> Self {
        Self {
            value,
            updated: Instant::now(),
        }
    }

    fn available(&self) -> bool {
        self.updated.elapsed() < EXPIRE_AFTER
    }
}

struct CachedView {
    local: Cached<LocalCodexSession>,
    workspace: Option<Cached<WorkspaceInfo>>,
}

struct SeenView {
    started_unix: i64,
    last_seen_seq: u64,
}

enum Update {
    Config(Box<Config>, Arc<CodexModelCatalog>, Vec<u8>),
    Session(
        ViewKey,
        Box<Cached<LocalCodexSession>>,
        Arc<CodexModelCatalog>,
    ),
    Workspace(ViewKey, Box<Cached<WorkspaceInfo>>),
}

pub(super) struct Background {
    jobs: SyncSender<ViewKey>,
    updates: Receiver<Update>,
    config: Option<Config>,
    catalog: Arc<CodexModelCatalog>,
    pending: HashSet<ViewKey>,
    cache: HashMap<ViewKey, Box<CachedView>>,
    first_seen: HashMap<ViewKey, SeenView>,
    seen_seq: u64,
    base_dir: Option<PathBuf>,
    home_dir: Option<PathBuf>,
}

impl Background {
    pub(super) fn start<'scope, 'env>(
        scope: &'scope Scope<'scope, 'env>,
        config_path: Option<&'env Path>,
        env: &'env dyn RuntimeEnv,
        cancellation: &'env Cancellation,
    ) -> Self {
        let (jobs, requests) = mpsc::sync_channel(1);
        let (sender, updates) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("codex-statusline".into())
            .spawn_scoped(scope, move || {
                refresh(requests, sender, config_path, env, cancellation)
            });
        Self {
            jobs,
            updates,
            config: None,
            catalog: Arc::default(),
            pending: HashSet::new(),
            cache: HashMap::new(),
            first_seen: HashMap::new(),
            seen_seq: 0,
            base_dir: env.current_dir(),
            home_dir: env.home_dir(),
        }
    }

    pub(super) fn render(
        &mut self,
        state: &Map<String, Value>,
        stderr: &mut impl Write,
        env: &dyn RuntimeEnv,
    ) -> Vec<StyledSpan> {
        self.collect_updates(stderr);
        let thread = state.get("thread").and_then(Value::as_object);
        let key = ViewKey {
            thread_id: thread.and_then(|thread| get_str(thread, "id")),
            cwd: thread
                .and_then(|thread| thread.get("workspace"))
                .and_then(Value::as_object)
                .and_then(|workspace| get_str(workspace, "cwd")),
        };
        let now_unix = system_time_to_unix(env.now());
        let view_start_unix = self.resolve_view_start_unix(&key, now_unix);
        let cached = self.cache.get(&key);
        if cached
            .and_then(|entry| entry.workspace.as_ref())
            .is_none_or(|workspace| workspace.updated.elapsed() >= REFRESH_INTERVAL)
            && !self.pending.contains(&key)
            && self.jobs.try_send(key.clone()).is_ok()
        {
            self.pending.insert(key.clone());
        }
        let Some(config) = &self.config else {
            return vec![StyledSpan::colored(
                "loading status line",
                ColorToken::Default,
            )];
        };
        let local = cached
            .map(|entry| &entry.local)
            .filter(|local| local.available());
        let empty_session = LocalCodexSession::default();
        let snapshot = parse_statusline_snapshot(
            state,
            local.map_or(&empty_session, |local| &local.value),
            Some(&self.catalog),
            Some(view_start_unix),
        );
        let fallback = WorkspaceInfo {
            cwd: snapshot.workspace.cwd.as_deref().map_or_else(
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
        let cached_workspace = cached
            .and_then(|entry| entry.workspace.as_ref())
            .filter(|workspace| workspace.available() && workspace.value.cwd == fallback.cwd);
        let workspace = cached_workspace.map_or(&fallback, |workspace| &workspace.value);
        let mut spans = footer::render(&snapshot, workspace, config, env, now_unix);
        if cached_workspace.is_some_and(|entry| entry.updated.elapsed() >= STALE_AFTER)
            && (workspace.git.is_some() || !workspace.custom_outputs.is_empty())
        {
            let marker = " · cached";
            let start = spans
                .iter()
                .rposition(|span| span.text == "\n")
                .map_or(0, |i| i + 1);
            let last_line: String = spans[start..]
                .iter()
                .map(|span| span.text.as_str())
                .collect();
            if statusline_width(&snapshot, env)
                .is_none_or(|width| last_line.width() + marker.width() <= width)
            {
                spans.push(StyledSpan::colored(marker, ColorToken::Default));
            } else {
                spans = footer::render(&snapshot, &fallback, config, env, now_unix);
            }
        }
        spans
    }

    fn resolve_view_start_unix(&mut self, key: &ViewKey, now_unix: i64) -> i64 {
        self.seen_seq = self.seen_seq.saturating_add(1);
        let seq = self.seen_seq;
        if let Some(seen) = self.first_seen.get_mut(key) {
            seen.last_seen_seq = seq;
            return seen.started_unix;
        }
        if key.thread_id.is_some() {
            let anon = ViewKey {
                thread_id: None,
                cwd: key.cwd.clone(),
            };
            if let Some(seen) = self.first_seen.remove(&anon) {
                self.first_seen.insert(
                    key.clone(),
                    SeenView {
                        started_unix: seen.started_unix,
                        last_seen_seq: seq,
                    },
                );
                return seen.started_unix;
            }
        }
        if self.first_seen.len() >= MAX_CACHED_VIEWS
            && let Some(lru_key) = self
                .first_seen
                .iter()
                .min_by_key(|(_, seen)| seen.last_seen_seq)
                .map(|(k, _)| k.clone())
        {
            self.first_seen.remove(&lru_key);
        }
        self.first_seen.insert(
            key.clone(),
            SeenView {
                started_unix: now_unix,
                last_seen_seq: seq,
            },
        );
        now_unix
    }

    fn collect_updates(&mut self, stderr: &mut impl Write) {
        for update in self.updates.try_iter() {
            match update {
                Update::Config(config, catalog, diagnostics) => {
                    self.config = Some(*config);
                    self.catalog = catalog;
                    // The single worker publishes config changes before results from that config.
                    self.cache.clear();
                    let _ = stderr.write_all(&diagnostics);
                }
                Update::Session(key, local, catalog) => {
                    self.catalog = catalog;
                    if self.cache.len() == MAX_CACHED_VIEWS
                        && !self.cache.contains_key(&key)
                        && let Some(oldest) =
                            self.cache.iter().min_by_key(|(_, view)| view.local.updated)
                    {
                        let oldest = oldest.0.clone();
                        self.cache.remove(&oldest);
                    }
                    if let Some(view) = self.cache.get_mut(&key) {
                        view.local = *local;
                    } else {
                        self.cache.insert(
                            key,
                            Box::new(CachedView {
                                local: *local,
                                workspace: None,
                            }),
                        );
                    }
                }
                Update::Workspace(key, workspace) => {
                    self.pending.remove(&key);
                    if let Some(view) = self.cache.get_mut(&key) {
                        view.workspace = Some(*workspace);
                    }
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
    cancellation: &Cancellation,
) {
    let mut previous_config = None;
    let mut catalog_cache = CodexCatalogCache::default();
    for key in requests {
        if cancellation.is_cancelled() {
            break;
        }
        let catalog = catalog_cache.get_or_reload(env);
        let Some(config) =
            refresh_config(config_path, env, &catalog, &updates, &mut previous_config)
        else {
            break;
        };
        let local = load_statusline_session(key.thread_id.as_deref(), env);
        let snapshot = SessionSnapshot {
            workspace: WorkspacePaths {
                cwd: key.cwd.clone().or_else(|| local.cwd.clone()),
                project_dir: None,
            },
            ..SessionSnapshot::default()
        };
        // A slow workspace probe should not delay telemetry already available from the rollout.
        if updates
            .send(Update::Session(
                key.clone(),
                Box::new(Cached::new(local)),
                catalog,
            ))
            .is_err()
        {
            break;
        }
        let workspace = enrich_workspace_cancellable(
            &snapshot,
            &config,
            env,
            system_time_to_unix(env.now()),
            cancellation,
        );
        if updates
            .send(Update::Workspace(key, Box::new(Cached::new(workspace))))
            .is_err()
        {
            break;
        }
    }
}

type ConfigFingerprint = (Option<Value>, Vec<u8>);

fn refresh_config(
    config_path: Option<&Path>,
    env: &dyn RuntimeEnv,
    catalog: &Arc<CodexModelCatalog>,
    updates: &mpsc::Sender<Update>,
    previous_config: &mut Option<ConfigFingerprint>,
) -> Option<Config> {
    let mut diagnostics = Vec::new();
    let config = load_codex_config(config_path, &mut diagnostics, env);
    let fingerprint = (serde_json::to_value(&config).ok(), diagnostics.clone());
    if previous_config.as_ref() != Some(&fingerprint) {
        *previous_config = Some(fingerprint);
        updates
            .send(Update::Config(
                Box::new(config.clone()),
                Arc::clone(catalog),
                diagnostics,
            ))
            .ok()?;
    }
    Some(config)
}
