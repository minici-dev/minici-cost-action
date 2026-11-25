#!/usr/bin/env bash
# T47: trust labelling (est./measured), Assumptions footer, no >1000% figures, no 5-digit quota percent.
set -u
cd "$(dirname "$0")/.." 2>/dev/null || true
[ -d crates/minici ] || cd /Users/araza/personal/pre/factory/wt/T47
(cd crates/minici && cargo build -q 2>&1 | grep -E '^error' ) && { echo "BUILD FAILED"; exit 1; }
M=crates/minici/target/debug/minici
B=tests/fixtures/t47/base; H=tests/fixtures/t47/head
fail=0
echo "== minici breakdown (head fixture, tail) =="
BO=$($M breakdown --path "$H" 2>&1); echo "$BO" | tail -16 | cut -c1-170
echo "== minici diff (base -> head, tail) =="
DO=$($M diff --base-path "$B" --head-path "$H" 2>&1); echo "$DO" | sed -n 4,9p | cut -c1-170
echo "== minici diff --format markdown (PR comment) =="
MO=$($M diff --base-path "$B" --head-path "$H" --format markdown 2>&1); echo "$MO" | sed -n 5,10p | cut -c1-170
ALL="$BO
$DO
$MO"
echo "== checks =="
if echo "$ALL" | grep -Eq '[0-9]{4,}(\.[0-9]+)?%'; then echo "FAIL: percent >= 1000% found"; echo "$ALL" | grep -E '[0-9]{4,}(\.[0-9]+)?%' | head -3; fail=1; else echo "OK: no percent figure over 1000%"; fi
for name in BO DO MO; do
  if echo "${!name}" | grep -q "Assumptions"; then echo "OK: Assumptions section in $name"; else echo "FAIL: no Assumptions in $name"; fail=1; fi
done
echo "$ALL" | grep -q '\[est\.\]' && echo "OK: est. tags present" || { echo "FAIL: no est. tag"; fail=1; }
echo "$MO" | grep -qi "Developer Wait" && { echo "FAIL: dev wait in PR comment by default"; fail=1; } || echo "OK: dev wait absent from PR comment by default"
echo "$BO" | grep -q "Savings Basis" && echo "OK: savings arithmetic line shown" || { echo "FAIL: no savings basis"; fail=1; }
echo "== unit tests =="
(cd crates/minici && env -i PATH="$PATH" HOME="$HOME" cargo test -q trust_tests 2>&1 | grep -E "test result|FAILED") || fail=1
[ $fail -eq 0 ] && echo "RESULT: PASS" || echo "RESULT: FAIL"
exit $fail
