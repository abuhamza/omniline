# Pre-prompt context bar placeholders

Before a session's first API call, hosts such as Claude Code (observed in Claude Code 2.1.337; `tests/fixtures/claude-payload-pre-prompt.json`) and Codex CLI may report a context window size—or neither size nor usage—with `used_percentage` and `current_usage` null. `render_unknown_context_usage` renders an empty bar labeled `–/<size>` (or `–/–` in Codex when the window size is also unknown; compact form `Ctx –`) rather than hiding the widget or displaying a misleading `0%`.

Verified by `tests/multi_cli.rs` and `tests/mcp_codex.rs`.
