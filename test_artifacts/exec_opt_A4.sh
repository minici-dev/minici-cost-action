#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
echo "Input: fixtures/opt_engines/A4/.github/workflows/ci.yml and scripts/opt_fixture.py"
echo "Command: minici accelerate --path <isolated A4 fixture> --apply --rust-everywhere --format json"
python3 scripts/validate_opt_engines.py --unit A4
