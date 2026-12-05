#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
echo "Input: fixtures/opt_engines/A1/.github/workflows/ci.yml"
echo "Command: minici accelerate --path <isolated A1 fixture> --apply --format json"
python3 scripts/validate_opt_engines.py --unit A1
