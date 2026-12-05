# omniline

One configurable terminal statusline for **Claude Code**, **Codex CLI**, **Antigravity CLI** (`agy`), and **Cursor Agent**, with a JSON renderer for **Gemini CLI**. It shows your active model, context pressure, quotas, token usage, and Git changes in one layout you can share across tools.

![omniline editor showing a three-line Antigravity preview with model, agent state, quotas, context usage, and Git worktree](https://raw.githubusercontent.com/abuhamza/omniline/main/docs/images/editor.png)

This package is a thin wrapper. On install it downloads the native binary for your platform from the matching [GitHub release](https://github.com/abuhamza/omniline/releases) and verifies its SHA-256 checksum.

## Quick start

Wire omniline into every supported CLI it detects, without a global install:

```sh
npx omniline install
```

npx runs from a temporary cache, so `install` first copies the binary to `~/.local/bin` (or `$OMNILINE_INSTALL_DIR`) and points your CLI configs there. Update that copy later with `~/.local/bin/omniline update`.

Or install globally and run it directly:

```sh
npm install -g omniline
omniline install
```

Update a global install with `npm install -g omniline@latest`.

## Common commands

```sh
omniline install --dry-run   # preview config changes, write nothing
omniline edit                # interactive layout and theme editor
omniline preview             # render your config against sample payloads
omniline doctor              # check wiring, config, and render latency
omniline uninstall           # remove the wiring or restore backups
```

## Platforms

Prebuilt binaries cover Linux x64 (static musl), Linux ARM64 (glibc 2.39 or later), macOS x64 and Apple Silicon, and Windows x64. Requires Node.js 18 or later. If your package manager skips install scripts (pnpm 10 by default, or `--ignore-scripts`), the binary is downloaded on first run instead.

Other install channels (shell installer, Homebrew, APT, DNF, Scoop, Cargo) and the full documentation are on [GitHub](https://github.com/abuhamza/omniline) and the [install page](https://abuhamza.github.io/omniline/).

## License

MIT
