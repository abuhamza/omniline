# omniline

[![CI](https://github.com/abuhamza/omniline/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/abuhamza/omniline/actions/workflows/ci.yml)

**One statusline across Claude Code, Codex CLI, Antigravity CLI, and legacy Cursor Agent** — keeping model, context, rolling quota, and Git worktree in view (plus piped JSON for Gemini CLI).

[Install](#install) · [Live sessions](#live-sessions) · [Customize](#customize)

![Claude Code and Codex sharing one statusline across two Git worktrees, keeping model, context, and worktree visible down to 50 columns.](docs/images/session-worktrees.gif)

Claude Code and Codex sharing one `config.toml` across two Git worktrees. ([recording setup](docs/recordings/worktrees.tape))

<details>
<summary>Preview and editor demo</summary>

![Omniline previewing Claude Code, Codex, and compact Antigravity layouts, then switching CLI, theme, and style in the editor.](docs/images/demo.gif)

`omniline preview` and `omniline edit` with built-in samples (`vhs docs/demo.tape`).

</details>

## Install

**Node.js 18+** — installs a verified binary to `~/.local/bin` and opens the CLI picker:

```sh
npx omniline install
```

**macOS / Linux** — then run `omniline install`:

```sh
curl -fsSL https://abuhamza.github.io/omniline/install.sh | sh
```

**Windows (PowerShell)** — reopen the shell if needed, then run `omniline install`:

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://abuhamza.github.io/omniline/install.ps1 | iex"
```

All installers verify SHA-256 checksums; macOS/Linux and `npx` install to `~/.local/bin` (override with `$OMNILINE_INSTALL_DIR`, and add to `PATH` if needed). Linux ARM64 requires glibc 2.39+. Git is optional for workspace widgets.

<a id="other-install-channels"></a>

<details>
<summary>Other install channels (npm, Homebrew, APT, DNF, Scoop), PATH, updating &amp; shell completion</summary>

- <a id="npm-global-install"></a>**npm (global):** `npm install -g omniline` ([package](https://www.npmjs.com/package/omniline))
- **Homebrew (macOS / Linux):** `brew install abuhamza/tap/omniline`
- **Scoop (Windows):** `scoop install https://abuhamza.github.io/omniline/omniline.json`

**Debian / Ubuntu (APT):**

```sh
sudo mkdir -p /etc/apt/keyrings
curl -fsSL https://abuhamza.github.io/omniline/omniline.gpg | sudo tee /etc/apt/keyrings/omniline.gpg >/dev/null
echo "deb [signed-by=/etc/apt/keyrings/omniline.gpg] https://abuhamza.github.io/omniline/apt stable main" | sudo tee /etc/apt/sources.list.d/omniline.list >/dev/null
sudo apt update && sudo apt install omniline
```

**Fedora / RHEL (DNF):**

```sh
sudo curl -fsSLo /etc/yum.repos.d/omniline.repo https://abuhamza.github.io/omniline/omniline.repo
sudo dnf install omniline
```

**PATH (macOS / Linux):** If `omniline` isn't found, run `export PATH="$HOME/.local/bin:$PATH"` (Bash/Zsh) or `fish_add_path "$HOME/.local/bin"` (Fish).

<a id="updating"></a>

**Updating:** Run `omniline update` for quick/`npx` installs, or upgrade via your package manager (`brew upgrade omniline`, `apt`/`dnf`, `scoop update omniline`, `npm install -g omniline@latest`).

<a id="shell-tab-completion"></a>

**Shell completion:** Auto-configured for Bash, Zsh, Fish, and PowerShell by installers and package managers (open a new shell to load). Manual scripts live in `completions/` inside release archives.

</details>

## Set up your statusline

- **Interactive:** pick CLIs in `omniline install` (**↑/↓**, **Space**, **Enter**) and restart them. Existing host configs are backed up first.
- **Scripted:** `omniline install --cli claude --cli codex` or `--all` (add `--dry-run` to preview changes).

<a id="live-sessions"></a>

<details>
<summary>See Omniline in real sessions</summary>

**Claude Code**

![Claude Code session with Omniline showing model, Git branch and diff, tokens, and context.](docs/images/session-claude.gif)

**Codex**

![Codex session with Omniline footer showing model, Git branch and diff, tokens, and context.](docs/images/session-codex.gif)

**Antigravity**

![Antigravity session with Omniline showing model, Git branch and diff, tokens, and context.](docs/images/session-agy.gif)

**Legacy Cursor Agent**

![Legacy Cursor Agent session with Omniline showing model, Git branch and diff, and estimated context.](docs/images/session-cursor.gif)

</details>

| CLI | Integration | Telemetry |
| --- | --- | --- |
| Claude Code | Native `statusLine` | Model & effort, tokens, context, cost, rolling quotas |
| Antigravity CLI (`agy`) | Native `statusLine` | Model, agent state, cycle mode, sandbox, 4 quota buckets |
| Codex CLI | Experimental MCP provider (0.172.0) | Model & reasoning, workspace, run state, tokens, rate limits |
| Legacy Cursor Agent (`cursor-agent`) | Native `statusLine` | Model & params, estimated context, auto-run, workspace & Git |
| Gemini CLI | Pipe JSON to `omniline render --cli gemini` | Model & context from payload (no native hook) |

- **Codex:** `omniline install --cli codex` selects Omniline when unset; otherwise switch via `/statusline` → **Choose a status line provider** → **Omniline** ([setup](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/skills/src/assets/samples/create-statusline/SKILL.md)). Uses Codex theme colors and plain layout (`color_depth = "none"` under `[overrides.codex]` for monochrome); keep key widgets on row 1 for small terminals.
- **Legacy Cursor Agent:** Requires `/statusline` support (distinct from Grok Build's `agent`). Writes `~/.cursor/cli-config.json` (`CURSOR_CONFIG_DIR` / `XDG_CONFIG_HOME`). ([notes](docs/cursor-statusline.md))

## Customize

Run `omniline edit` for an interactive editor (`p` presets, `c` CLI, `a`/Space/`J`/`K` widgets, `-`/`+`/`0` width, `s` save, `q` quit), or `omniline init` for a starter config.

Config file: `~/.config/omniline/config.toml` (`%APPDATA%\omniline\config.toml` on Windows; honors `XDG_CONFIG_HOME`). See the [configuration reference](docs/configuration.md) for all keys, widget options, and [validating proposed configs](docs/configuration.md#review-a-proposed-config).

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

**Styles:** `plain`, `powerline`, `pills` · **Themes:** `catppuccin`, `tokyo-night`, `nord`, `dracula`, `gruvbox`, `ansi` · **Presets:** `default`, `compact`, `powerline`, `minimal`, `developer` · **Icons:** `nerd_fonts = true`

```sh
omniline preset list
omniline preview --preset compact --cli agy --width 50
omniline preset apply compact
omniline import ccstatusline --dry-run
```

Widgets hide when telemetry is missing. Optional `[custom.<name>]` widgets run shell commands in your workspace — review `command` and `when` before using shared presets.

## Troubleshooting and rollback

- **Diagnose:** `omniline doctor` checks config, launcher wiring, and render time (run inside a repo to test Git; never runs custom commands).
- **Antigravity hook disabled:** check `omniline doctor`, then run `/statusline enable` in Antigravity.
- **Uninstall / rollback:** `omniline uninstall --cli claude` (add `--restore-backup` to restore the latest backup; preview with `--dry-run`).
- **Capture payloads:** pipe JSON into `omniline capture --cli <cli> --output sample.json` (redacts common IDs/paths; review before sharing).

## Development

Requires stable Rust ([release workflow](docs/releasing.md)):

```sh
cargo install --locked --path .
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

## License

[MIT](LICENSE)
