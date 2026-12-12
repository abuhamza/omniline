# Self-relocating npx install, npm launcher fallback, and binary swap

Running `omniline` via `npx` or npm exposes two package-manager constraints handled across `packaging/npm/bin/omniline.js` and `src/install/npx.rs`:

- **Native binary owns npm specifics; launcher fetches on skipped lifecycle scripts**: `packaging/npm/bin/omniline.js` delegates install relocation and update guidance to the native binary. Because some package managers skip lifecycle scripts (pnpm 10 defaults, `--ignore-scripts`, some bun setups) and leave `vendor/` empty, the launcher invokes `scripts/postinstall.js` on demand when the native binary is missing.
- **Stable relocation directory**: When `omniline install` runs from an ephemeral `npx` cache, it copies the binary to `$OMNILINE_INSTALL_DIR` or `~/.local/bin`—matching `install.sh` and `install.ps1` so `omniline update` can later self-update it.
- **No downgrades**: `ensure_stable_copy` returns early without copying (or sweeping `.old` backups) when the target already holds the same or a newer `omniline` version, preventing a stale `npx` cache from downgrading a working install.
- **Rename-aside swap**: On both Unix and Windows, `replace_binary` stages the copy beside the target, renames any existing binary aside to `*.old`, and renames the staged file into place (with a best-effort restore of the backup if the final rename fails). Windows refuses to overwrite a running executable (such as the Codex MCP server) but allows renaming it; deleting the `.old` file is best-effort and locked leftovers are swept on the next replacement attempt.

Verified by `tests/install_doctor.rs` and `tests/update.rs`.
