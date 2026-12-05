#!/usr/bin/env bash
set -euo pipefail
umask 077

scratch=/tmp/omniline-demo
bin="$PWD/target/release/omniline"
if [[ ! -x "$bin" ]]; then
  echo 'Run cargo build --release --locked from the repository root first.' >&2
  exit 1
fi

mkdir "$scratch"
mkdir -p "$scratch"/{tools,config,cache,cursor-config,sample-app,docs/images}
install -m 755 "$bin" "$scratch/tools/omniline"
XDG_CONFIG_HOME="$scratch/config" XDG_CACHE_HOME="$scratch/cache" "$bin" init
sed -i 's/^theme = .*/theme = "catppuccin"/' "$scratch/config/omniline/config.toml"

cd "$scratch/sample-app"
GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null git init -q --initial-branch=main --template=''
git config --local user.name Demo
git config --local user.email demo@example.com
git config --local commit.gpgsign false
git config --local core.hooksPath /dev/null
cat > README.md <<'APP'
# Sample App

Sample App is a small JavaScript calculator that totals the cost of items in a shopping cart.
APP
cat > cart.js <<'APP'
export function total(items) {
  return items.reduce((sum, item) => sum + item.price, 0);
}
APP
cat > example.js <<'APP'
import { total } from './cart.js';

console.log(total([{ price: 4 }, { price: 6 }]));
APP
git add README.md cart.js example.js
git commit -qm 'chore: initialize sample app'
git switch -qc feat/statusline
sed -i 's/price: 6/price: 8/' example.js

cat > "$scratch/claude.json" <<'SETTINGS'
{"statusLine":{"type":"command","command":"/tmp/omniline-demo/tools/omniline render --cli claude","padding":0}}
SETTINGS
cat > "$scratch/agy.json" <<'SETTINGS'
{"statusLine":{"type":"command","command":"/tmp/omniline-demo/tools/omniline render --cli agy","padding":0,"enabled":true,"stack_with_default":false}}
SETTINGS
cat > "$scratch/cursor-config/cli-config.json" <<'SETTINGS'
{"statusLine":{"type":"command","command":"/tmp/omniline-demo/tools/omniline render --cli cursor --config /tmp/omniline-demo/config/omniline/config.toml","padding":0}}
SETTINGS
cat > "$scratch/environment.sh" <<'SHELL'
export PATH="/tmp/omniline-demo/tools:$PATH"
cursor_original_xdg_config=${XDG_CONFIG_HOME-}
export XDG_CONFIG_HOME=/tmp/omniline-demo/config XDG_CACHE_HOME=/tmp/omniline-demo/cache
export PS1='$ '
unset PROMPT_COMMAND
cd /tmp/omniline-demo/sample-app || exit 1

claude() {
  env CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 CLAUDE_CODE_DISABLE_AUTO_MEMORY=1 \
    claude --setting-sources project --settings /tmp/omniline-demo/claude.json \
    --strict-mcp-config --tools Read --permission-mode default
}

codex() {
  command codex --sandbox read-only --ask-for-approval never \
    --disable plugins --disable apps --disable hooks --disable memories \
    -c 'mcp_servers={omniline={command="/tmp/omniline-demo/tools/omniline",args=["mcp","codex"],env_vars=["XDG_CONFIG_HOME","XDG_CACHE_HOME"]}}' \
    -c 'tui.status_line_provider={server="omniline",tool="render_statusline"}' \
    -c features.tui_extensions_statusline=true
}

agy() {
  command agy --settings /tmp/omniline-demo/agy.json --log-file /tmp/omniline-demo/agy.log \
    --mode auto --model claude-sonnet-5-5-low
}

cursor-agent() (
  # Cursor looks up its existing sign-in through the original XDG config path.
  if [[ -n "$cursor_original_xdg_config" ]]; then
    export XDG_CONFIG_HOME="$cursor_original_xdg_config"
  else
    unset XDG_CONFIG_HOME
  fi
  export CURSOR_CONFIG_DIR=/tmp/omniline-demo/cursor-config
  NO_OPEN_BROWSER=1 command cursor-agent --mode ask --sandbox enabled "$@"
)
SHELL
