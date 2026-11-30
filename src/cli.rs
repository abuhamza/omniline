use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::model::CliKind;

#[derive(Debug, Parser)]
#[command(
    name = "omniline",
    version,
    about = "Unified Rust statusline for Claude Code, Antigravity (agy), Gemini CLI, and Codex CLI"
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
