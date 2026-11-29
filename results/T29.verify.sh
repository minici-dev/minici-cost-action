#!/usr/bin/env bash
# Every CLI subcommand from `minici --help` runs on a fixture repo: exit 0, non-empty, no error text.
set -euo pipefail

BIN=crates/minici/target/release/minici
[ -x "$BIN" ] || cargo build --locked --release --manifest-path crates/minici/Cargo.toml >/dev/null
TSV=$(mktemp)
trap 'rm -f "$TSV"' EXIT

rc=0
sh scripts/os-smoke.sh cmds "$BIN" "$TSV" || rc=$?
echo "name rc bytes status note"
cat "$TSV"

# Each COMMANDS entry in --help must have a row in the table.
for c in $("$BIN" --help | awk '/^COMMANDS:/{f=1; next} /^OPTIONS/{f=0} f && NF {print $1}'); do
  if ! awk -F'\t' -v c="$c" '$1 == c {found=1} END {exit !found}' "$TSV"; then
    echo "MISSING from smoke run: $c"
    rc=1
  fi
done

exit "$rc"
