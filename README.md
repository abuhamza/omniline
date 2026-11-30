# omniline

Unified, single-binary Rust statusline for **Claude Code**, **Antigravity (`agy`)**, **Gemini CLI**, and **Codex CLI** — *"Starship for AI coding agents"*.

- **Fast & offline on the render hot path**: zero network calls, file-backed TTL caching for local `git` and custom shell widgets, sub-15 ms cached renders.
- **Canonical normalization**: one shared TOML layout, theme, and preset system across all 4 CLIs with automatic silent hiding of absent fields (no dangling separators) and optional `[overrides.<cli>]` blocks.
- **Standout telemetry**: unified 5h/weekly `quota` widget with burn-rate pacing (`▲pace`), `context_bar` with configurable compact warning, `git_branch` (ahead/behind), `git_diff`, `repo` / `worktree` / fish-style `cwd`, `cost`, `session_clock`, `cli` badge, and Starship-style `[custom.<name>]` shell widgets.
- **Visual engine**: Plain, Powerline, and Pill styles; 6 curated themes (`catppuccin`, `tokyo-night`, `nord`, `dracula`, `gruvbox`, `ansi`) with TrueColor → 256 → 16-color degradation; Nerd Font toggle with clean Unicode fallbacks; priority-based responsive width truncation.
- **Built-in tooling**: interactive `ratatui` live-preview TUI (`omniline edit`), `omniline init`, `omniline preset`, `omniline preview`, `omniline import ccstatusline`, `omniline capture`, and safe backup-creating `install` / `uninstall` / `doctor`.

## Installation

### Shell installer (Linux / macOS)

```sh
curl -fsSL https://raw.githubusercontent.com/abuhamza/omniline/main/packaging/install.sh | sh
```

### Homebrew

Release builds attach a rendered `omniline.rb` formula to each GitHub Release (or sync it to a Homebrew tap):

```sh
brew install https://github.com/abuhamza/omniline/releases/latest/download/omniline.rb
```

> When wiring host CLIs after a Homebrew install, pass Homebrew's stable symlink path so upgrades do not leave a stale Cellar path in your CLI config:
> ```sh
> omniline install --binary "$(brew --prefix)/bin/omniline"
> ```

### Cargo

```sh
cargo install --path .
```

### npm binary wrapper

A zero-dependency npm wrapper lives in [`packaging/npm`](packaging/npm) (for publishing to npm on release tags or local installation):

```sh
npm install -g ./packaging/npm
```

## Quickstart

```sh
# 1. Create ~/.config/omniline/config.toml from a preset (or launch the visual editor)
omniline init
omniline edit

# 2. Preview your layout across all 4 CLIs
omniline preview --width 100

# 3. Safely wire omniline into detected CLIs (creates timestamped backups)
omniline install

# 4. Verify config, wiring, and render latency
omniline doctor
```

## Supported CLIs

| CLI | Integration | Notes |
| --- | --- | --- |
| **Antigravity (`agy`)** | `statusLine` command hook (`render --cli agy`) | Full 4-bucket `quota`, `agent_state`, `mode` (cycle + sandbox), `context_bar`, `tokens` |
| **Claude Code (`claude`)** | `statusLine` command hook (`render --cli claude`) | `cost`, `rate_limits` 5h/7d `quota`, `effort`, `session_clock` (payload or transcript) |
| **Codex CLI (`codex`)** | Stdio JSON-RPC 2.0 MCP server (`omniline mcp codex`) | Registers `[mcp_servers.omniline]` and `[features].tui_extensions_statusline = true` |
| **Gemini CLI (`gemini`)** | `render --cli gemini` adapter | Supports camelCase & snake_case payloads (stock Gemini CLI has no native `statusLine` hook yet) |

## Configuration (`~/.config/omniline/config.toml`)

```toml
theme = "catppuccin"        # catppuccin | tokyo-night | nord | dracula | gruvbox | ansi
style = "powerline"         # plain | powerline | pills
color_depth = "auto"        # auto | truecolor | ansi256 | ansi16 | none
nerd_fonts = true
separator = " | "
git_cache_ttl_seconds = 5

lines = [
  ["cli", "model", "mode", "agent_state", "git_branch", "git_diff", "tokens"],
  ["quota", "cost", "session_clock", "context_bar"],
  ["repo"],
]

[widgets.context_bar]
width = 16
warn_threshold = 80.0
compact_label = "⚠ compact"

[widgets.quota]
warn_threshold = 90.0
resets_soon_seconds = 1800
pacing_enabled = true

[custom.rust]
command = "rustc --version | cut -d' ' -f2"
when = "test -f Cargo.toml"
prefix = "🦀 "
ttl_seconds = 60
timeout_ms = 500

[overrides.claude]
separator = " · "
```

## Commands

- `omniline render [--cli <agy|claude|gemini|codex>] [--config <path>] [--width <cols>]`
- `omniline mcp codex [--config <path>]`
- `omniline edit [--config <path>]` — Interactive `ratatui` live-preview configurator
- `omniline init [--preset <name>] [--force]`
- `omniline preset list` / `omniline preset apply <name|path> [--allow-custom-commands]`
- `omniline preview [--cli <cli>] [--width <cols>] [--preset <name|path>]`
- `omniline import ccstatusline [--path <file.json>] [--dry-run] [--force]`
- `omniline capture --cli <cli> [--output <path>]` — Redacts emails, usernames, and home/project paths
- `omniline install [--all | --cli <cli>...] [--dry-run] [--binary <path>] [--import-ccstatusline]`
- `omniline uninstall [--all | --cli <cli>...] [--restore-backup]`
- `omniline doctor`

## Presets & Themes

- **Built-in presets**: `default`, `compact`, `powerline`, `minimal`, `developer`
- **Built-in themes**: `catppuccin`, `tokyo-night`, `nord`, `dracula`, `gruvbox`, `ansi`

## License

MIT — see [LICENSE](LICENSE).
