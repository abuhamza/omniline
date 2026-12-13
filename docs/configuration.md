# Configuration reference

Omniline reads one TOML file:

- macOS and Linux: `~/.config/omniline/config.toml`, or `$XDG_CONFIG_HOME/omniline/config.toml` when `XDG_CONFIG_HOME` is set.
- Windows: `%APPDATA%\omniline\config.toml`.

Most commands also take `--config <path>` to use a different file. `omniline init` writes the default preset; `omniline edit` changes the file interactively; `omniline doctor` checks that it parses.

Every key is optional. A missing key keeps its default, and unknown keys are ignored. Without any config file, Omniline uses the defaults in the tables below; note that `omniline init` writes the `default` preset, which sets `theme = "catppuccin"`.

### Review a proposed config

Give your coding assistant this reference and ask for a candidate TOML file alongside your existing config. Ask it to keep your comments and unrelated settings, then check the candidate before applying the diff:

```sh
omniline config validate --config candidate.toml --json
omniline preview --config candidate.toml --cli claude --width 50
omniline preview --config candidate.toml --cli codex --width 90
```

Validation reports unknown keys, widget names, CLI overrides, and file or type errors. JSON results contain `ok`, `using_defaults`, and a list of diagnostics with `code`, `path`, and `message`. TOML errors include one-based `line` and `column` when the parser identifies a source position. A missing default config is valid and sets `using_defaults` to true. An invalid or unreadable file, including a missing file passed explicitly with `--config`, exits with status one. A recognized widget can still hide when the selected CLI lacks its telemetry. Validation and sample previews read the file without applying it or running custom widget commands. Review the diff before replacing your live config.

```toml
theme = "catppuccin"
style = "pills"
color_depth = "auto"
nerd_fonts = false
separator = " | "
git_cache_ttl_seconds = 5

lines = [
  ["model", "mode", "agent_state", "git_branch", "git_diff", "tokens"],
  ["quota", "cost", "session_clock", "context_bar"],
  ["repo"],
]

[widgets.context_bar]
warn_threshold = 80.0

[overrides.codex]
lines = [["model", "context_bar", "git_branch"]]

[custom.k8s]
command = "kubectl config current-context"
ttl_seconds = 30
```

## Top-level keys

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `theme` | string | `"ansi"` | Color palette: `catppuccin`, `tokyo-night`, `nord`, `dracula`, `gruvbox`, or `ansi`. |
| `style` | string | `"plain"` | Segment style: `plain` (text joined by `separator`), `powerline`, or `pills`. On a terminal too narrow for the chrome, Omniline falls back to `plain`. |
| `color_depth` | string | `"auto"` | `auto`, `truecolor` (aliases `24bit`, `rgb`), `ansi256` (alias `256`), `ansi16` (alias `16`), or `none`. See [Color depth](#color-depth). |
| `nerd_fonts` | bool | `false` | Use Nerd Font glyphs for branch, clock, cache, and warning icons. Leave off unless your terminal font includes them. |
| `separator` | string | `" \| "` | Text between segments in the `plain` style. |
| `git_cache_ttl_seconds` | integer | `5` | How long Git results are cached per working directory, so renders don't run Git every time. |
| `lines` | array of arrays of strings | three lines, shown above | One inner array per statusline row, each listing widget names in display order. Rows whose widgets all hide are skipped. |
| `widgets` | table | | Per-widget options: `[widgets.<name>]`. See [Widgets](#widgets). |
| `overrides` | table | | Per-CLI changes: `[overrides.<cli>]`. See [Per-CLI overrides](#per-cli-overrides). |
| `custom` | table | | Your own shell-command widgets: `[custom.<name>]`. See [Custom widgets](#custom-widgets). |

### Color depth

With `color_depth = "auto"`, Omniline picks:

1. no color when `NO_COLOR` is set to a non-empty value, or when `TERM=dumb`;
2. 16 colors for the `ansi` theme;
3. truecolor when `COLORTERM` contains `truecolor` or `24bit`, or `TERM` contains `truecolor` or `direct`;
4. 256 colors when `TERM` contains `256color`;
5. 16 colors otherwise.

The Codex footer uses Codex's own theme colors. Set `color_depth = "none"` under `[overrides.codex]` for monochrome there.

## Widgets

Widgets hide when their data is missing, so one layout works across CLIs. Every widget accepts these options under `[widgets.<name>]`:

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `disabled` | bool | `false` | Hide the widget even when it is listed in `lines`. |
| `color` | string | per widget | Text color: `cyan`, `magenta` (or `purple`), `yellow`, `gray` (or `grey`, `brightblack`, `dim`), `green`, `red`, `blue`, `white`, or `default`. An unknown name keeps the widget's default. Some parts, such as warnings, keep fixed colors. |

### Narrow terminals

When the CLI reports the terminal width (or `COLUMNS` is set), each row is fitted to it in three steps:

1. Widgets with a compact form switch to it, lowest priority first.
2. The lowest-priority widgets are dropped until the row fits or one widget remains.
3. That last widget is truncated.

On equal priority, the rightmost widget goes first. The **Priority** shown for each widget below is that ranking: higher stays longer.

For example, Claude Code's sample session with `lines = [["model", "context_bar", "tokens", "cost", "session_clock"]]`:

```text
160 columns: Claude Opus 4.6 (high) | Context: [█████████░░░░░░░] 108.0k/200.0k (54%) | ↓132.0k ↑14.2k ⚡38.0k | $1.42 | ⏱ 14m
 40 columns: Claude Opus 4.6 | Ctx 54% | $1.42
```

Try your own layout with `omniline preview --cli <cli> --width <columns>`.

### Data sources at a glance

A dash means the CLI does not report that data, so the widget hides there. The [README](../README.md#set-up-your-statusline) describes each integration.

| Widget | Claude Code | Antigravity | Codex CLI | Cursor Agent | Gemini (piped JSON) |
| --- | --- | --- | --- | --- | --- |
| `model` | yes | yes | yes | yes | yes |
| `mode` | – | yes | when reported | yes | – |
| `agent_state` | – | yes | yes | – | – |
| `tokens` | yes | yes | yes | – | when the payload has token totals |
| `context_bar` | yes | yes | yes | estimate | when the payload has the window size or context usage |
| `quota` | when Claude reports rate limits | yes | when Codex reports rate limits | – | – |
| `cost` | yes | – | when reported | – | – |
| `session_clock` | yes | from the session transcript | yes | from the session transcript | when the payload has session timing or a transcript |
| `cli` | yes | yes | yes | yes | yes |
| `git_branch`, `git_diff`, `repo`, `worktree`, `cwd` | local Git and working directory, for every CLI |

### `model`

Active model, with the reasoning effort in parentheses when the CLI reports one. Compact form drops the effort. Priority 100. Default color cyan.

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `show_effort` | bool | `true` | Append the reasoning effort, unless the model name already contains it. |

### `context_bar`

Context window meter: `Context: [█████████░░░░░░░] 108.0k/200.0k (54%)`. The fill and percentage come from the CLI's own figure, which Claude Code and Antigravity measure against the auto-compaction limit rather than the model's window. The token fraction is shown only when it agrees with that percentage: Antigravity's exact limit replaces the model window (`18.9k/512.0k (4%)`), and when the limit cannot be recovered the size is dropped (`48.8k (12%)`). The bar turns yellow at 50% and red at `warn_threshold`. At or past `warn_threshold`, or past 200k tokens when piped Gemini JSON flags it, it adds `compact_label`. Compact form: `Ctx 54%`. Before the first request, when usage is not yet reported (Claude Code and Codex CLI), it shows `Context: [░░░░░░░░░░░░░░░░] –/1.0M` (or `–/–` in Codex when the model window size is unknown; compact: `Ctx –`) rather than hiding or showing a misleading 0%. Priority 95. Default color blue. Cursor supplies an estimate.

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `width` | integer | `16` | Bar width in cells (minimum 1). |
| `warn_threshold` | float | `80.0` | Percentage at which the bar turns red and the warning appears. |
| `compact_label` | string | `"⚠ compact"` | Warning text. Set `""` to show no text. With `nerd_fonts`, the default uses the Nerd Font warning glyph. |

### `quota`

One segment per rolling quota bucket: label, used percentage, and time until reset, such as `5h 58% ↻4h00m ▲pace`. A bucket whose reset time has passed shows `reset` instead of a stale percentage. Compact form keeps the label and percentage. Priority 90 for the first bucket, 4 less for each later one. Default label color white.

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `warn_threshold` | float | `90.0` | Used percentage at which a warning icon appears. |
| `resets_soon_seconds` | integer | `1800` | While warning, add `(resets soon)` when the reset is this close. |
| `pacing_enabled` | bool | `true` | Mark buckets you are using faster than the window elapses. |
| `pacing_ratio_threshold` | float | `1.25` | Mark when usage is at least this multiple of elapsed time (red at 2×). |
| `pacing_min_used` | float | `15.0` | Ignore pacing below this used percentage. |
| `pacing_margin` | float | `10.0` | Ignore pacing unless usage is at least this many points ahead of elapsed time. |
| `pace_label` | string | `"▲pace"` | Pacing marker. Set `""` to hide it. |

### `cli`

The CLI rendering the line, such as `[claude]`. Useful when several CLIs share one layout. Priority 85. Default color depends on the CLI.

No extra options.

### `git_branch`

Current branch, such as `⎇ main`, plus `↑N` and `↓N` when ahead of or behind its upstream. Compact form drops the counts. Priority 80. Default color magenta.

No extra options.

### `cost`

Session cost in USD, such as `$0.42`. Priority 75. Default color green.

No extra options.

### `agent_state`

Agent state, such as `● Executing`. Priority 70. Default color yellow.

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `hide_when_idle` | bool | `true` | Hide the widget while the state is `idle`. |

### `repo`

Repository name, followed by `› worktree: <name>` inside a linked worktree. Compact form: `<repo> › <worktree>`. Priority 65. Default color white.

No extra options.

### `cwd`

Working directory, with your home directory shown as `~`. Compact form shows only the last directory. Priority 65. Default color cyan.

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `fish_style` | bool | `true` | Shorten parent directories to their first letter, as Fish does: `~/W/omniline`. |

### `git_diff`

Uncommitted changes against `HEAD`: `(+42,-9)` for line changes, `?3` when only untracked files are new, or `*` for other changes such as a mode change. Hidden in a clean tree. Priority 60. Default color yellow.

No extra options.

### `tokens`

Input and output tokens as the CLI reports them, plus cached reads when present: `↓132.0k ↑14.2k ⚡38.0k`. Claude Code and Antigravity report the tokens in the current context and the latest response, not session totals; Codex CLI reports session totals. Compact form drops the cache count. Hidden on Cursor Agent, whose payload carries only a context estimate. Priority 50. Default color blue.

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `show_cache` | bool | `true` | Show cache-read tokens. |

### `mode`

Session mode: Antigravity's cycle mode, Cursor's `auto-run`, and `sandbox` when sandboxing is on, joined with `·`. Priority 40. Default color gray.

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `show_sandbox` | bool | `true` | Include `sandbox` when the CLI reports sandboxing on. |

### `session_clock`

Elapsed session time, such as `⏱ 14m`, from the duration the CLI reports or the start of the session transcript. In Codex CLI, the clock starts with the first statusline request when session timing is unavailable. Priority 35. Default color gray.

No extra options.

### `worktree`

Linked worktree name, `worktree: <name>`. Hidden in the main checkout. Compact form drops the `worktree:` prefix. Priority 30. Default color magenta. `repo` already includes the worktree, so use one or the other.

No extra options.

## Per-CLI overrides

`[overrides.<cli>]` changes the configuration for one CLI. `<cli>` is `claude`, `agy`, `codex`, `cursor`, or `gemini`. Any top-level key or widget option can appear inside it.

```toml
[overrides.agy]
lines = [["model", "mode", "agent_state"], ["quota", "context_bar"]]

[overrides.agy.widgets.quota]
warn_threshold = 80.0
```

Tables merge key by key, and everything else replaces the base value: an override's `lines` replaces the whole layout. Overrides cannot contain further overrides. `omniline doctor` and `omniline preview --cli <cli>` report an override that does not parse.

## Custom widgets

A custom widget shows the first line of a shell command's output. Define it under `[custom.<name>]`, then list it in `lines` as `"custom.<name>"`, or as `"<name>"` when that name is not a built-in widget.

```toml
lines = [["model", "git_branch", "custom.k8s"]]

[custom.k8s]
command = "kubectl config current-context"
when = "test -f ~/.kube/config && echo true"
prefix = "⎈ "
ttl_seconds = 30
```

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `command` | string | `""` | Command to run. An empty command shows nothing. |
| `when` | string | none | Optional condition command. The widget hides when it fails or prints `false` or `0`. |
| `ttl_seconds` | integer | `30` | How long the result is cached for each working directory. `0` runs the command on every render. |
| `timeout_ms` | integer | `500` | Time limit for each command, clamped to 20–5000 ms. A command that times out shows nothing. |
| `prefix` | string | none | Text before the output. |
| `suffix` | string | none | Text after the output. |
| `color` | string | `"cyan"` | Same color names as built-in widgets. |
| `priority` | integer | `45` | Ranking for [narrow terminals](#narrow-terminals), 0–255. |
| `disabled` | bool | `false` | Skip the widget without removing it. |

Commands run through `sh -c` (on Windows, `cmd /C`) in the session's working directory, with your permissions. Omniline keeps the first non-empty line of output, strips control characters, and reads at most 4 KiB. Only widgets listed in `lines` run.

Custom commands run with your permissions, so review them before using a shared preset. `omniline init --preset` and `omniline preset apply` refuse a preset with enabled custom commands unless you pass `--allow-custom-commands`. `omniline doctor` never runs custom commands when it measures render time.

## Presets

`omniline preset list` lists the built-in layouts: `default`, `compact`, `powerline`, `minimal`, and `developer`. A preset is an ordinary config file, so a shared preset uses the keys on this page.

```sh
omniline preview --preset compact --width 60   # try a preset without saving
omniline preset apply compact                   # replace your config with it
omniline preset apply ./team.toml               # apply a preset file
```

`omniline import ccstatusline` converts a ccstatusline configuration into these keys.
