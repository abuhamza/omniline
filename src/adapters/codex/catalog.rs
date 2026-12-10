use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use serde_json::Value;

use crate::adapters::{get_str, get_u64, get_u64_any};
use crate::env::RuntimeEnv;
use crate::model::ModelInfo;

use super::codex_home_dir;

const MAX_CODEX_CONFIG_BYTES: u64 = 256 * 1024;
const MAX_MODELS_CACHE_BYTES: u64 = 16 * 1024 * 1024;
/// Matches `codex-rs/protocol/src/openai_models.rs::default_effective_context_window_percent`.
const DEFAULT_EFFECTIVE_CONTEXT_WINDOW_PERCENT: u64 = 95;

#[derive(Clone, PartialEq, Eq)]
struct FileStamp {
    path: PathBuf,
    modified: Option<SystemTime>,
    len: u64,
}

impl FileStamp {
    fn probe(path: &Path, max_bytes: u64) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > max_bytes {
            return None;
        }
        Some(Self {
            path: path.to_path_buf(),
            modified: meta.modified().ok(),
            len: meta.len(),
        })
    }
}

#[derive(Default, Clone)]
pub(crate) struct CodexModelCatalog {
    windows: HashMap<String, u64>,
    fallback_window: Option<u64>,
}

impl CodexModelCatalog {
    fn with_configured_window(configured_window: Option<u64>) -> Self {
        let fallback_window = configured_window
            .map(|cfg| usable_window(cfg, DEFAULT_EFFECTIVE_CONTEXT_WINDOW_PERCENT))
            .filter(|&w| w > 0);
        Self {
            windows: HashMap::new(),
            fallback_window,
        }
    }

    pub(crate) fn context_window_for(&self, model: Option<&ModelInfo>) -> Option<u64> {
        if let Some(info) = model {
            if let Some(id) = info.id.as_deref().map(str::trim).filter(|s| !s.is_empty())
                && let Some(&size) = self.windows.get(&id.to_ascii_lowercase())
            {
                return Some(size);
            }
            if let Some(name) = info
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                && let Some(&size) = self.windows.get(&name.to_ascii_lowercase())
            {
                return Some(size);
            }
        }
        self.fallback_window
    }
}

#[derive(Default)]
pub(crate) struct CodexCatalogCache {
    config_stamp: Option<FileStamp>,
    configured_window: Option<u64>,
    custom_catalog_path: Option<PathBuf>,
    catalog_stamp: Option<FileStamp>,
    catalog: Arc<CodexModelCatalog>,
}

impl CodexCatalogCache {
    pub(crate) fn get_or_reload(&mut self, env: &dyn RuntimeEnv) -> Arc<CodexModelCatalog> {
        let Some(codex_home) = codex_home_dir(env) else {
            return Arc::default();
        };

        let config_path = codex_home.join("config.toml");
        let new_config_stamp = FileStamp::probe(&config_path, MAX_CODEX_CONFIG_BYTES);
        let config_changed = new_config_stamp != self.config_stamp;
        if config_changed {
            self.config_stamp = new_config_stamp;
            if self.config_stamp.is_some() {
                let (configured_window, custom_catalog_path) =
                    read_codex_config_hints(&config_path, &codex_home, env);
                self.configured_window = configured_window;
                self.custom_catalog_path = custom_catalog_path;
            } else {
                self.configured_window = None;
                self.custom_catalog_path = None;
            }
        }

        let catalog_path = self
            .custom_catalog_path
            .clone()
            .unwrap_or_else(|| codex_home.join("models_cache.json"));
        let new_catalog_stamp = FileStamp::probe(&catalog_path, MAX_MODELS_CACHE_BYTES);
        if !config_changed && new_catalog_stamp == self.catalog_stamp {
            return Arc::clone(&self.catalog);
        }

        self.catalog_stamp = new_catalog_stamp;
        let parsed = if self.catalog_stamp.is_some() {
            load_catalog_file(&catalog_path, self.configured_window)
        } else {
            CodexModelCatalog::with_configured_window(self.configured_window)
        };
        self.catalog = Arc::new(parsed);
        Arc::clone(&self.catalog)
    }
}

/// Mirrors `codex-rs/protocol/src/openai_models.rs::ModelInfo::usable_context_window`:
/// `config.model_context_window` overrides `model.context_window` (clamped only against
/// `model.max_context_window` in `codex-rs/models-manager`), and the resolved window is
/// then scaled by `effective_context_window_percent / 100` (default 95).
fn usable_window(resolved: u64, effective_pct: u64) -> u64 {
    resolved.saturating_mul(effective_pct.clamp(1, 100)) / 100
}

fn read_bounded(path: &Path, max_bytes: u64) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > max_bytes {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(max_bytes + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max_bytes).then_some(bytes)
}

fn read_codex_config_hints(
    path: &Path,
    codex_home: &Path,
    env: &dyn RuntimeEnv,
) -> (Option<u64>, Option<PathBuf>) {
    let Some(bytes) = read_bounded(path, MAX_CODEX_CONFIG_BYTES) else {
        return (None, None);
    };
    let Ok(raw) = std::str::from_utf8(&bytes) else {
        return (None, None);
    };
    let Ok(table) = toml::from_str::<toml::Table>(raw) else {
        return (None, None);
    };
    let configured_window = table
        .get("model_context_window")
        .and_then(toml::Value::as_integer)
        .and_then(|n| u64::try_from(n).ok())
        .filter(|&n| n > 0);
    let custom_catalog_path = table
        .get("model_catalog_json")
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|raw_path| resolve_catalog_path(raw_path, codex_home, env));
    (configured_window, custom_catalog_path)
}

fn resolve_catalog_path(raw: &str, codex_home: &Path, env: &dyn RuntimeEnv) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\"))
        && let Some(home) = env.home_dir()
    {
        return home.join(rest);
    }
    let path = PathBuf::from(raw);
    if path.is_relative() {
        codex_home.join(path)
    } else {
        path
    }
}

fn load_catalog_file(path: &Path, configured_window: Option<u64>) -> CodexModelCatalog {
    let mut catalog = CodexModelCatalog::with_configured_window(configured_window);
    let Some(bytes) = read_bounded(path, MAX_MODELS_CACHE_BYTES) else {
        return catalog;
    };
    let Ok(val) = serde_json::from_slice::<Value>(&bytes) else {
        return catalog;
    };
    let Some(models) = val.get("models").and_then(Value::as_array) else {
        return catalog;
    };

    for entry in models {
        let Some(m) = entry.as_object() else {
            continue;
        };
        let context_window = get_u64(m, "context_window").filter(|&w| w > 0);
        let max_context_window = get_u64(m, "max_context_window").filter(|&w| w > 0);
        let effective_pct = get_u64_any(
            m,
            &[
                "effective_context_window_percent",
                "effectiveContextWindowPercent",
            ],
        )
        .unwrap_or(DEFAULT_EFFECTIVE_CONTEXT_WINDOW_PERCENT);
        let Some(resolved) = (match configured_window {
            Some(cfg) => Some(max_context_window.map_or(cfg, |max| cfg.min(max))),
            None => context_window.or(max_context_window),
        }) else {
            continue;
        };
        let effective = usable_window(resolved, effective_pct);
        if effective == 0 {
            continue;
        }
        if let Some(slug) = get_str(m, "slug") {
            catalog.windows.insert(slug.to_ascii_lowercase(), effective);
        }
        if let Some(display_name) = get_str(m, "display_name") {
            catalog
                .windows
                .entry(display_name.to_ascii_lowercase())
                .or_insert(effective);
        }
    }

    catalog
}
