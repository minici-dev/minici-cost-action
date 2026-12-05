#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
asciinema rec --overwrite --cols 124 --rows 36 -t "MiniCI Opt S2: Shrink Apply and Cost Delta" -c "./test_artifacts/exec_opt_S2.sh" "./test_artifacts/casts/opt_S2.cast"
