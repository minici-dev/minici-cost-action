#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
asciinema rec --overwrite --cols 124 --rows 36 -t "MiniCI Opt A2: Biome and cargo-nextest" -c "./test_artifacts/exec_opt_A2.sh" "./test_artifacts/casts/opt_A2.cast"
