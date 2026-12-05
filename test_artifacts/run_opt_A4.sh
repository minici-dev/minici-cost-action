#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
asciinema rec --overwrite --cols 124 --rows 36 -t "MiniCI Opt A4: Rust Everywhere" -c "./test_artifacts/exec_opt_A4.sh" "./test_artifacts/casts/opt_A4.cast"
