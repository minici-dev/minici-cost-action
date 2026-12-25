#!/usr/bin/env bash
# Brings the Dify stack up once Docker is reachable. Safe to run repeatedly (compose up -d is idempotent).
# Run by launchd at login and every 10 minutes (autostart/com.minici.chatbot.stack.plist.tmpl).
set -uo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:$PATH"

# Read DIFY_DIR without sourcing .env.local (values may contain shell-special characters).
DIFY_DIR="${DIFY_DIR:-$(grep -E '^DIFY_DIR=' "$HERE/.env.local" 2>/dev/null | cut -d= -f2-)}"
DIFY_DIR="${DIFY_DIR:-$HERE/dify}"

for _ in $(seq 1 60); do
  docker info >/dev/null 2>&1 && break
  sleep 5
done
if ! docker info >/dev/null 2>&1; then
  echo "$(date '+%F %T') Docker is not reachable. Start Colima (colima start) and try again."
  exit 1
fi

cd "$DIFY_DIR/docker" || { echo "Dify not found at $DIFY_DIR"; exit 1; }
docker compose up -d
