#!/bin/sh
set -eu

repo_url=https://github.com/abuhamza/omniline
install_dir=${OMNILINE_INSTALL_DIR:-"$HOME/.local/bin"}

fail() {
    printf 'omniline installer: %s\n' "$*" >&2
    exit 1
}

fetch() {
    curl --proto '=https' --proto-redir '=https' -fsSL "$@"
}

shell_quote() {
    printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}

add_profile_loader() {
    if [ -f "$1" ] && grep -Fxq "$2" "$1"; then
        return
    fi
    mkdir -p -- "$(dirname -- "$1")"
    printf '\n%s\n%s\n' "$2" "$3" >> "$1"
}

install_completions() {
    # Older pinned releases predate the completion files.
    if ! tar -tzf "$tmp_dir/$archive" | grep -Fx 'completions/omniline' >/dev/null; then
        return
    fi
    tar -xzf "$tmp_dir/$archive" -C "$tmp_dir" \
        completions/omniline completions/_omniline completions/omniline.fish

    data_dir=${XDG_DATA_HOME:-"$HOME/.local/share"}
    bash_dir=${BASH_COMPLETION_USER_DIR:-"$data_dir/bash-completion"}/completions
    zsh_dir=$data_dir/omniline/completions
    fish_dir=$data_dir/fish/vendor_completions.d
    mkdir -p -- "$bash_dir" "$zsh_dir" "$fish_dir"
    install -m 644 "$tmp_dir/completions/omniline" "$bash_dir/omniline"
    install -m 644 "$tmp_dir/completions/_omniline" "$zsh_dir/_omniline"
    install -m 644 "$tmp_dir/completions/omniline.fish" "$fish_dir/omniline.fish"

    if command -v bash >/dev/null 2>&1; then
        bash_script=$(shell_quote "$bash_dir/omniline")
        bash_loader="if [ -n \"\${BASH_VERSION:-}\" ] && [ -r $bash_script ]; then . $bash_script; fi"
        add_profile_loader "$HOME/.bashrc" '# Omniline Bash completion' "$bash_loader"
        # A Bash login shell reads only the first available login profile.
        bash_profile=$HOME/.bash_profile
        for profile in "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile"; do
            if [ -f "$profile" ]; then
                bash_profile=$profile
                break
            fi
        done
        add_profile_loader "$bash_profile" '# Omniline Bash completion' "$bash_loader"
    fi
    if command -v zsh >/dev/null 2>&1; then
        zsh_script=$(shell_quote "$zsh_dir/_omniline")
        zsh_loader="if [ -r $zsh_script ]; then
    if ! whence compdef >/dev/null 2>&1; then
        autoload -Uz compinit
        compinit
    fi
    . $zsh_script
fi"
        add_profile_loader "${ZDOTDIR:-"$HOME"}/.zshrc" '# Omniline Zsh completion' "$zsh_loader"
    fi
}

[ "$#" -le 1 ] || fail "usage: install.sh [vX.Y.Z]"

os=$(uname -s)
arch=$(uname -m)
case "$os:$arch" in
    Darwin:arm64|Darwin:aarch64) target=aarch64-apple-darwin ;;
    Darwin:x86_64) target=x86_64-apple-darwin ;;
    Linux:x86_64|Linux:amd64) target=x86_64-unknown-linux-musl ;;
    Linux:aarch64|Linux:arm64) target=aarch64-unknown-linux-gnu ;;
    *) fail "no supported shell install for $os ($arch); see $repo_url/releases/latest" ;;
esac

if [ "$#" -eq 1 ]; then
    tag=v${1#v}
elif [ -n "${OMNILINE_VERSION:-}" ]; then
    tag=v${OMNILINE_VERSION#v}
else
    latest=$(fetch -o /dev/null -w '%{url_effective}' "$repo_url/releases/latest")
    tag=${latest#"$repo_url/releases/tag/"}
fi
printf '%s\n' "$tag" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$' ||
    fail "expected a stable release tag such as v0.1.0"

archive=omniline-$tag-$target.tar.gz
release_url=$repo_url/releases/download/$tag
tmp_dir=$(mktemp -d)
staged_binary=
trap 'rm -rf -- "$tmp_dir"; if [ -n "$staged_binary" ]; then rm -f -- "$staged_binary"; fi' EXIT
trap 'exit 1' HUP INT TERM

fetch -o "$tmp_dir/$archive" "$release_url/$archive"
fetch -o "$tmp_dir/SHA256SUMS.txt" "$release_url/SHA256SUMS.txt"
expected=$(awk -v file="$archive" '$2 == file { hash = $1; matches++ } END { if (matches == 1) print hash; else exit 1 }' "$tmp_dir/SHA256SUMS.txt") ||
    fail "expected one checksum for $archive"

if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$tmp_dir/$archive")
elif command -v shasum >/dev/null 2>&1; then
    actual=$(shasum -a 256 "$tmp_dir/$archive")
else
    fail "sha256sum or shasum is required"
fi
[ "$expected" = "${actual%% *}" ] || fail "checksum mismatch for $archive"

tar -xzf "$tmp_dir/$archive" -C "$tmp_dir" omniline
version=$("$tmp_dir/omniline" --version) ||
    fail "the downloaded binary could not run on this system (Linux ARM64 requires glibc 2.39 or later)"
[ "$version" = "omniline ${tag#v}" ] || fail "downloaded binary reported an unexpected version"

mkdir -p -- "$install_dir"
[ ! -d "$install_dir/omniline" ] || fail "$install_dir/omniline is a directory"
staged_binary=$(mktemp "$install_dir/.omniline.XXXXXX")
install -m 755 "$tmp_dir/omniline" "$staged_binary"
mv -f -- "$staged_binary" "$install_dir/omniline"
install_completions

printf 'Installed %s in %s\n' "$version" "$install_dir"
case ":$PATH:" in
    *":$install_dir:"*) ;;
    *)
        printf 'Run this in your current shell (sh, Bash, or Zsh):\n'
        if [ "$install_dir" = "$HOME/.local/bin" ]; then
            printf '%s\n' "  export PATH=\"\$HOME/.local/bin:\$PATH\""
        else
            path_entry=$(cd -- "$install_dir" && pwd -P)
            printf "  export PATH=%s:\"\$PATH\"\n" "$(shell_quote "$path_entry")"
        fi
        ;;
esac
