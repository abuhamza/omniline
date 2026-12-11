# Codex rollout binding and usable context-window formula

Three Codex-specific rules limit cross-session leakage, bound rollout I/O, and keep context percentages aligned with Codex itself:

- **Explicit rollout binding only**: `load_local_session` binds to a local `$CODEX_HOME/sessions/**/*.jsonl` rollout only when the request provides an explicit session path or thread ID; it never falls back to guessing the newest rollout when multiple Codex sessions may be open. ID lookup walks `$CODEX_HOME/sessions` newest-date-first and returns the first `.jsonl` filename containing the session ID.
- **Bounded head + tail rollout reads**: `parse_codex_session_file` reads the first record (capped at `MAX_FIRST_RECORD_BYTES`, 256 KiB) to capture `session_meta`, then reads the bounded tail (`MAX_SESSION_TAIL_BYTES`, 512 KiB) so the latest `turn_context` and `token_count` stay visible after large tool outputs without scanning multi-megabyte rollouts.
- **Mirror upstream `usable_context_window`**: `CodexModelCatalog` mirrors `codex-rs/protocol/src/openai_models.rs::ModelInfo::usable_context_window` (`DEFAULT_EFFECTIVE_CONTEXT_WINDOW_PERCENT = 95`). `config.model_context_window` overrides `model.context_window` (clamped only against `model.max_context_window`), and the resolved window is scaled by `effective_context_window_percent.clamp(1, 100) / 100`.

Verified by `tests/mcp_codex.rs`.
