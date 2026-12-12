# Cross-CLI token accounting and context-warning rules

Host CLIs disagree on how they report active context tokens and compact warnings, so each adapter normalizes its payload rather than sharing one formula:

- **Active context (`active_tokens_override`)**: Claude Code and Antigravity exclude cached tokens from `current_input_tokens`, so `ContextWindow` sums input + cache-read + cache-creation tokens. Codex's `input_tokens` already includes `cached_input_tokens`, and Cursor's `total_input_tokens` is a context-occupancy estimate rather than cumulative spend, so both populate `active_tokens_override` directly to avoid double-counting.
- **Cursor `tokens` widget**: Because Cursor's payload carries no cumulative input/output token totals, `render_tokens` hides the `tokens` widget for Cursor.
- **Claude `exceeds_200k_tokens`**: Claude Code emits `exceeds_200k_tokens` as an absolute 200k-token threshold even on 1M-token windows. The Claude adapter ignores that flag (`exceeds_200k_tokens: false`) and relies on `ContextWindow::effective_used_percentage` (host `used_percentage`, or derived from token counts when absent) against `warn_threshold`, while Antigravity and Gemini still honor `exceeds_200k_tokens`.

Verified by `tests/render_agy.rs` and `tests/multi_cli.rs`.
