use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::env::RuntimeEnv;
use crate::model::CliKind;
use crate::theme::{ColorDepth, ThemeName};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutStyle {
    #[default]
    Plain,
    Powerline,
    Pills,
}

impl LayoutStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Powerline => "powerline",
            Self::Pills => "pills",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: ThemeName,
    pub style: LayoutStyle,
    pub color_depth: ColorDepth,
    pub nerd_fonts: bool,
    pub separator: String,
    pub git_cache_ttl_seconds: u64,
    pub lines: Vec<Vec<String>>,
    pub widgets: WidgetsConfig,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom: BTreeMap<String, CustomWidgetConfig>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overrides: BTreeMap<String, toml::Table>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomWidgetConfig {
    pub command: String,
    pub when: Option<String>,
    pub ttl_seconds: u64,
    pub timeout_ms: u64,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub color: Option<String>,
    pub priority: u8,
    pub disabled: bool,
}

impl Default for CustomWidgetConfig {
    fn default() -> Self {
        Self {
            command: String::new(),
            when: None,
            ttl_seconds: 30,
            timeout_ms: 500,
            prefix: None,
            suffix: None,
            color: None,
            priority: 45,
            disabled: false,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemeName::Ansi,
            style: LayoutStyle::Plain,
            color_depth: ColorDepth::Auto,
            nerd_fonts: false,
            separator: " | ".to_string(),
            git_cache_ttl_seconds: 5,
            lines: vec![
                vec![
                    "model".to_string(),
                    "mode".to_string(),
                    "agent_state".to_string(),
                    "git_branch".to_string(),
                    "git_diff".to_string(),
                    "tokens".to_string(),
                ],
                vec![
                    "quota".to_string(),
                    "cost".to_string(),
                    "session_clock".to_string(),
                    "context_bar".to_string(),
                ],
                vec!["repo".to_string()],
            ],
            widgets: WidgetsConfig::default(),
            custom: BTreeMap::new(),
            overrides: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn resolve_for_cli(&self, cli: Option<CliKind>) -> Result<Self, String> {
        let Some(kind) = cli else {
            return Ok(self.clone());
        };
        let key = kind.to_string();
        let Some(overlay) = self.overrides.get(&key) else {
            return Ok(self.clone());
        };

        let mut base_val = toml::Value::try_from(self)
            .map_err(|err| format!("failed to serialize base config: {err}"))?;
        if let Some(base_table) = base_val.as_table_mut() {
            let mut sanitized = overlay.clone();
            sanitized.remove("overrides");
            merge_toml_tables(base_table, &sanitized);
        }
        base_val
            .try_into()
            .map_err(|err| format!("invalid [overrides.{key}] configuration: {err}"))
    }
}

fn merge_toml_tables(base: &mut toml::Table, overlay: &toml::Table) {
    for (k, v) in overlay {
        match (base.get_mut(k), v) {
            (Some(toml::Value::Table(base_sub)), toml::Value::Table(overlay_sub)) => {
                merge_toml_tables(base_sub, overlay_sub);
            }
            _ => {
                base.insert(k.clone(), v.clone());
            }
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetsConfig {
    pub model: ModelWidgetConfig,
    pub context_bar: ContextBarWidgetConfig,
    pub tokens: TokensWidgetConfig,
    pub quota: QuotaWidgetConfig,
    pub cost: CostWidgetConfig,
    pub session_clock: SessionClockWidgetConfig,
    pub cli: CliWidgetConfig,
    pub git_branch: GitBranchWidgetConfig,
    pub git_diff: GitDiffWidgetConfig,
    pub repo: RepoWidgetConfig,
    pub worktree: WorktreeWidgetConfig,
    pub cwd: CwdWidgetConfig,
    pub agent_state: AgentStateWidgetConfig,
    pub mode: ModeWidgetConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CostWidgetConfig {
    pub disabled: bool,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionClockWidgetConfig {
    pub disabled: bool,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CliWidgetConfig {
    pub disabled: bool,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GitBranchWidgetConfig {
    pub disabled: bool,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GitDiffWidgetConfig {
    pub disabled: bool,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoWidgetConfig {
    pub disabled: bool,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WorktreeWidgetConfig {
    pub disabled: bool,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CwdWidgetConfig {
    pub disabled: bool,
    pub fish_style: bool,
    pub color: Option<String>,
}

impl Default for CwdWidgetConfig {
    fn default() -> Self {
        Self {
            disabled: false,
            fish_style: true,
            color: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct QuotaWidgetConfig {
    pub disabled: bool,
    pub warn_threshold: f64,
    pub resets_soon_seconds: u64,
    pub pacing_enabled: bool,
    pub pacing_ratio_threshold: f64,
    pub pacing_min_used: f64,
    pub pacing_margin: f64,
    pub pace_label: String,
    pub color: Option<String>,
}

impl Default for QuotaWidgetConfig {
    fn default() -> Self {
        Self {
            disabled: false,
            warn_threshold: 90.0,
            resets_soon_seconds: 1800,
            pacing_enabled: true,
            pacing_ratio_threshold: 1.25,
            pacing_min_used: 15.0,
            pacing_margin: 10.0,
            pace_label: "▲pace".to_string(),
            color: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelWidgetConfig {
    pub disabled: bool,
    pub show_effort: bool,
    pub color: Option<String>,
}

impl Default for ModelWidgetConfig {
    fn default() -> Self {
        Self {
            disabled: false,
            show_effort: true,
            color: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ContextBarWidgetConfig {
    pub disabled: bool,
    pub width: usize,
    pub warn_threshold: f64,
    pub compact_label: String,
    pub color: Option<String>,
}

impl Default for ContextBarWidgetConfig {
    fn default() -> Self {
        Self {
            disabled: false,
            width: 16,
            warn_threshold: 80.0,
            compact_label: "⚠ compact".to_string(),
            color: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TokensWidgetConfig {
    pub disabled: bool,
    pub show_cache: bool,
    pub color: Option<String>,
}

impl Default for TokensWidgetConfig {
    fn default() -> Self {
        Self {
            disabled: false,
            show_cache: true,
            color: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentStateWidgetConfig {
    pub disabled: bool,
    pub hide_when_idle: bool,
    pub color: Option<String>,
}

impl Default for AgentStateWidgetConfig {
    fn default() -> Self {
        Self {
            disabled: false,
            hide_when_idle: true,
            color: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ModeWidgetConfig {
    pub disabled: bool,
    pub show_sandbox: bool,
    pub color: Option<String>,
}

impl Default for ModeWidgetConfig {
    fn default() -> Self {
        Self {
            disabled: false,
            show_sandbox: true,
            color: None,
        }
    }
}

pub fn load_config(explicit_path: Option<&Path>, env: &dyn RuntimeEnv) -> Result<Config, String> {
    let path = match explicit_path {
        Some(p) => p.to_path_buf(),
        None => match env.config_dir() {
            Some(dir) => {
                let candidate = dir.join("config.toml");
                if !candidate.exists() {
                    return Ok(Config::default());
                }
                candidate
            }
            None => return Ok(Config::default()),
        },
    };

    let raw = std::fs::read_to_string(&path)
        .map_err(|err| format!("failed to read config {}: {err}", path.display()))?;
    toml::from_str(&raw).map_err(|err| format!("failed to parse config {}: {err}", path.display()))
}
