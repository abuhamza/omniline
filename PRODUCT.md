# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Plain static HTML/CSS/JS built and deployed directly by `packaging/build-pages.sh` onto GitHub Pages (`https://abuhamza.github.io/omniline/`) alongside the signed `/apt` and `/rpm` package repositories, Scoop manifest, and shell/PowerShell installers (no Node build step, no external CDNs).

## Users

Terminal-first software engineers on macOS, Linux, and Windows who work across multiple AI coding CLIs — **Claude Code**, **Antigravity CLI (`agy`)**, **Codex CLI**, **Cursor Agent**, and **Gemini CLI** — often across parallel Git branches and worktrees, and want immediate visibility into session state and limits without leaving their terminal.

## Product Purpose

Omniline is a single-binary Rust statusline for AI coding CLIs. It gives developers one shared, width-responsive terminal statusline config (`~/.config/omniline/config.toml` or `%APPDATA%\omniline\config.toml`) that surfaces active model and reasoning effort, context window pressure, rolling quota buckets with burn-rate pacing, token totals, session cost and elapsed clock, and local Git branch/diff/worktree status. Success on the web surface means a visiting developer immediately sees what Omniline renders across their CLIs, installs the prebuilt binary in one command without manual archive downloads, and wires their CLI hooks in under a minute.

## Positioning

Unlike single-CLI statusline scripts or shell prompt tools that require Node/Python runtimes, Omniline compiles to one zero-runtime Rust binary that speaks each CLI's native protocol — native `statusLine` command hooks for Claude Code, Antigravity (`agy`), and Cursor Agent, a stdio MCP statusline provider for Codex CLI (verified with `0.172.0`), and a JSON renderer for Gemini CLI — while computing unified quota burn-rate pacing, caching local Git and `[custom.<name>]` shell widgets with TTLs, and shipping an interactive `ratatui` live-preview TUI editor (`omniline edit`) plus `ccstatusline` config import (`omniline import ccstatusline`).

## Operating Context

- Runs inside terminal emulators (split panes from narrow 50-column views up to wide desktop terminals) with optional Nerd Font glyphs and automatic ASCII fallback.
- Configured via `omniline init`, `omniline preview`, `omniline edit` (interactive TUI), `omniline preset apply` (`default`, `compact`, `powerline`, `minimal`, `developer`), `omniline install` (backs up existing CLI settings before wiring hooks), `omniline uninstall --restore-backup`, `omniline doctor`, and `omniline capture` (redacts identity fields and paths).
- Distributed via zero-download channels hosted on GitHub Pages and GitHub Releases: `curl -fsSL https://abuhamza.github.io/omniline/install.sh | sh`, Windows PowerShell `irm https://abuhamza.github.io/omniline/install.ps1 | iex`, Homebrew (`brew install abuhamza/tap/omniline`), GPG-signed multi-arch APT (`amd64`, `arm64`) and DNF/RPM (`x86_64`, `aarch64`) repositories, Windows Scoop (`scoop install https://abuhamza.github.io/omniline/omniline.json`), and Cargo (`cargo-binstall` / source).

## Capabilities and Constraints

- Six built-in color themes (`catppuccin`, `tokyo-night`, `nord`, `dracula`, `gruvbox`, `ansi`) and three segment styles (`plain`, `powerline`, `pills`) with truecolor, 256-color, ANSI-16, and `NO_COLOR` support.
- Per-CLI layout overrides (`[overrides.agy]`, `[overrides.claude]`, etc.) and `[custom.<name>]` shell command widgets.
- Stock Gemini CLI has no native statusline command hook. Omniline renders compatible piped JSON (`omniline render --cli gemini`). Codex CLI uses an experimental MCP statusline provider with Codex theme colors and configured rows within its available footer space. Setup selects Omniline when the provider setting is unset, and `/statusline` switches providers.
- Web delivery constraint: static files only on GitHub Pages; all fonts and assets must be self-hosted inside the deployed `_site/` artifact with zero external runtime requests.

## Brand Commitments

- Name: `omniline` (lowercase in CLI/code contexts, Omniline in prose).
- License: MIT (`abuhamza/omniline`).
- Tone: direct, technical, honest about per-CLI integration capabilities (never overclaim stock Gemini hook support or fabricate user counts, testimonials, or latency benchmarks).

## Evidence on Hand

- Real terminal recording: `docs/images/demo.gif` (README) and `docs/images/demo.mp4` with `demo-poster.webp` (Pages), rendered by vhs from `docs/demo.tape` using built-in sample sessions: `omniline preview` across Claude Code and Codex, a compact Antigravity layout, then `omniline edit` switching CLI, theme, and segment style. The older still `docs/images/editor.png` is no longer published.
- Real sample CLI telemetry fixtures in `tests/fixtures/` (`agy-payload-sample.json`, `claude-payload-sample.json`, `gemini-payload-camel.json`, `ccstatusline-config.json`) and theme/preset definitions in `src/theme.rs` and `src/presets.rs`.
- Published `v0.1.0` release on GitHub Releases, live `abuhamza/homebrew-tap` repository, and RSA-4096 signing key (`packaging/gpg.pub.asc`).
- Absence to respect: no external customer logos, testimonials, download counters, or third-party press quotes exist — never fabricate them.

## Product Principles

1. **Zero-download native onboarding:** Every platform gets a one-command installer or signed native package repository — never ask users to hunt through release archives.
2. **One config, honest per-CLI adaptation:** Share layout, themes, and widgets across CLIs while respecting what each CLI actually emits and renders.
3. **Safe host-config stewardship:** Always back up user CLI settings before installing hooks, verify health with `omniline doctor`, and provide clean rollback.
4. **Graceful degradation under pressure:** Hide widgets whose telemetry is absent and truncate lower-priority segments cleanly on narrow terminals without crashing or blocking the CLI.
