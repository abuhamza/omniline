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
    #[command(about = "Render statusline from stdin JSON payload")]
    Render {
        #[arg(long, value_enum, help = "Explicitly select the source CLI adapter")]
        cli: Option<CliKind>,

        #[arg(long, help = "Path to an explicit TOML configuration file")]
        config: Option<PathBuf>,

        #[arg(
            long,
            help = "Override terminal width for responsive layout truncation"
        )]
        width: Option<u16>,
    },
    #[command(about = "Run a stdio MCP statusline server")]
    Mcp {
        #[command(subcommand)]
        target: McpTarget,
    },
    #[command(about = "Scaffold a documented TOML configuration file")]
    Init {
        #[arg(
            long,
            help = "Path to write the config file (defaults to $XDG_CONFIG_HOME/omniline/config.toml)"
        )]
        config: Option<PathBuf>,

        #[arg(
            long,
            default_value = "default",
            help = "Built-in preset name to initialize from (default: default)"
        )]
        preset: String,

        #[arg(long, help = "Overwrite an existing configuration file")]
        force: bool,

        #[arg(
            long,
            help = "Allow initializing from a preset containing enabled [custom.*] shell commands"
        )]
        allow_custom_commands: bool,
    },
    #[command(about = "Manage built-in and shareable TOML presets")]
    Preset {
        #[command(subcommand)]
        action: PresetAction,
    },
    #[command(about = "Render active configuration against built-in sample payloads")]
    Preview {
        #[arg(
            long,
            value_enum,
            help = "Preview a single CLI (defaults to all supported CLIs)"
        )]
        cli: Option<CliKind>,

        #[arg(long, help = "Simulated terminal width in columns")]
        width: Option<u16>,

        #[arg(long, help = "Path to an explicit TOML configuration file")]
        config: Option<PathBuf>,

        #[arg(
            long,
            help = "Preview a built-in preset or external TOML preset file without saving"
        )]
        preset: Option<String>,
    },
    #[command(about = "Import configuration from another statusline tool")]
    Import {
        #[command(subcommand)]
        source: ImportSource,
    },
    #[command(
        about = "Capture and sanitize an incoming CLI stdin payload as a shareable JSON fixture"
    )]
    Capture {
        #[arg(long, value_enum, help = "Source CLI that produced the payload")]
        cli: CliKind,

        #[arg(
            long,
            help = "Destination file path (defaults to $XDG_CACHE_HOME/omniline/captures/<cli>-<ts>.json)"
        )]
        output: Option<PathBuf>,
    },
    #[command(about = "Safely wire omniline into detected AI coding CLIs with backups")]
    Install {
        #[arg(long, help = "Install into all detected CLIs without prompting")]
        all: bool,

        #[arg(
            long,
            value_parser = install_cli_parser(),
            help = "Target specific CLI(s) (repeatable)"
        )]
        cli: Vec<CliKind>,

        #[arg(
            long,
            help = "Preview planned mutations without modifying host config files"
        )]
        dry_run: bool,

        #[arg(long, help = "Override the binary path written into host CLI configs")]
        binary: Option<PathBuf>,

        #[arg(
            long,
            help = "Automatically import a detected ccstatusline config if no omniline config exists"
        )]
        import_ccstatusline: bool,
    },
    #[command(about = "Remove omniline wiring or restore backups from host CLIs")]
    Uninstall {
        #[arg(long, help = "Uninstall from all CLIs without prompting")]
        all: bool,

        #[arg(long, value_enum, help = "Target specific CLI(s) (repeatable)")]
        cli: Vec<CliKind>,

        #[arg(
            long,
            help = "Restore the most recent timestamped omniline backup when available"
        )]
        restore_backup: bool,

        #[arg(long, help = "Preview removals without modifying host config files")]
        dry_run: bool,
    },
    #[command(about = "Diagnose omniline configuration, host CLI wiring, and render latency")]
    Doctor {
        #[arg(long, help = "Path to an explicit TOML configuration file")]
        config: Option<PathBuf>,
    },
    #[command(about = "Check a TOML configuration without applying it")]
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    #[command(about = "Launch the interactive ratatui live-preview statusline configurator")]
    Edit {
        #[arg(long, help = "Path to an explicit TOML configuration file")]
        config: Option<PathBuf>,
    },
    #[command(about = "Update omniline to the latest release")]
    Update,
}

#[derive(Debug, Subcommand)]
pub enum ConfigAction {
    #[command(about = "Check types, keys, CLI overrides, and layout widget names")]
    Validate {
        #[arg(
            long,
            help = "Path to the TOML file (defaults to omniline's usual config path)"
        )]
        config: Option<PathBuf>,
        #[arg(long, help = "Emit machine-readable JSON diagnostics")]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ImportSource {
    #[command(about = "Migrate an existing ccstatusline JSON configuration into omniline TOML")]
    Ccstatusline {
        #[arg(
            long,
            help = "Path to ccstatusline JSON config (auto-detected if omitted)"
        )]
        path: Option<PathBuf>,

        #[arg(
            long,
            help = "Target omniline config path (defaults to $XDG_CONFIG_HOME/omniline/config.toml)"
        )]
        config: Option<PathBuf>,

        #[arg(
            long,
            help = "Print translated TOML to stdout without writing config.toml"
        )]
        dry_run: bool,

        #[arg(long, help = "Overwrite an existing omniline config.toml")]
        force: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum PresetAction {
    #[command(about = "List curated built-in presets")]
    List,
    #[command(about = "Apply a built-in preset name or external TOML preset file")]
    Apply {
        #[arg(help = "Built-in preset name or path to a .toml preset file")]
        target: String,

        #[arg(
            long,
            help = "Target config path (defaults to $XDG_CONFIG_HOME/omniline/config.toml)"
        )]
        config: Option<PathBuf>,

        #[arg(
            long,
            help = "Allow applying a preset containing enabled [custom.*] shell commands"
        )]
        allow_custom_commands: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum McpTarget {
    #[command(about = "Serve the Codex CLI stdio JSON-RPC 2.0 MCP statusline provider")]
    Codex {
        #[arg(long, help = "Path to an explicit TOML configuration file")]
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
