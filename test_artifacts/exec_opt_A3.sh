#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
echo "Input: fixtures/opt_engines/A3/.github/workflows/ci.yml"
echo "Command: minici accelerate --path crates/minici/tests/fixtures/opt_engines/A3 --format json"
python3 scripts/validate_opt_engines.py --unit A3
