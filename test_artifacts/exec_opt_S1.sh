#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
echo "Input: fixtures/opt_engines/S1/.github/workflows/ci.yml"
echo "Command: minici shrink --path crates/minici/tests/fixtures/opt_engines/S1 --format json"
python3 scripts/validate_opt_engines.py --unit S1
