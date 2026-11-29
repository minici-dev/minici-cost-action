#!/usr/bin/env bash
# T52: optimizer guards and gates, then --apply on the 10 GitHub showcase repos.
# Fails on: a failed unit test, a NOT_EQUIVALENT write, a new actionlint or yamllint finding,
# a YAML that stops parsing, or a trial that does not stop without a token.
# Runs from the repo root. Tokens are unset for every step; no env values are printed.
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
CRATE="$ROOT/crates/minici"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
NOTOKEN=(env -u GH_TOKEN -u GITHUB_TOKEN)
SHOWCASE="microsoft/vscode flutter/flutter ollama/ollama huggingface/transformers vercel/next.js langchain-ai/langchain n8n-io/n8n supabase/supabase home-assistant/core pydantic/pydantic"

cd "$CRATE"
cargo build --quiet
BIN="${CARGO_TARGET_DIR:-target}/debug/minici"

echo "== 1. unit tests: guards (ruff, biome, ARM64), equivalence gate, validation, trial"
out=$(cargo test --quiet optimizer 2>&1)
echo "$out" | grep -E '^test result' || true
echo "$out" | grep -qE 'test result: ok\. [1-9][0-9]* passed' || { echo "FAIL: no optimizer tests ran"; exit 1; }

echo "== 2. clone the 10 showcase repos (workflows only) and apply"
mkdir -p "$WORK/orig" "$WORK/patched"
for r in $SHOWCASE; do
  n=${r#*/}
  "${NOTOKEN[@]}" git clone -q --depth 1 --filter=blob:none --sparse "https://github.com/$r.git" "$WORK/orig/$n"
  "${NOTOKEN[@]}" git -C "$WORK/orig/$n" sparse-checkout set .github/workflows
  cp -R "$WORK/orig/$n" "$WORK/patched/$n"
  "${NOTOKEN[@]}" "$BIN" accelerate --apply --allow-near --path "$WORK/patched/$n" >/dev/null
  "${NOTOKEN[@]}" "$BIN" shrink --apply --path "$WORK/patched/$n" >/dev/null
  changed=$(diff -rq "$WORK/orig/$n/.github/workflows" "$WORK/patched/$n/.github/workflows" | wc -l || true)
  echo "applied: $r ($changed workflow file(s) changed)"
done

echo "== 3. NOT_EQUIVALENT never written (biome swap, bespoke-script rewrite)"
for d in "$WORK"/patched/*; do
  n=$(basename "$d")
  if [ -e "$d/.minici" ]; then echo "FAIL: $n has .minici/ (rust-everywhere crate written)"; exit 1; fi
  before=$(grep -rE 'biomejs/biome' "$WORK/orig/$n/.github/workflows" 2>/dev/null | wc -l || true)
  after=$(grep -rE 'biomejs/biome' "$d/.github/workflows" 2>/dev/null | wc -l || true)
  if [ "$after" -gt "$before" ]; then echo "FAIL: $n gained a biome edit (NOT_EQUIVALENT)"; exit 1; fi
done
echo "ok: no .minici/ crate and no new biome edit in any repo"

echo "== 4. parse (serde_yaml), job set, step growth, comments kept"
out=$(MINICI_SHOWCASE_ORIGINAL="$WORK/orig" MINICI_SHOWCASE_PATCHED="$WORK/patched" \
  cargo test --quiet --test showcase_yaml -- --nocapture 2>&1)
echo "$out" | grep -E 'checked|test result' || true
echo "$out" | grep -qE 'checked [1-9][0-9]* patched' || { echo "FAIL: showcase test checked no files"; exit 1; }

echo "== 5. actionlint and yamllint: no new findings versus the original file"
if command -v actionlint >/dev/null; then
  while IFS= read -r f; do
    o="${f/$WORK\/patched/$WORK\/orig}"
    p_n=$(actionlint -no-color "$f" 2>&1 | wc -l || true)
    o_n=$(actionlint -no-color "$o" 2>&1 | wc -l || true)
    if [ "$p_n" -gt "$o_n" ]; then echo "FAIL: actionlint findings grew in ${f#"$WORK"/}"; exit 1; fi
  done < <(find "$WORK/patched" -path '*/.github/workflows/*.y*ml' -type f)
  echo "ok: actionlint (findings not increased; original baseline may be non-zero)"
else
  echo "actionlint: not installed, NOT validated"
fi
if command -v yamllint >/dev/null; then
  while IFS= read -r f; do
    o="${f/$WORK\/patched/$WORK\/orig}"
    p_n=$(yamllint -f parsable -d relaxed "$f" | grep -cE '\((syntax|key-duplicates)\)' || true)
    o_n=$(yamllint -f parsable -d relaxed "$o" | grep -cE '\((syntax|key-duplicates)\)' || true)
    if [ "$p_n" -gt "$o_n" ]; then echo "FAIL: yamllint syntax or duplicate-key errors grew in ${f#"$WORK"/}"; exit 1; fi
  done < <(find "$WORK/patched" -path '*/.github/workflows/*.y*ml' -type f)
  echo "ok: yamllint (no new syntax or duplicate-key errors)"
else
  echo "yamllint: not installed, NOT validated"
fi
echo "NOT validated here: circleci, glab, check-jsonschema (not installed; not run)"

echo "== 6. trial without a write token prints commands and pushes nothing"
cp -R "$WORK/orig/pydantic" "$WORK/trial"
"${NOTOKEN[@]}" "$BIN" shrink --apply --trial --path "$WORK/trial" > "$WORK/trial.out"
grep -q 'Trial not pushed' "$WORK/trial.out" || { echo "FAIL: trial did not stop without a token"; exit 1; }
if git -C "$WORK/trial" branch --list 'minici/try-*' | grep -q .; then echo "FAIL: trial branch created"; exit 1; fi
echo "ok: trial printed commands, no branch created"

echo "PASS: T52 optimizer checks"
