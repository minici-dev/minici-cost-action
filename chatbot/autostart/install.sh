#!/usr/bin/env bash
# Installs the chatbot's launchd agents so it starts at login, restarts if it stops,
# and keeps the knowledge base in sync with minici.dev. Re-running is safe.
#   colima  : starts the Docker runtime (Colima)
#   stack   : starts the Dify containers once Docker is up, and re-checks every 10 minutes
#   tunnel  : runs the minici-chat Cloudflare tunnel, restarted if it exits
#   watch   : checks minici.dev every 30 minutes and rebuilds the knowledge base on change
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
AGENTS="$HOME/Library/LaunchAgents"
PYTHON="$(command -v python3)"
mkdir -p "$AGENTS" "$HERE/logs" "$HERE/state"

if ! security find-generic-password -s minici-chat-tunnel -a "$(id -un)" >/dev/null 2>&1; then
  echo "Tunnel token missing from the keychain. Run bin/store-tunnel-token.sh first." >&2
  exit 1
fi

for tmpl in "$HERE"/autostart/*.plist.tmpl; do
  name="$(basename "$tmpl" .plist.tmpl)"
  dest="$AGENTS/$name.plist"
  sed -e "s#__CHATBOT_DIR__#$HERE#g" -e "s#__HOME__#$HOME#g" -e "s#__PYTHON__#$PYTHON#g" "$tmpl" > "$dest"
  plutil -lint "$dest" >/dev/null
  launchctl bootout "gui/$(id -u)/$name" 2>/dev/null || true
  launchctl bootstrap "gui/$(id -u)" "$dest"
  echo "installed $name"
done
echo "Done. Check with: launchctl list | grep com.minici.chatbot"
