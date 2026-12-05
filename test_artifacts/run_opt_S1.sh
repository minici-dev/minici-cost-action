#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
asciinema rec --overwrite --cols 124 --rows 36 -t "MiniCI Opt S1: Shrink Preview and Shadow Diff" -c "./test_artifacts/exec_opt_S1.sh" "./test_artifacts/casts/opt_S1.cast"
