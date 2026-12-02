# omniline

[![CI](https://github.com/abuhamza/omniline/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/abuhamza/omniline/actions/workflows/ci.yml)

One configurable terminal statusline for **Claude Code**, **Antigravity CLI**, and **Codex CLI**, with a JSON renderer for **Gemini CLI**. See your active model, context pressure, available quotas, token usage, and Git changes in a layout you can share across tools.

![Omniline editor showing a three-line Antigravity preview with model, agent state, quotas, context usage, and Git worktree. The widget list and settings inspector sit below the preview.](docs/images/editor.png)

`omniline edit` with built-in Antigravity sample data, the Dracula theme, and pill segments.

## Install

Install a prebuilt binary for your platform without manual downloads. Git is optional and enables the workspace widgets. All channels are also listed on the [install page](https://abuhamza.github.io/omniline/).

Prebuilt Linux ARM64 binaries require glibc 2.39 or later across all installation channels.

### Quick install (one-liner)

**macOS and Linux**

```sh
curl -fsSL https://abuhamza.github.io/omniline/install.sh | sh
```

The [shell installer](packaging/install.sh) verifies the SHA-256 checksum and installs `omniline` into `~/.local/bin` without `sudo`. Re-run to upgrade, or pin a version with `sh -s -- v0.1.0`. If your shell cannot find `omniline`, add `~/.local/bin` to your `PATH`.

**Windows (PowerShell)**

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://abuhamza.github.io/omniline/install.ps1 | iex"
```

The [PowerShell installer](packaging/install.ps1) verifies the SHA-256 checksum, installs `omniline.exe` into `%USERPROFILE%\.local\bin`, and adds it to your user `Path`.

### Homebrew (macOS and Linux)

```sh
brew install abuhamza/tap/omniline
```

### Linux package repositories (APT and DNF)

Add the signed repository once to install and receive updates through your system package manager (`amd64`/`x86_64` and `arm64`/`aarch64`).

**Debian and Ubuntu**

```sh
sudo mkdir -p /etc/apt/keyrings
curl -fsSL https://abuhamza.github.io/omniline/omniline.gpg | sudo tee /etc/apt/keyrings/omniline.gpg >/dev/null
echo "deb [signed-by=/etc/apt/keyrings/omniline.gpg] https://abuhamza.github.io/omniline/apt stable main" | sudo tee /etc/apt/sources.list.d/omniline.list >/dev/null
sudo apt update && sudo apt install omniline
```

**Fedora and RHEL**

```sh
sudo curl -fsSLo /etc/yum.repos.d/omniline.repo https://abuhamza.github.io/omniline/omniline.repo
sudo dnf install omniline
```

### Windows (Scoop)

```powershell
scoop install https://abuhamza.github.io/omniline/omniline.json
```

## Set up your statusline

```sh
omniline init                 # write the default config
omniline preview --width 80   # compare four sample sessions
omniline edit                 # choose widgets and preview changes; press s to save
omniline install --dry-run --cli claude
omniline install --cli claude  # swap claude for agy or codex as needed
omniline doctor
```

Restart your CLI after installation. Running `omniline install` without arguments prompts you to select detected CLIs. The installer backs up existing settings before replacing a statusline hook.

| CLI | Integration | Telemetry examples |
| --- | --- | --- |
| Claude Code | Native `statusLine` command | Model and effort, token totals, context, session cost, rolling quotas when Claude reports them |
| Antigravity CLI (`agy`) | Native `statusLine` command | Model, agent state, cycle mode, sandbox state, four quota buckets |
| Codex CLI | Experimental MCP provider, verified with 0.172.0 | Model and reasoning, workspace, run state, token usage and rate limits when available |
| Gemini CLI | Pipe compatible JSON into `omniline render --cli gemini` | Model and context from the supplied payload. Stock Gemini CLI has no native command hook for Omniline. |

For **Codex**, restart the client after `omniline install --cli codex`. Open `/statusline`, choose **Choose a status line provider**, and select **Omniline**. If the picker is absent, use a Codex version with **Custom status line** in `/experimental`. Codex displays the configured lines as a single plain-text footer. [Codex provider setup](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/skills/src/assets/samples/create-statusline/SKILL.md)

## Customize

The default config lives at `~/.config/omniline/config.toml` on macOS and Linux, or `%APPDATA%\omniline\config.toml` on Windows. Set `XDG_CONFIG_HOME` to use a different config root. Widgets hide when their telemetry is unavailable, and previews can simulate narrower terminal widths.

```toml
theme = "catppuccin"
style = "plain"
nerd_fonts = false

lines = [
  ["cli", "model", "git_branch", "git_diff", "tokens"],
  ["quota", "cost", "session_clock", "context_bar"],
  ["repo"],
]

[widgets.context_bar]
warn_threshold = 80.0

[overrides.agy]
lines = [["model", "mode", "agent_state"], ["quota", "context_bar"]]
```

Styles are `plain`, `powerline`, and `pills`. Themes are `catppuccin`, `tokyo-night`, `nord`, `dracula`, `gruvbox`, and `ansi`. Enable `nerd_fonts` if your terminal uses a Nerd Font. The five built-in presets are `default`, `compact`, `powerline`, `minimal`, and `developer`.

```sh
omniline preset list
omniline preview --preset compact --cli agy --width 50
omniline preset apply compact   # replace the active Omniline config
omniline import ccstatusline --dry-run
```

Inside `edit`, use `a` to add widgets, Space to toggle them, `J` and `K` to reorder, and `c` to switch the sample CLI. Use `t` for theme, `y` for style, `n` for Nerd Font glyphs, and `p` to cycle preset layouts. `q` exits and discards unsaved edits.

Built-in widgets use telemetry supplied by your CLI and local Git or session data. Optional `[custom.<name>]` widgets run shell commands with your permissions in the session workspace. Review `command` and `when` before allowing commands in a shared preset.

## Troubleshooting and rollback

- Run `omniline doctor` to check config parsing, launcher wiring, and sample render latency.
- If Antigravity disabled the hook after repeated failures, check the diagnostics and use `/statusline enable` in Antigravity.
- Use `omniline uninstall --cli claude` to remove its Omniline hook. Add `--restore-backup` to restore the most recent full settings backup. Preview the restore with `--dry-run`, since it replaces any settings changed since that backup.
- To diagnose payload differences, pipe a sample into `omniline capture --cli <cli> --output sample.json`. Capture redacts common identity fields and paths. Review the entire output for sensitive values before sharing a fixture.

## Development

From a checkout, use the stable Rust toolchain.

```sh
cargo install --locked --path .
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

[Release workflow and packaging rehearsal](docs/releasing.md)

## License

[MIT](LICENSE)
