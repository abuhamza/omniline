# Host CLI detection and command quoting

Two host-CLI quirks require per-CLI rules in `omniline install`:

- **File-level detection for Gemini and Cursor**: `is_cli_detected` checks for the actual config file (`cfg.is_file()`) for Gemini CLI and Cursor Agent instead of accepting a present parent directory. `~/.gemini` is shared with Antigravity (`agy`), and `~/.cursor` is created by the Cursor desktop app even when `cursor-agent` is not installed.
- **Cursor `string-argv` quoting**: Unlike Claude Code and Antigravity (which invoke the statusline command through a shell), Cursor parses the command string with `string-argv` and spawns the executable directly. `quote_cursor_command_arg` uses single or double quotes without shell escapes and rejects paths containing both quote types.

Verified by `tests/install_doctor.rs`.
