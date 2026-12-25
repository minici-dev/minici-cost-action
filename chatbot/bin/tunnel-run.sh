#!/usr/bin/env bash
# Runs the minici-chat Cloudflare tunnel. The token is read from the login keychain,
# never from a file in the repo. Run by launchd with KeepAlive (autostart/).
set -euo pipefail
export PATH="/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:$PATH"
TOKEN="$(security find-generic-password -s minici-chat-tunnel -a "$(id -un)" -w)"
CLOUDFLARED="${CLOUDFLARED:-$(command -v cloudflared)}"
export TUNNEL_TOKEN="$TOKEN"
exec "$CLOUDFLARED" tunnel run
