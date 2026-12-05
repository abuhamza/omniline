# Requires a signed-in Cursor Agent with /statusline support and VHS 2.0.
# From the repo root, set up the private scratch directory once:
#   cargo build --release --locked
#   bash docs/recordings/prepare.sh
# Back up your Cursor user config before launching. The CLI can save model
# preferences there even while the statusline config is isolated.
# Launch without VHS to handle sample folder trust, then quit:
#   (source /tmp/omniline-demo/environment.sh && cursor-agent)
#   (repo="$PWD" && cd /tmp/omniline-demo && vhs "$repo/docs/recordings/cursor.tape")
# Restore the user config after recording.
# Review the outputs under /tmp/omniline-demo/docs/images for private details before sharing.

Output docs/images/session-cursor.mp4
Output docs/images/session-cursor.gif

Set Shell "bash"
Set FontSize 16
Set Width 1200
Set Height 640
Set Padding 20
Set Theme "Catppuccin Mocha"
Set Framerate 15
Set TypingSpeed 28ms

Hide
Type "source /tmp/omniline-demo/environment.sh" Enter
Type "clear" Enter
Show
Sleep 1s
Type `cursor-agent "Read README.md and summarize the project in one sentence."` Enter
Sleep 14s
Hide
Ctrl+D
Sleep 400ms
Ctrl+D
Sleep 1s
