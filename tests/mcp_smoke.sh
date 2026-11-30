#!/usr/bin/env bash
# MCP stdio smoke test for `minici mcp`.
# Drives one scripted JSON-RPC session (initialize, tools/list, then a valid and an
# invalid tools/call for each of the 8 tools) and reports PASS/FAIL per tool.
#
# Usage: tests/mcp_smoke.sh [path/to/minici]
#        Default binary: $MINICI_BIN, else `minici` on PATH.
#        BASE_REF=<git ref> sets the diff base (default: main). Runs from the repo root.
#
# PASS (valid args):   matching response, no JSON-RPC error, isError=false, payload is a JSON object.
# PASS (invalid args): the server answers that request with a well-formed response.
#   The server does not validate args against inputSchema, so the "validation" column
#   reports whether the bad arg was rejected or silently accepted. "accepted" is not a failure.

set -u

BIN="${1:-${MINICI_BIN:-minici}}"
case "$BIN" in */*) BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")" ;; esac
BASE_REF="${BASE_REF:-main}"

for dep in jq "$BIN"; do
  command -v "$dep" >/dev/null 2>&1 || { echo "missing dependency: $dep" >&2; exit 2; }
done

cd "$(dirname "$0")/.." || exit 2

FIX="$(mktemp -d)"
OUT="$FIX/out.ndjson"
trap 'rm -rf "$FIX"' EXIT

mkdir -p "$FIX/.github/workflows"
cat > "$FIX/.github/workflows/ci.yml" <<'YAML'
name: ci
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: echo hi
YAML
printf 'repository,workflow,gross_amount,discount_amount,net_amount\nacme/app,ci,10.00,0.00,10.00\n' > "$FIX/billing.csv"

call() { # id tool args-json
  jq -cn --argjson id "$1" --arg name "$2" --argjson args "$3" \
    '{jsonrpc:"2.0", id:$id, method:"tools/call", params:{name:$name, arguments:$args}}'
}

# Valid ids are 101-108, invalid ids are 201-208, in the same tool order as TOOLS below.
REQS=$(
  jq -cn '{jsonrpc:"2.0", id:1, method:"initialize", params:{protocolVersion:"2024-11-05", capabilities:{}, clientInfo:{name:"mcp_smoke", version:"0"}}}'
  jq -cn '{jsonrpc:"2.0", method:"notifications/initialized"}'
  jq -cn '{jsonrpc:"2.0", id:2, method:"tools/list"}'
  call 101 minici_breakdown '{"path":"'"$FIX"'","compact":true}'
  call 201 minici_breakdown '{"path":"/no/such/dir"}'
  call 102 minici_diff '{"path":"'"$FIX"'","compare_to":"'"$BASE_REF"'","compact":true}'
  call 202 minici_diff '{"path":"'"$FIX"'","compare_to":"no-such-ref"}'
  call 103 minici_sync_live '{"path":"'"$FIX"'","billing_csv":"'"$FIX"'/billing.csv"}'
  call 203 minici_sync_live '{"path":"'"$FIX"'","billing_csv":"/no/such/billing.csv"}'
  call 104 minici_permissions '{"repo":"'"$FIX"'"}'
  call 204 minici_permissions '{"repo":"'"$FIX"'","vendor":"not-a-vendor"}'
  call 105 minici_anomalies '{"path":"'"$FIX"'"}'
  call 205 minici_anomalies '{"path":"/no/such/dir"}'
  call 106 minici_shrink '{"path":"'"$FIX"'"}'
  call 206 minici_shrink '{"path":"/no/such/dir"}'
  call 107 minici_migrate '{"path":"'"$FIX"'","target":"arm64"}'
  call 207 minici_migrate '{"path":"'"$FIX"'","target":"not-a-target"}'
  call 108 minici_ask '{"question":"What is our monthly CI cost?","path":"'"$FIX"'"}'
  call 208 minici_ask '{"path":"'"$FIX"'"}'
  call 109 list_assumptions '{}'
  call 209 list_assumptions '{"path":"/no/such/dir"}'
)

printf '%s\n' "$REQS" | "$BIN" mcp --path "$FIX" > "$OUT" 2> "$FIX/stderr.log"
RC=$?

FAILS=0
resp() { jq -c --argjson id "$1" 'select(.id == $id)' "$OUT" | head -n 1; }

INIT=$(resp 1)
if printf '%s' "$INIT" | jq -e '.result.protocolVersion and .result.serverInfo.name == "minici"' >/dev/null 2>&1; then
  printf 'initialize   PASS  serverInfo.version=%s\n' "$(printf '%s' "$INIT" | jq -r '.result.serverInfo.version')"
else
  printf 'initialize   FAIL  %s\n' "$INIT"; FAILS=$((FAILS+1))
fi

TOOLS="minici_breakdown minici_diff minici_sync_live minici_permissions minici_anomalies minici_shrink minici_migrate minici_ask list_assumptions"
WANT=$(printf '%s\n' $TOOLS | jq -Rsc 'split("\n") | map(select(length > 0)) | sort')
if resp 2 | jq -e --argjson want "$WANT" '[.result.tools[].name] | sort == $want' >/dev/null 2>&1; then
  printf 'tools/list   PASS  9 tools advertised\n'
else
  printf 'tools/list   FAIL  expected %s\n' "$WANT"; FAILS=$((FAILS+1))
fi

echo
printf '%-17s %-6s %-8s %-27s %s\n' TOOL VALID INVALID VALIDATION "VALID-ARG OUTPUT (first 90 chars)"

i=0
for t in $TOOLS; do
  i=$((i+1))
  vid=$((100 + i))
  iid=$((200 + i))

  R=$(resp "$vid")
  if [ -z "$R" ]; then
    V=FAIL; VS="no response"
  elif printf '%s' "$R" | jq -e 'has("error")' >/dev/null 2>&1; then
    V=FAIL; VS=$(printf '%s' "$R" | jq -r '.error.message')
  elif [ "$(printf '%s' "$R" | jq -r '.result.isError')" != "false" ]; then
    V=FAIL; VS="isError: $(printf '%s' "$R" | jq -r '.result.content[0].text' | tr -s ' \n' '  ' | cut -c1-80)"
  else
    TEXT=$(printf '%s' "$R" | jq -r '.result.content[0].text')
    if printf '%s' "$TEXT" | jq -e 'type == "object"' >/dev/null 2>&1; then
      V=PASS
    else
      V=FAIL
    fi
    VS=$(printf '%s' "$TEXT" | tr -s ' \n' '  ' | cut -c1-90)
  fi

  IR=$(resp "$iid")
  if [ -z "$IR" ]; then
    I=FAIL; IV="no response"
  else
    I=PASS
    if printf '%s' "$IR" | jq -e 'has("error")' >/dev/null 2>&1; then
      IV="rejected (JSON-RPC error)"
    elif [ "$(printf '%s' "$IR" | jq -r '.result.isError')" = "true" ]; then
      IV="rejected (isError)"
    else
      IV="accepted silently"
    fi
  fi

  [ "$V" = FAIL ] && FAILS=$((FAILS+1))
  [ "$I" = FAIL ] && FAILS=$((FAILS+1))
  printf '%-17s %-6s %-8s %-27s %s\n' "$t" "$V" "$I" "$IV" "$VS"
done

echo
if [ "$RC" -ne 0 ]; then
  echo "minici exited with status $RC; stderr:"
  head -n 5 "$FIX/stderr.log"
  FAILS=$((FAILS+1))
fi

if [ "$FAILS" -eq 0 ]; then
  echo "RESULT: PASS"
  exit 0
fi
echo "RESULT: FAIL ($FAILS check(s) failed)"
exit 1
