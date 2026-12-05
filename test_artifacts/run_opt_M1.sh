#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
asciinema rec --overwrite --cols 124 --rows 36 -t "MiniCI Opt M1: ARM64 Savings and Switching TCO" -c "./test_artifacts/exec_opt_M1.sh" "./test_artifacts/casts/opt_M1.cast"
