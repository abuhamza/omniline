# agent-statusline: handoff

Proposed repo name: **`agent-statusline`** (one status line config and widget set, many coding-agent CLIs).

- Created: 2026-11-29
- Origin conversation: Antigravity CLI conversation ID `00000000-0000-4000-8000-000000000001`
  (transcript: `~/.gemini/antigravity-cli/brain/00000000-0000-4000-8000-000000000001/.system_generated/logs/transcript.jsonl`)
- Status: research + working prototype for `agy` only. Nothing published yet.

## What happened

The user wanted the status line in Antigravity CLI (`agy`) to look like the one in Claude Code, which is rendered by `ccstatusline` (config: `~/ccstatusline-config.json`, copied here as `reference/ccstatusline-config.json`).

1. `agy` has a Claude-Code-style `statusLine` setting in `~/.gemini/antigravity-cli/settings.json`. It runs a command, pipes session JSON on stdin and renders stdout.
2. Running `ccstatusline` directly failed in `agy`: "Invalid status JSON format" (zod `invalid_union`; log in `~/.gemini/antigravity-cli/log/`), and its API-backed widgets timed out. The cause was not investigated further. Likely the payload has nulls or fields that differ from Claude Code's schema.
3. We replaced it with a custom Python script (`prototype/statusline.py`) that mirrors the ccstatusline layout and adds `agy`-specific data. It is installed and works against a captured payload.

## `agy` payload (captured, v1.5.20)

See `reference/agy-payload-sample.json`. Notable fields:

- `model.{id,display_name,effort}`, `workspace.{current_dir,project_dir}`, `cwd`, `version`
- `context_window.{total_input_tokens,total_output_tokens,context_window_size,used_percentage,remaining_percentage,current_usage}` (`current_usage` was `null` at session start)
- `quota` keys `gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`, each `{remaining_fraction, reset_time, reset_in_seconds}`
- `agent_state`, `cycle_mode`, `sandbox.enabled`, `plan_tier`, `email`, `terminal_width`, `exceeds_200k_tokens`, `vcs.type`
- No cost, no session start time, no transcript token breakdown.

Settings shape:
```json
{ "statusLine": { "type": "command", "command": "python3 ~/.gemini/antigravity-cli/statusline.py",
                  "padding": 0, "enabled": true, "stack_with_default": false } }
```
Constraints reported in docs: throttled to once per 300 ms, 5 s timeout, disabled after 30 consecutive failures (`/statusline enable` to re-enable). `statusLine` must be an object, not a boolean.

## What the prototype does

- Line 1: model, `cycle_mode · sandbox`, agent state when not idle, git branch with ahead/behind and `(+ins,-del)` (only inside a repo), token totals.
- Line 2: the four quotas (Gemini and 3rd-party, 5h and weekly) with reset countdown, red `⚠` at 90% or more, plus a context bar with a `⚠ compact` warning at 80% or more.
- Line 3: repo name, or `repo › worktree: name` for git worktrees (this one is untested).
- Hides all git segments outside a repo.
- Verified only by piping a captured payload, never in a live `agy` session, so the ahead/behind and worktree paths are unseen.

## Research findings (unverified, from search summaries)

Check every URL before relying on it.

- Claude Code: `ccstatusline` (the user's tool), a Go/Starship-style `claude-statusline`, a Powerline one, many single-file `jq` scripts.
- `agy` community projects named in the results: `weby-homelab/antigravity-cli-statusline`, `AndyAWD/antigravity-cli-statusline` (claimed `agy plugin install`), `60ke/antigravity-statusline`, `LeanoA/agy-cli-statusline`, `wassim-azi/agy-powerline`, `dersual/my-agy-statusline`.
- Codex CLI: built-in `/statusline` picker (`tui.status_line` in `~/.codex/config.toml`) and an experimental custom provider (`tui_extensions_statusline`, via MCP server). No stdin JSON hook.
- Gemini CLI: little found. OpenCode: plugin-based.
- Gap: no tool seems to offer one config and widget set across several CLIs.

## Idea to evaluate

A multi-CLI status line: per-CLI adapters turn each payload (Claude Code, `agy`, maybe Codex) into one common model; shared widgets, themes and config; an installer writes each CLI's setting.

## Open questions and next steps

1. Verify the community repos above. Is one already good enough? Is any multi-CLI?
2. Why does `ccstatusline` reject the `agy` payload? Reproduce with `ccstatusline < reference/agy-payload-sample.json`. If it is a small schema issue, an upstream PR to `ccstatusline` (payload adapter, quota widgets) may beat a new project.
3. Decide: upstream contribution vs. new project `agent-statusline` (and in what language: Python is dependency-free, Node matches `ccstatusline`).
4. If new: define the common model, the adapter interface and the widget set. Start from `prototype/statusline.py`.
5. Test the prototype live and fix anything off (ahead/behind, worktree line, `current_usage` once populated).
6. Read the Claude Code statusline payload docs to check the common model against it.

## Files

- `prototype/statusline.py`: the working `agy` script (a copy; the live one is `~/.gemini/antigravity-cli/statusline.py`).
- `reference/ccstatusline-config.json`: the user's Claude Code layout.
- `reference/agy-payload-sample.json`: captured `agy` payload.
