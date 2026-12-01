# omniline

[![CI](https://github.com/abuhamza/omniline/actions/workflows/ci.yml/badge.svg)](https://github.com/abuhamza/omniline/actions/workflows/ci.yml)

Single-binary Rust statusline for **Claude Code**, **Antigravity (`agy`)**, **Gemini CLI**, and **Codex CLI**.

## Install

```sh
# Homebrew (macOS / Linux)
brew install abuhamza/tap/omniline

# Cargo (prebuilt via cargo-binstall, or compile from crates.io)
cargo binstall omniline
cargo install omniline
```

Prebuilt `.deb`, `.rpm`, `.tar.gz`, and `.zip` archives are attached to [GitHub Releases](https://github.com/abuhamza/omniline/releases).

## Quickstart

```sh
omniline init      # create ~/.config/omniline/config.toml
omniline edit      # interactive live-preview TUI configurator
omniline preview   # preview across all 4 CLIs
omniline install   # wire into detected CLIs (creates backups)
omniline doctor    # verify config, wiring, and render latency
```

## Supported CLIs

| CLI | Wiring | Notes |
| --- | --- | --- |
| **Antigravity (`agy`)** | `statusLine` hook (`render --cli agy`) | 4-bucket `quota`, `agent_state`, `mode`, `context_bar`, `tokens` |
| **Claude Code (`claude`)** | `statusLine` hook (`render --cli claude`) | `cost`, 5h/7d `quota` pacing, `effort`, `session_clock` |
| **Codex CLI (`codex`)** | Stdio MCP server (`mcp codex`) | `[mcp_servers.omniline]` + `tui_extensions_statusline` |
| **Gemini CLI (`gemini`)** | `render --cli gemini` | No native hook in stock Gemini CLI yet |

## Config (`~/.config/omniline/config.toml`)

```toml
theme = "catppuccin"        # catppuccin | tokyo-night | nord | dracula | gruvbox | ansi
style = "powerline"         # plain | powerline | pills
nerd_fonts = true

lines = [
  ["cli", "model", "mode", "agent_state", "git_branch", "git_diff", "tokens"],
  ["quota", "cost", "session_clock", "context_bar"],
  ["repo"],
]

[custom.rust]
command = "rustc --version | cut -d' ' -f2"
when = "test -f Cargo.toml"
ttl_seconds = 60
```

Presets: `default`, `compact`, `powerline`, `minimal`, `developer`. Override per CLI via `[overrides.<cli>]`.

## Commands

- `render`, `mcp codex`, `edit`, `init`, `preset list|apply`, `preview`
- `import ccstatusline`, `capture --cli <cli>`
- `install`, `uninstall [--restore-backup]`, `doctor`

## License

MIT — see [LICENSE](LICENSE).
