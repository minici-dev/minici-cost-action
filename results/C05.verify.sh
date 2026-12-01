#!/usr/bin/env bash
# Homepage claim: the $/mo shown for pydantic/pydantic (2026-11-22) matches GitHub's own job records.
set -euo pipefail

PAGE=web/index.html
EV=${EVIDENCE:-/Users/araza/personal/pre/gh-actions-evidence/live}
JOBS=$EV/pydantic__pydantic__2026-11-22.jobs.jsonl
CHECK=/Users/araza/personal/pre/factory/video/hero/verify_github.py
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

echo "1. Figure the homepage shows for pydantic/pydantic:"
SHOWN=$(grep -oE '[0-9,]+\.[0-9]{2}/mo list price' "$PAGE" | head -1 | grep -oE '[0-9,]+\.[0-9]{2}' | tr -d ,)
[[ -n "$SHOWN" ]] || { echo "FAIL: no figure found in $PAGE"; exit 1; }
echo "   \$$SHOWN/mo"

echo "2. Same day priced from GitHub's job records (independent of minici):"
echo "{\"gross_monthly_compute_cost_usd\": $SHOWN}" > "$TMP/minici.json"
OUT=$(python3 -I "$CHECK" "$JOBS" "$TMP/minici.json" 2026-11-22)
echo "$OUT"

echo "3. Checks:"
grep -q 'Difference  : +0.00%' <<<"$OUT" || { echo "FAIL: homepage figure does not match GitHub job records"; exit 1; }
echo "   figure matches GitHub job records"
grep -qF 'minici-demo.mp4' "$PAGE" && test -s web/minici-demo.mp4 || { echo "FAIL: demo video missing"; exit 1; }
echo "   demo video is linked and non-empty"
grep -qF 'raw.githubusercontent.com/minici-dev/minici-cost-action/main/scripts/install.sh' "$PAGE" \
  && grep -q 'SHA256SUMS' scripts/install.sh || { echo "FAIL: install command does not match scripts/install.sh"; exit 1; }
echo "   install command points at scripts/install.sh (checksum-verified)"
echo "PASS"
