# Run docs/recordings/prepare.sh after building the release binary locally.
# Create linked worktrees cart (feat/cart) and totals (fix/totals) from sample-app main.
# Use the CLI functions from /tmp/omniline-demo/environment.sh in both panes.
# After sourcing the script, set XDG_CONFIG_HOME to the same scratch config in both:
#   lines = [["model", "context_bar", "repo"], ["git_branch"]]
# On the tmux socket below, start Claude Code in cart and Codex in totals.
# Ask both to read README.md and summarize the project in one sentence.
# Before running the tape, balance the panes and bind the resize key:
#   tmux -S /tmp/omniline-demo/review-demo.sock set-option -t worktrees status off
#   tmux -S /tmp/omniline-demo/review-demo.sock select-layout -t worktrees even-horizontal
#   tmux -S /tmp/omniline-demo/review-demo.sock bind-key t resize-pane -t worktrees.0 -x 50
# Run from /tmp/omniline-demo and review the GIF before sharing.

Output docs/images/session-worktrees.gif
Set Shell "bash"
Set Width 1360
Set Height 580
Set FontSize 17
Set Padding 16
Set Theme "Catppuccin Mocha"
Set Framerate 12

Hide
Type "tmux -S /tmp/omniline-demo/review-demo.sock attach -t worktrees" Enter
Sleep 2s
Show
Sleep 3s
Ctrl+B
Type "t"
Sleep 4s
