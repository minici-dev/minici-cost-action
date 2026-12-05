#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
echo "Input: fixtures/opt_engines/S2/.github/workflows/ci.yml"
echo "Command: minici shrink --path <isolated S2 fixture> --apply --format json"
python3 scripts/validate_opt_engines.py --unit S2
