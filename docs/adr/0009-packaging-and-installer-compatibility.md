# Packaging, shell installer, and npm verification compatibility

Release and installer scripts preserve three non-obvious environment constraints:

- **Pre-completion release archives**: `packaging/install.sh` checks whether `completions/omniline` exists in the downloaded tarball before installing shell completions so older pinned releases that predate completions remain installable.
- **Bash login profile precedence**: Because a Bash login shell reads only the first available file among `~/.bash_profile`, `~/.bash_login`, and `~/.profile`, `packaging/install.sh` appends the completion loader to the first existing file in that order (defaulting to `~/.bash_profile` only when none exist) instead of unconditionally creating `~/.bash_profile` and shadowing `~/.profile`.
- **npm publish propagation lag and retries**: `packaging/verify-npm.sh` polls `registry.npmjs.org` up to 20 times (15s apart) and accepts `dist-tags.latest >= version`, because npm can acknowledge a publish before the version is readable and workflow retries may check an older version after a newer release exists.

Verified by `tests/packaging/install-completions.sh` and `tests/packaging/verify-npm.sh`.
