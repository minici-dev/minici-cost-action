#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
asciinema rec --overwrite --cols 124 --rows 36 -t "MiniCI Opt A3: Already Accelerated" -c "./test_artifacts/exec_opt_A3.sh" "./test_artifacts/casts/opt_A3.cast"
