#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
asciinema rec --overwrite --cols 124 --rows 36 -t "MiniCI Opt A1: Python uv and Ruff" -c "./test_artifacts/exec_opt_A1.sh" "./test_artifacts/casts/opt_A1.cast"
