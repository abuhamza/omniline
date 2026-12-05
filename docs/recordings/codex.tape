# Requires an existing signed-in Codex account and VHS 2.0.
# From the repo root, set up the private scratch directory once:
#   cargo build --release --locked
#   bash docs/recordings/prepare.sh
# Launch once without VHS to handle the sample folder trust prompt, then quit:
#   (source /tmp/omniline-demo/environment.sh && codex)
#   (repo="$PWD" && cd /tmp/omniline-demo && vhs "$repo/docs/recordings/codex.tape")
# Review the outputs under /tmp/omniline-demo/docs/images before sharing.

Output docs/images/session-codex.mp4
Output docs/images/session-codex.gif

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
Type "codex" Enter
Sleep 4s
Show
Sleep 1s
Type "Read README.md and summarize the project in one sentence." Enter
Sleep 14s
Hide
Type "/quit" Enter
Sleep 1s
