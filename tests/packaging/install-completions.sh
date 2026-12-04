#!/usr/bin/env bash
set -euo pipefail

binary=$1
completion_files=$2
target=$3
installer=packaging/install.sh
version="$("$binary" --version)"
tag=v${version#omniline }
archive=omniline-$tag-$target.tar.gz
test_root=$(mktemp -d)
trap 'rm -rf -- "$test_root"' EXIT

export HOME="$test_root/user home"
export XDG_DATA_HOME="$test_root/data with 'quotes'"
export ZDOTDIR="$test_root/zsh"
export OMNILINE_INSTALL_DIR="$HOME/bin"
export OMNILINE_TEST_DOWNLOAD_DIR="$test_root/download"
unset BASH_COMPLETION_USER_DIR ENV BASH_ENV

mkdir -p "$HOME" "$ZDOTDIR" "$OMNILINE_TEST_DOWNLOAD_DIR" "$test_root/fixture" "$test_root/bin"
printf '# user bash settings\n' > "$HOME/.bashrc"
printf '# user login settings\n' > "$HOME/.profile"
printf '# user zsh settings\n' > "$ZDOTDIR/.zshrc"
cp "$binary" "$test_root/fixture/omniline"
cp -R "$completion_files" "$test_root/fixture/completions"

cat > "$test_root/bin/curl" <<'EOF'
#!/bin/sh
set -eu
while [ "$#" -gt 2 ]; do shift; done
cp "$OMNILINE_TEST_DOWNLOAD_DIR/${2##*/}" "$1"
EOF
chmod +x "$test_root/bin/curl"
export PATH="$test_root/bin:$PATH"

prepare_archive() {
    tar -C "$test_root/fixture" -czf "$OMNILINE_TEST_DOWNLOAD_DIR/$archive" "$@"
    (
        cd "$OMNILINE_TEST_DOWNLOAD_DIR"
        if command -v sha256sum >/dev/null 2>&1; then
            sha256sum "$archive"
        else
            shasum -a 256 "$archive"
        fi
    ) > "$OMNILINE_TEST_DOWNLOAD_DIR/SHA256SUMS.txt"
}

# Archives from before the completion feature stay installable.
prepare_archive omniline
sh "$installer" "$tag"
test "$("$OMNILINE_INSTALL_DIR/omniline" --version)" = "$version"
test ! -e "$XDG_DATA_HOME"
test "$(cat "$HOME/.bashrc")" = '# user bash settings'

prepare_archive omniline completions
sh "$installer" "$tag"
sh "$installer" "$tag"
test "$(grep -cFx '# Omniline Bash completion' "$HOME/.bashrc")" = 1
test "$(grep -cFx '# Omniline Bash completion' "$HOME/.profile")" = 1
test "$(head -n 1 "$HOME/.bashrc")" = '# user bash settings'
test "$(head -n 1 "$HOME/.profile")" = '# user login settings'
cmp "$completion_files/omniline" "$XDG_DATA_HOME/bash-completion/completions/omniline"
cmp "$completion_files/omniline.fish" "$XDG_DATA_HOME/fish/vendor_completions.d/omniline.fish"

export PATH="$OMNILINE_INSTALL_DIR:$PATH"
bash -ic '
    COMP_WORDS=(omniline install --cli co)
    COMP_CWORD=3
    _omniline omniline co --cli
    test "${COMPREPLY[*]}" = codex
'
if command -v zsh >/dev/null 2>&1; then
    test "$(grep -cFx '# Omniline Zsh completion' "$ZDOTDIR/.zshrc")" = 1
    test "$(head -n 1 "$ZDOTDIR/.zshrc")" = '# user zsh settings'
    zsh -ic '[[ ${_comps[omniline]} == _omniline ]]'
fi

if command -v fish >/dev/null 2>&1; then
    fish -c 'test (complete -C "omniline install --cli co") = codex'
fi
