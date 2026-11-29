#!/usr/bin/env bash
set -euo pipefail

# Temporary directory for docker tests
TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT

# Run the Docker smoke tests
./scripts/os-smoke.sh docker "$TMP_DIR" || { echo "Docker smoke test failed" >&2; exit 1; }

# Check summary for any failures
if grep -q "FAIL" "$TMP_DIR/summary.tsv"; then
  echo "Some Docker smoke test commands failed" >&2
  exit 1
fi

echo "Docker smoke tests passed" >&2
exit 0
