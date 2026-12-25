#!/usr/bin/env bash
# Starts Dify locally for the MiniCI website assistant.
# Idempotent: re-running skips the clone and the admin setup if they are already done.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
DIFY_DIR="${DIFY_DIR:-$HERE/dify}"   # set DIFY_DIR in .env.local to reuse an existing checkout
DIFY_REF="${DIFY_REF:-1.21.1}"   # pinned Dify release tag; bump deliberately

if [ ! -f "$HERE/.env.local" ]; then
  echo "Missing $HERE/.env.local. Copy .env.example to .env.local and set DIFY_ADMIN_EMAIL and DIFY_ADMIN_PASSWORD." >&2
  exit 1
fi
set -a; . "$HERE/.env.local"; set +a

if ! command -v docker >/dev/null; then echo "Docker is required." >&2; exit 1; fi
if ! curl -s -m 5 http://127.0.0.1:11434/api/version >/dev/null; then
  echo "Ollama is not reachable on 127.0.0.1:11434. Start it first." >&2
  exit 1
fi

free_gb=$(df -g "$HERE" | awk 'NR==2 {print $4}')
if [ "${free_gb:-0}" -lt 20 ]; then
  echo "Warning: only ${free_gb} GB free. Weaviate may go read-only below this. Free disk space before indexing." >&2
fi

if [ ! -d "$DIFY_DIR/.git" ]; then
  git clone --depth 1 --branch "$DIFY_REF" https://github.com/langgenius/dify.git "$DIFY_DIR"
fi

cd "$DIFY_DIR/docker"
[ -f .env ] || cp .env.example .env
# Keep plugin signature verification on (Dify default). Do not change it here.
docker compose up -d

echo "Waiting for Dify to start..."
for _ in $(seq 1 60); do
  if curl -s -m 3 http://localhost/console/api/setup | grep -q '"step"'; then break; fi
  sleep 5
done

state=$(curl -s -m 5 http://localhost/console/api/setup || true)
if echo "$state" | grep -q '"step":"not_started"'; then
  pw_b64=$(printf '%s' "$DIFY_ADMIN_PASSWORD" | base64)
  curl -s -X POST http://localhost/console/api/setup -H 'Content-Type: application/json' \
    -d "{\"email\":\"$DIFY_ADMIN_EMAIL\",\"name\":\"admin\",\"password\":\"$DIFY_ADMIN_PASSWORD\"}" >/dev/null
  echo "Admin account created."
else
  echo "Dify already set up."
fi

cat <<EOF

Dify is running at http://localhost
Next:
  1. Install the Ollama plugin and add the models (see chatbot/README.md, step 3).
  2. python3 chatbot/kb_sync.py --apply
EOF
