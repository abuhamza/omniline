# Renders docs/images/demo.gif with https://github.com/charmbracelet/vhs.
#
#   cargo build --release --locked
#   PATH="$PWD/target/release:$PATH" vhs docs/demo.tape
#
# Uses built-in sample sessions and a throwaway config, so it never touches
# your real settings.

Output docs/images/demo.gif

Set Shell "bash"
Set FontSize 16
Set Width 1200
Set Height 640
Set Padding 20
Set Theme "Catppuccin Mocha"
Set TypingSpeed 40ms

Hide
Type `export XDG_CONFIG_HOME="$(mktemp -d)" XDG_CACHE_HOME="$(mktemp -d)" PS1='$ '` Enter
Type "omniline init >/dev/null" Enter
Type "clear" Enter
Show

Type "# One config. Native in Claude Code, Codex, Antigravity, and Cursor." Enter
Sleep 500ms
Type "omniline preview --cli claude --width 110" Enter
Sleep 2.5s
Type "omniline preview --cli codex --width 110" Enter
Sleep 2.5s
Type "omniline preview --preset compact --cli agy --width 60" Enter
Sleep 3s

Type "clear" Enter
Type "omniline edit" Enter
Sleep 2.5s
Type "c"
Sleep 1.5s
Type "c"
Sleep 1.5s
Type "t"
Sleep 1.5s
Type "t"
Sleep 1.5s
Type "y"
Sleep 1.5s
Type "y"
Sleep 2s
Type "q"
Sleep 500ms
