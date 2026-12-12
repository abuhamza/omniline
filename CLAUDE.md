# omniline

Unified Rust statusline for Claude Code, Antigravity (`agy`), Gemini CLI, and Codex CLI.

## Agent skills

### Issue tracker

GitHub Issues via `gh` CLI for creating, reading, labelling, closing, and wayfinding specs and tickets. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`) mapped 1:1 to GitHub labels. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout (`CONTEXT.md` and `docs/adr/` at repo root); consult before exploring for glossary vocabulary and ADR alignment. See `docs/agents/domain.md`.

### Code comments

Rust sources (`src/`, `tests/`, `examples/`, `build.rs`) ban non-`SAFETY:` comments via `tests/no_comments.rs` and `.comment-ratchet.json` (CI blocks baseline increases against the base branch). Move non-obvious decisions into `docs/adr/`, file issues for workarounds, or follow `.agents/skills/delete-comment/SKILL.md` (`/delete-comment`).
