#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
asciinema rec --overwrite --cols 124 --rows 36 -t "MiniCI Opt M2: X86 Safety Rejection" -c "./test_artifacts/exec_opt_M2.sh" "./test_artifacts/casts/opt_M2.cast"
