# Codex MCP single-worker staged background updates

The Codex stdio MCP server (`src/mcp/`) runs one sequential background worker and enforces strict JSON-RPC framing and validation rules:

- **Ordered cache invalidation**: Because the single worker publishes `Update::Config` before any `Update::Session` or `Update::Workspace` computed from that config, clearing the view cache on `Update::Config` cannot race with stale in-flight results.
- **Two-phase publishing per refresh**: Within a single refresh, the worker emits `Update::Session` immediately after reading the local rollout and before running workspace enrichment, so a slow Git or custom-command probe does not delay rollout telemetry for that refresh (subsequent queued refreshes still wait on the single worker).
- **Fail-closed framing**: When an incoming `Content-Length` exceeds `MAX_FRAME_BYTES`, `read_frame` returns a fatal error and closes the stream rather than attempting to skip an untrusted body, preventing stream desynchronization and unbounded reads.
- **Envelope validation before notification suppression**: `handle_message` validates `jsonrpc == "2.0"` and a non-empty `method` before treating an ID-less message as a notification, so malformed ID-less payloads receive `-32600` while valid notifications receive no response.

Verified by `tests/mcp_codex.rs`.
