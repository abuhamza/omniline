# Cursor Agent statusline research

Cursor announced a customizable statusline for its terminal CLI on April 14, 2026. The legacy CLI is available as `agent` and `cursor-agent`. The newer Grok Build TUI uses a separate `[ui.status_line]` setting in `~/.grok/config.toml`. [Cursor release notes](https://cursor.com/changelog/04-14-26) · [Cursor installer](https://cursor.com/install) · [Grok Build migration guide](https://docs.grok.com/build/whats-new) · [Grok Build statusline docs](https://docs.grok.com/build/features/status-line)

## Native command contract

The legacy CLI loads `cli-config.json` from `CURSOR_CONFIG_DIR`, then `XDG_CONFIG_HOME/cursor`, then `~/.cursor`. It reads the top-level `statusLine` object with `type: "command"`, a command string, and optional `padding`, `updateIntervalMs`, and `timeoutMs`. The default update interval is 300 ms and the default timeout is 2,000 ms. [Cursor Agent 2026.12.02 release package][cursor-package]

The command runs in the current workspace. Cursor splits the command with `string-argv` and launches it directly, with no shell. Quoting the entire executable path preserves spaces and literal backslashes. Shell escapes and adjacent quoted fragments do not combine into one argument. Cursor expands a leading `~/` on the executable path, passes one JSON object on stdin, and consumes stdout as the statusline. [Cursor Agent 2026.12.02 release package][cursor-package]

The Unix installer creates both launcher names as symlinks. The Windows installer copies the launchers supplied by the release package and creates the `agent` name for each available `.exe`, `.cmd`, and `.ps1`. The migration guide documents a channel switch that can point the `agent` launcher at Grok Build. [Cursor Unix installer](https://cursor.com/install) · [Cursor Windows installer](https://cursor.com/install?win32=true) · [Grok Build migration guide](https://docs.grok.com/build/whats-new)

## Payload mapping

| Cursor fields | Meaning for Omniline |
| --- | --- |
| `model.id`, `model.display_name`, `model.param_summary` | Model ID, name, and optional formatted model settings such as `(Thinking)` |
| `workspace.current_dir`, `cwd` | Current directory for workspace and Git widgets |
| `workspace.project_dir` | Cursor's per-workspace storage directory |
| `render_width_chars` | Usable character columns after the built-in four-column inset |
| `autorun` | Whether Cursor is in auto-run mode |
| `context_window.context_window_size`, `used_percentage` | Context window size and usage. Either can be `null`. |
| `context_window.total_input_tokens` | Estimated occupied context, computed from window size and usage percentage |
| `context_window.current_usage` | Last request's token counts, including separate cache read and cache creation counts, or `null` |
| `context_window.total_output_tokens` | Running output-token count when Cursor receives usage data |
| `transcript_path`, `version` | Local transcript path and Cursor CLI version |

The installer passes `render --cli cursor` to select the adapter explicitly. Automatic installation looks for a `cursor-agent` launcher or `cli-config.json`, since `agent` can point at Grok Build. Cursor's `total_input_tokens` estimate represents current context occupancy. Omniline shows that estimate in the context widget and omits the cumulative token widget. The payload also carries no rate limit or cost fields. [Cursor Agent 2026.12.02 release package][cursor-package] · [Grok Build migration guide](https://docs.grok.com/build/whats-new)

## Verification

The inspected first-party Linux x64 build reports `2026.12.02-8b70b6c`. Its release archive has SHA-256 `bdc477a892e6547e905cf4b3bbaca5fcd2c5883f60bff15af97eeb7a740d3553`. The compiled `index.js` contains `cursor-config/dist/paths.js` and the command configuration schema. `7000.index.js` contains the statusline payload builder and `use-status-line.ts`. [Cursor Agent 2026.12.02 release package][cursor-package]

Starting Cursor in isolated Linux homes confirmed that the CLI reads and preserves the command configuration at all three locations, including when both environment overrides are set. The CLI then requires sign-in. A separate smoke test used the bundled `string-argv` parser and Cursor's subprocess contract to execute the generated hook using a binary path with spaces, an apostrophe, and a dollar sign. It read fixture JSON from stdin and returned the model, context usage, auto-run state, and a real Git branch from the test workspace. An authenticated TUI run is required to observe an actual refresh and visual rendering.

[cursor-package]: https://downloads.cursor.com/lab/2026.12.02-8b70b6c/linux/x64/agent-cli-package.tar.gz
