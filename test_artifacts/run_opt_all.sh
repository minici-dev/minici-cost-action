#!/bin/sh
set -u
cd "$(dirname "$0")/.."
status=0
for unit in M1 M2 M3 A1 A2 A3 A4 S1 S2; do
    "./test_artifacts/run_opt_${unit}.sh" || status=1
done
python3 scripts/validate_opt_engines.py || status=1
exit "$status"
