# Requires an existing signed-in Antigravity account and VHS 2.0.
# From the repo root, set up the private scratch directory once:
#   cargo build --release --locked
#   bash docs/recordings/prepare.sh
# Launch once without VHS to handle the sample folder trust prompt, then quit:
#   (source /tmp/omniline-demo/environment.sh && agy)
#   (repo="$PWD" && cd /tmp/omniline-demo && vhs "$repo/docs/recordings/agy.tape")
# The Antigravity startup header can contain an email. The published clip drops
# the top 160 pixels and adds letterboxing. From the scratch directory:
#   ffmpeg -i docs/images/session-agy.mp4 -vf 'crop=1200:480:0:160,pad=1200:640:0:80:0x1e1e2e' -c:v libx264 -crf 18 -pix_fmt yuv420p -movflags +faststart agy-public.mp4
#   ffmpeg -i agy-public.mp4 -filter_complex 'fps=15,split[a][b];[a]palettegen[p];[b][p]paletteuse' agy-public.gif
# Review the outputs under /tmp/omniline-demo/docs/images before sharing.

Output docs/images/session-agy.mp4
Output docs/images/session-agy.gif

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
Type "agy" Enter
Sleep 4s
Escape
Sleep 500ms
Show
Sleep 1s
Type "Read README.md and summarize the project in one sentence." Enter
Sleep 14s
Hide
Type "/quit" Enter
Sleep 1s
