#!/usr/bin/env bash
set -euo pipefail

VIDEO=web/minici-demo.mp4

if [[ ! -f "$VIDEO" ]]; then
  echo "FAIL: Video file $VIDEO not found"
  exit 1
fi

SIZE=$(stat -f%z "$VIDEO")
if (( SIZE == 0 )); then
  echo "FAIL: Video file $VIDEO is empty"
  exit 1
fi

echo "PASS: Video file $VIDEO exists, size ${SIZE} bytes"
exit 0
