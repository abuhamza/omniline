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

printf 'Installed %s in %s\n' "$version" "$install_dir"
case ":$PATH:" in
    *":$install_dir:"*) ;;
    *)
        printf 'Run this in your current shell (sh, Bash, or Zsh):\n'
        if [ "$install_dir" = "$HOME/.local/bin" ]; then
            printf '%s\n' "  export PATH=\"\$HOME/.local/bin:\$PATH\""
        else
            path_entry=$(cd -- "$install_dir" && pwd -P)
            path_entry=$(printf '%s' "$path_entry" | sed "s/'/'\\\\''/g")
            printf "  export PATH='%s':\"\$PATH\"\n" "$path_entry"
        fi
        ;;
esac
