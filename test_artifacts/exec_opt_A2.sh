#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
echo "Input: fixtures/opt_engines/A2/.github/workflows/ci.yml"
echo "Command: minici accelerate --path <isolated A2 fixture> --apply --format json"
python3 scripts/validate_opt_engines.py --unit A2
