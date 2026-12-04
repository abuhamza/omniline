use std::fmt;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum CliKind {
    Agy,
    Claude,
    Gemini,
    Codex,
    Cursor,
}

impl fmt::Display for CliKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Agy => write!(f, "agy"),
            Self::Claude => write!(f, "claude"),
            Self::Gemini => write!(f, "gemini"),
            Self::Codex => write!(f, "codex"),
            Self::Cursor => write!(f, "cursor"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SessionSnapshot {
    pub cli: Option<CliKind>,
    pub model: Option<ModelInfo>,
    pub workspace: WorkspacePaths,
    pub context: Option<ContextWindow>,
    pub quotas: Vec<QuotaBucket>,
    pub cost_usd: Option<f64>,
    pub session_duration_ms: Option<u64>,
    pub session_start_unix: Option<i64>,
    pub agent_state: Option<String>,
    pub cycle_mode: Option<String>,
    pub sandbox_enabled: Option<bool>,
    pub terminal_width: Option<u16>,
    pub version: Option<String>,
    pub transcript_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaWindow {
    FiveHour,
    Weekly,
}

impl QuotaWindow {
    pub fn duration_secs(self) -> u64 {
        match self {
            Self::FiveHour => 5 * 3600,
            Self::Weekly => 7 * 86_400,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QuotaBucket {
    pub key: String,
    pub label: String,
    pub window: QuotaWindow,
    pub used_fraction: f64,
    pub reset_in_seconds: Option<u64>,
    pub reset_at_unix: Option<i64>,
}

impl QuotaBucket {
    pub fn remaining_seconds(&self, now_unix: i64) -> Option<u64> {
        if let Some(reset_at) = self.reset_at_unix {
            return Some(reset_at.saturating_sub(now_unix).max(0) as u64);
        }
        self.reset_in_seconds
    }

    /// Returns `Some(pace_ratio)` when consumption significantly outpaces elapsed window time.
    pub fn over_pace_ratio(
        &self,
        now_unix: i64,
        ratio_threshold: f64,
        min_used_fraction: f64,
        margin_fraction: f64,
    ) -> Option<f64> {
        let used = self.used_fraction.clamp(0.0, 1.0);
        if used < min_used_fraction || used >= 1.0 {
            return None;
        }
        let remaining = self.remaining_seconds(now_unix)?;
        if remaining == 0 {
            return None;
        }
        let window = self.window.duration_secs();
        let clamped_remaining = remaining.min(window);
        let elapsed_fraction = ((window - clamped_remaining) as f64) / (window as f64);
        if (used - elapsed_fraction) < margin_fraction {
            return None;
        }
        if elapsed_fraction <= 0.0 {
            return Some(f64::INFINITY);
        }
        let ratio = used / elapsed_fraction;
        (ratio >= ratio_threshold).then_some(ratio)
    }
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
    /// Optional precomputed active context token count when a CLI's input tokens
    /// already include cached tokens (e.g., Codex CLI).
    pub active_tokens_override: Option<u64>,
    pub exceeds_200k_tokens: bool,
}

impl ContextWindow {
    fn current_usage_sum(&self) -> Option<u64> {
        if let Some(active) = self.active_tokens_override {
            return Some(active);
        }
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
