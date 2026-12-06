use std::path::PathBuf;

use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Parser, Subcommand, ValueEnum};

use crate::model::CliKind;

#[derive(Debug, Parser)]
#[command(
    name = "omniline",
    version,
    about = "Unified Rust statusline for Claude Code, Antigravity (agy), Gemini CLI, Codex CLI, and Cursor Agent"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Render statusline from stdin JSON payload
    Render {
        /// Explicitly select the source CLI adapter
        #[arg(long, value_enum)]
        cli: Option<CliKind>,

        /// Path to an explicit TOML configuration file
        #[arg(long)]
        config: Option<PathBuf>,

        /// Override terminal width for responsive layout truncation
        #[arg(long)]
        width: Option<u16>,
    },
    /// Run a stdio MCP statusline server
    Mcp {
        #[command(subcommand)]
        target: McpTarget,
    },
    /// Scaffold a documented TOML configuration file
    Init {
        /// Path to write the config file (defaults to $XDG_CONFIG_HOME/omniline/config.toml)
        #[arg(long)]
        config: Option<PathBuf>,

        /// Built-in preset name to initialize from (default: default)
        #[arg(long, default_value = "default")]
        preset: String,

        /// Overwrite an existing configuration file
        #[arg(long)]
        force: bool,

        /// Allow initializing from a preset containing enabled [custom.*] shell commands
        #[arg(long)]
        allow_custom_commands: bool,
    },
    /// Manage built-in and shareable TOML presets
    Preset {
        #[command(subcommand)]
        action: PresetAction,
    },
    /// Render active configuration against built-in sample payloads
    Preview {
        /// Preview a single CLI (defaults to all supported CLIs)
        #[arg(long, value_enum)]
        cli: Option<CliKind>,

        /// Simulated terminal width in columns
        #[arg(long)]
        width: Option<u16>,

        /// Path to an explicit TOML configuration file
        #[arg(long)]
        config: Option<PathBuf>,

        /// Preview a built-in preset or external TOML preset file without saving
        #[arg(long)]
        preset: Option<String>,
    },
    /// Import configuration from another statusline tool
    Import {
        #[command(subcommand)]
        source: ImportSource,
    },
    /// Capture and sanitize an incoming CLI stdin payload as a shareable JSON fixture
    Capture {
        /// Source CLI that produced the payload
        #[arg(long, value_enum)]
        cli: CliKind,

        /// Destination file path (defaults to $XDG_CACHE_HOME/omniline/captures/<cli>-<ts>.json)
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Safely wire omniline into detected AI coding CLIs with backups
    Install {
        /// Install into all detected CLIs without prompting
        #[arg(long)]
        all: bool,

        /// Target specific CLI(s) (repeatable)
        #[arg(long, value_parser = install_cli_parser())]
        cli: Vec<CliKind>,

        /// Preview planned mutations without modifying host config files
        #[arg(long)]
        dry_run: bool,

        /// Override the binary path written into host CLI configs
        #[arg(long)]
        binary: Option<PathBuf>,

        /// Automatically import a detected ccstatusline config if no omniline config exists
        #[arg(long)]
        import_ccstatusline: bool,
    },
    /// Remove omniline wiring or restore backups from host CLIs
    Uninstall {
        /// Uninstall from all CLIs without prompting
        #[arg(long)]
        all: bool,

        /// Target specific CLI(s) (repeatable)
        #[arg(long, value_enum)]
        cli: Vec<CliKind>,

        /// Restore the most recent timestamped omniline backup when available
        #[arg(long)]
        restore_backup: bool,

        /// Preview removals without modifying host config files
        #[arg(long)]
        dry_run: bool,
    },
    /// Diagnose omniline configuration, host CLI wiring, and render latency
    Doctor {
        /// Path to an explicit TOML configuration file
        #[arg(long)]
        config: Option<PathBuf>,
    },
    /// Check a TOML configuration without applying it
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Launch the interactive ratatui live-preview statusline configurator
    Edit {
        /// Path to an explicit TOML configuration file
        #[arg(long)]
        config: Option<PathBuf>,
    },
    /// Update omniline to the latest release
    Update,
}

#[derive(Debug, Subcommand)]
pub enum ConfigAction {
    /// Check types, keys, CLI overrides, and layout widget names
    Validate {
        /// Path to the TOML file (defaults to omniline's usual config path)
        #[arg(long)]
        config: Option<PathBuf>,
        /// Emit machine-readable JSON diagnostics
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ImportSource {
    /// Migrate an existing ccstatusline JSON configuration into omniline TOML
    Ccstatusline {
        /// Path to ccstatusline JSON config (auto-detected if omitted)
        #[arg(long)]
        path: Option<PathBuf>,

        /// Target omniline config path (defaults to $XDG_CONFIG_HOME/omniline/config.toml)
        #[arg(long)]
        config: Option<PathBuf>,

        /// Print translated TOML to stdout without writing config.toml
        #[arg(long)]
        dry_run: bool,

        /// Overwrite an existing omniline config.toml
        #[arg(long)]
        force: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum PresetAction {
    /// List curated built-in presets
    List,
    /// Apply a built-in preset name or external TOML preset file
    Apply {
        /// Built-in preset name or path to a .toml preset file
        target: String,

        /// Target config path (defaults to $XDG_CONFIG_HOME/omniline/config.toml)
        #[arg(long)]
        config: Option<PathBuf>,

        /// Allow applying a preset containing enabled [custom.*] shell commands
        #[arg(long)]
        allow_custom_commands: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum McpTarget {
    /// Serve the Codex CLI stdio JSON-RPC 2.0 MCP statusline provider
    Codex {
        /// Path to an explicit TOML configuration file
        #[arg(long)]
        config: Option<PathBuf>,
    },
}

fn install_cli_parser() -> impl TypedValueParser<Value = CliKind> {
    let values = CliKind::value_variants().iter().filter_map(|cli| {
        cli.to_possible_value()
            .map(|value| value.hide(*cli == CliKind::Gemini))
    });
    PossibleValuesParser::new(values)
        .map(|name| CliKind::from_str(&name, false).expect("known CLI"))
}
