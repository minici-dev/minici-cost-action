#!/usr/bin/env bash
# Repro for `minici telemetry pull` on fake projects (no tokens needed).
# Prints each exit code; exits 1 if a usage error exits 0, a failure prints ✓,
# --out-file is rejected, or a failure does not exit 1.
set -u

[ -f crates/minici/Cargo.toml ] || { echo "run from the repo root"; exit 1; }
cargo build --release -q --manifest-path crates/minici/Cargo.toml || exit 1
cargo test -q --manifest-path crates/minici/Cargo.toml telemetry || exit 1

BIN="$PWD/crates/minici/target/release/minici"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/plain" "$WORK/with-github/.github"
fail=0

# check <label> <want: exit code | not2> <cwd> <args...>
# Runs with a cleared env (no provider tokens) and from the given cwd.
# Proxy to a closed port: fake-project fetches fail at once, so the run stays offline and fast.
check() {
  local label="$1" want="$2" dir="$3" code=0
  shift 3
  (cd "$dir" && env -i PATH=/usr/bin:/bin HOME="$HOME" HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 "$BIN" "$@") >"$WORK/out" 2>"$WORK/err" || code=$?
  echo "exit=$code  $label  (cwd: $(basename "$dir"))"
  if [ "$want" = "not2" ]; then
    if [ "$code" -eq 2 ] || grep -q "unknown option" "$WORK/err"; then
      echo "FAIL: $label was rejected as a usage error"; fail=1
    fi
  elif [ "$code" -ne "$want" ]; then
    echo "FAIL: $label exited $code, expected $want"; fail=1
  fi
  if [ "$code" -ne 0 ] && grep -q "✓" "$WORK/out" "$WORK/err"; then
    echo "FAIL: $label printed ✓ on a failure"; fail=1
  fi
}

for dir in "$WORK/plain" "$WORK/with-github"; do
  # Usage errors: exit 2 regardless of cwd
  check "no provider" 2 "$dir" telemetry pull
  check "unknown option" 2 "$dir" telemetry pull --circleci org/repo --bogus x
  check "missing value" 2 "$dir" telemetry pull --circleci
  # --out-file is an alias of --out: must not be rejected
  check "--out-file alias" not2 "$dir" telemetry pull --circleci org/repo --out-file x.csv
  check "--out still accepted" not2 "$dir" telemetry pull --circleci org/repo --out x.csv
  # Fetch/API/unknown-project failures: exit 1, never ✓
  check "--circleci unknown project" 1 "$dir" telemetry pull --circleci org/nonexistent_repo_fail --out x.csv
  check "--gitlab unknown project" 1 "$dir" telemetry pull --gitlab nope/nonexistent_repo_fail --out x.csv
  check "--bitbucket unknown project" 1 "$dir" telemetry pull --bitbucket nope/nonexistent_repo_fail --out x.csv
  check "--repo unknown project" 1 "$dir" telemetry pull --repo nope/nonexistent_repo_fail
done

if [ "$fail" -ne 0 ]; then echo "RESULT: NOT_FIXED"; exit 1; fi
echo "RESULT: FIXED"
