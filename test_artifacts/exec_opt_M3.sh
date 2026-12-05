#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
echo "Input: local OpenClaw clone and live GitHub repository openclaw/openclaw"
echo "Command: minici migrate --repo openclaw/openclaw --to github-arm64 --format json"
python3 scripts/validate_opt_engines.py --unit M3
