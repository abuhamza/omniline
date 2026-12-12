# Custom shell widget and config-write safety boundaries

While enabled `[custom.<name>]` shell widgets run during normal rendering and MCP refreshes, inspection, scaffolding, and file-writing paths enforce explicit safety boundaries:

- **Opt-in presets**: `omniline init` and `omniline preset apply` refuse presets containing enabled `[custom.*]` shell commands unless `--allow-custom-commands` is passed.
- **Read-only diagnostics**: `omniline doctor` clears `live_config.custom` before running its live workspace render benchmark so diagnosing a config never executes arbitrary shell commands from the file being checked.
- **Strict workspace binding**: `src/enrich/custom.rs` always binds `cmd.current_dir(dir)` when a workspace path is supplied so nonexistent workspace paths fail cleanly instead of running commands in `omniline`'s own working directory.
- **Symlink- and permission-preserving atomic config writes**: `src/config.rs::write_file_preserving_target` resolves symlinks so symlinked dotfiles update in-place, creates temp files with `0o600` on Unix when `private_mode` or an existing file is present, and preserves existing file permissions across the atomic rename.

Verified by `tests/presets_preview.rs`, `tests/install_doctor.rs`, and `tests/custom_widgets.rs`.
