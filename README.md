# omniline

[![CI](https://github.com/abuhamza/omniline/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/abuhamza/omniline/actions/workflows/ci.yml)

**Keep your model, context, and Git worktree in view when you switch coding agents.** Omniline shares one statusline layout across **Claude Code**, **Codex CLI**, **Antigravity CLI**, and **legacy Cursor Agent**. It shows rolling quota and reset timing when your CLI provides them. Gemini CLI can render from piped JSON.

[Install Omniline](#install) · [See it in real sessions](#live-sessions)

![Claude Code and Codex summarize a sample app in the cart and totals Git worktrees. Both statuslines show the active model, context usage, and worktree. The cart pane narrows to 50 columns and keeps all three visible.](docs/images/session-worktrees.gif)

Live Claude Code and Codex sessions in two Git worktrees using one `config.toml`. [Recording setup](docs/recordings/worktrees.tape)

<details>
<summary>Preview and editor demo</summary>

![Omniline previews one configuration for Claude Code and Codex, then shows a compact Antigravity layout at 60 columns. The editor switches the sample CLI, theme, and segment style and displays each change in the preview.](docs/images/demo.gif)

`omniline preview` and `omniline edit` with built-in sample sessions. Re-record with `vhs docs/demo.tape`.

</details>

## Install

**With Node.js 18 or later**, download the prebuilt binary and choose which installed CLIs to set up:

```sh
npx omniline install
```

The installer copies the binary to `~/.local/bin` or `$OMNILINE_INSTALL_DIR` so CLI hooks survive an npm cache cleanup. Update that copy with `omniline update`.

**macOS or Linux**, install the binary and then choose your CLIs:

```sh
curl -fsSL https://abuhamza.github.io/omniline/install.sh | sh
```

Run `omniline install` once the installer finishes. If Bash or Zsh cannot find it, run `export PATH="$HOME/.local/bin:$PATH"`. In Fish, use `fish_add_path "$HOME/.local/bin"`.

**Windows**, install the binary in PowerShell, reopen the shell if needed, then choose your CLIs:

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://abuhamza.github.io/omniline/install.ps1 | iex"
```

Run `omniline install` in the new shell.

All three paths verify the binary archive's SHA-256 checksum. Prebuilt Linux ARM64 binaries require glibc 2.39 or later. [Other install channels](#other-install-channels) cover Homebrew, APT, DNF, Scoop, and global npm. Git is optional and enables the workspace widgets.

## Set up your statusline

1. In the install picker, use **↑/↓** to move, **Space** to select your CLIs, and **Enter** to install. Omniline backs up existing host settings before changing a hook.
2. Restart each selected CLI. The statusline uses built-in defaults until you [customize it](#customize).

For scripted setup, use repeatable flags such as `omniline install --cli claude --cli codex` or use `--all` for all detected hosts. Add `--dry-run` to see which settings would change.

<a id="live-sessions"></a>

<details>
<summary>See Omniline in real sessions</summary>

**Claude Code**

![Claude Code summarizes the sample app README. Omniline shows the model, Git branch and diff, token usage, and context below the prompt.](docs/images/session-claude.gif)

**Codex**

![Codex summarizes the sample app README. The Omniline footer shows the model, Git branch and diff, token usage, and context.](docs/images/session-codex.gif)

**Antigravity**

![Antigravity summarizes the sample app README. Omniline shows the model, Git branch and diff, token usage, and context below the prompt.](docs/images/session-agy.gif)

**Legacy Cursor Agent**

![Cursor Agent summarizes the sample app README. Omniline shows the model, Git branch and diff, and estimated context usage below the prompt.](docs/images/session-cursor.gif)

</details>

| CLI | Integration | Telemetry examples |
| --- | --- | --- |
| Claude Code | Native `statusLine` command | Model and effort, token totals, context, session cost, rolling quotas when Claude reports them |
| Antigravity CLI (`agy`) | Native `statusLine` command | Model, agent state, cycle mode, sandbox state, four quota buckets |
| Codex CLI | Experimental MCP provider, verified with 0.172.0 | Model and reasoning, workspace, run state, token usage and rate limits when available |
| Legacy Cursor Agent (`cursor-agent`) | Native `statusLine` command | Model and parameters, estimated context usage, auto-run, workspace and local Git |
| Gemini CLI | Pipe compatible JSON into `omniline render --cli gemini` | Model and context from the supplied payload. Stock Gemini CLI has no native command hook for Omniline. |

For **Codex**, `omniline install --cli codex` selects Omniline when the provider setting is unset. Restart Codex to load it. If you already chose a provider or the built-in footer, use `/statusline` → **Choose a status line provider** → **Omniline** to switch. `omniline doctor` reports both registration and your saved selection. [Codex provider setup](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/skills/src/assets/samples/create-statusline/SKILL.md)

The Codex footer uses Codex theme colors and follows your configured rows within the space Codex allocates. Keep your essential widgets on the first row for inline or small terminals. The Codex footer uses the plain segment layout. Set `color_depth = "none"` under `[overrides.codex]` for monochrome.

For **legacy Cursor Agent**, use a version that includes `/statusline`. The `agent` launcher can also point to Grok Build, which uses a separate statusline integration. Omniline writes to `~/.cursor/cli-config.json` by default and follows `CURSOR_CONFIG_DIR` and `XDG_CONFIG_HOME`. [Cursor Agent statusline research](docs/cursor-statusline.md)

## Other install channels

### npm global install

```sh
npm install -g omniline
```

The [npm package](https://www.npmjs.com/package/omniline) downloads the matching release binary and verifies its SHA-256 checksum. Update with `npm install -g omniline@latest`.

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

## Updating

- **Quick install (macOS, Linux, Windows):** run `omniline update` (keeps your config and CLI hooks intact).
- **Homebrew:** `brew upgrade omniline`
- **APT / DNF:** `sudo apt update && sudo apt upgrade` or `sudo dnf upgrade omniline`
- **Scoop:** `scoop update omniline`
- **npm:** `npm install -g omniline@latest` for a global install; a copy set up by `npx omniline install` updates with `omniline update`.

## Shell tab completion

Homebrew, APT, DNF, and the macOS and Linux shell installer set up Tab completion for Bash, Zsh, and Fish. The PowerShell installer and Scoop set it up for PowerShell. Type `omniline install --cli co` and press Tab to complete `codex` in Bash, Zsh, or Fish.

Open a new shell if your current session has already loaded its completion configuration. Package-manager installs use the shell's standard completion directories. The one-line installers add a small loader to the applicable shell startup files when needed. Release archives also include the scripts in `completions/` for manual installs.

## Customize

Run `omniline edit` to try presets and save your layout. Run `omniline preview --width 80` to compare sample sessions or `omniline init` to write a starter config for direct editing.

If you're editing TOML directly or with an assistant, [validate and preview a candidate config](docs/configuration.md#review-a-proposed-config) before applying it.

The default config lives at `~/.config/omniline/config.toml` on macOS and Linux, or `%APPDATA%\omniline\config.toml` on Windows. Set `XDG_CONFIG_HOME` to use a different config root. Widgets hide when their telemetry is unavailable, and previews can simulate narrower terminal widths. The [configuration reference](docs/configuration.md) lists every key, widget option, and default.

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

Inside `edit`, press `p` to cycle presets, `c` to switch the sample CLI, and `s` to save. The preview fits your pane. Use `-` and `+` to simulate another width and `0` to fit the pane again. Press `a` to add a widget, Space to toggle it, and `J` or `K` to reorder it. Press `q` to exit and discard unsaved edits.

Built-in widgets use telemetry supplied by your CLI and local Git or session data. Optional `[custom.<name>]` widgets run shell commands with your permissions in the session workspace. Review `command` and `when` before allowing commands in a shared preset.

## Troubleshooting and rollback

- Run `omniline doctor` to check config parsing and launcher wiring, and to time a live render in the current directory. Run it inside a project to include Git. Doctor never runs custom widget commands.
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
