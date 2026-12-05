#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
asciinema rec --overwrite --cols 124 --rows 36 -t "MiniCI Opt M3: OpenClaw Local vs Live" -c "./test_artifacts/exec_opt_M3.sh" "./test_artifacts/casts/opt_M3.cast"
