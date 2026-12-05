#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
echo "Input: fixtures/opt_engines/M2/.github/workflows/ci.yml"
echo "Command: minici migrate --path crates/minici/tests/fixtures/opt_engines/M2 --to github-arm64 --format json"
python3 scripts/validate_opt_engines.py --unit M2
