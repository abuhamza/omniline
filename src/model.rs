use std::fmt;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum CliKind {
    Agy,
}

impl fmt::Display for CliKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Agy => write!(f, "agy"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SessionSnapshot {
    pub cli: Option<CliKind>,
    pub model: Option<ModelInfo>,
    pub workspace: WorkspacePaths,
    pub context: Option<ContextWindow>,
    pub agent_state: Option<String>,
    pub cycle_mode: Option<String>,
    pub sandbox_enabled: Option<bool>,
    pub terminal_width: Option<u16>,
    pub version: Option<String>,
    pub transcript_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ModelInfo {
    pub id: Option<String>,
    pub display_name: Option<String>,
    pub effort: Option<String>,
}

impl ModelInfo {
    pub fn label(&self) -> Option<&str> {
        self.display_name
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| self.id.as_deref().filter(|s| !s.is_empty()))
    }
}

#[derive(Debug, Clone, Default)]
pub struct WorkspacePaths {
    pub cwd: Option<String>,
    pub project_dir: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ContextWindow {
    pub size: u64,
    pub used_percentage: Option<f64>,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub current_input_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_creation_tokens: u64,
    pub exceeds_200k_tokens: bool,
}

impl ContextWindow {
    fn current_usage_sum(&self) -> Option<u64> {
        self.current_input_tokens
            .checked_add(self.cache_read_tokens)?
            .checked_add(self.cache_creation_tokens)
    }

    pub fn effective_used_percentage(&self) -> Option<f64> {
        if let Some(pct) = self.used_percentage {
            return Some(pct.clamp(0.0, 100.0));
        }
        let current = self.current_usage_sum()?;
        if current > 0 && self.size > 0 {
            Some(((current as f64) / (self.size as f64) * 100.0).clamp(0.0, 100.0))
        } else {
            None
        }
    }

    pub fn active_context_tokens(&self) -> u64 {
        if let Some(current) = self.current_usage_sum()
            && current > 0
        {
            return current;
        }
        if let Some(pct) = self.used_percentage
            && self.size > 0
        {
            return ((self.size as f64) * (pct.clamp(0.0, 100.0) / 100.0)).round() as u64;
        }
        0
    }
}
