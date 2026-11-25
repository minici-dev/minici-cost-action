#!/usr/bin/env bash
# T53: `minici ask` LLM rephrase is opt-in, grounded in the engine JSON, and falls back on failure.
# Run from the repo root. No API key is set or printed (local Ollama needs none).
set -u
[ -d crates/minici ] || { echo "run from the repo root (crates/minici not found)"; exit 1; }
M="$(pwd)/crates/minici/target/debug/minici"
Q="How much do we save migrating to ARM64 runners?"
fail=0
WORK="$(mktemp -d /tmp/t53-verify.XXXXXX)"
MOCK_PID=""
trap 'rm -rf "$WORK"; [ -n "$MOCK_PID" ] && kill "$MOCK_PID" 2>/dev/null' EXIT

echo "== build =="
(cd crates/minici && cargo build -q 2>&1 | grep -E '^error') && { echo "BUILD FAILED"; exit 1; }

echo "== unit tests: mock HTTP success, timeout, invented number -> fallback =="
TEST_OUT=$(cd crates/minici && env -i PATH="$PATH" HOME="$HOME" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" cargo test llm:: 2>&1)
echo "$TEST_OUT" | grep -E '^test llm::|test result' | sed 's/^/  /'
echo "$TEST_OUT" | grep -q 'test result: ok. 6 passed' && echo "OK: llm unit tests pass" || { echo "FAIL: llm unit tests"; fail=1; }

echo "== showcase copy: tests/fixtures/ci/github-actions =="
SHOW="$WORK/showcase"
mkdir -p "$SHOW" && cp -R tests/fixtures/ci/github-actions/. "$SHOW/"

echo "== template answer (no LLM env) =="
env -u MINICI_LLM_URL -u MINICI_LLM_MODEL -u MINICI_LLM_KEY "$M" ask "$Q" --path "$SHOW" --format json > "$WORK/engine.json" 2>"$WORK/engine.err"
[ -s "$WORK/engine.json" ] || { echo "FAIL: template ask produced no output"; cat "$WORK/engine.err"; exit 1; }
python3 -I -c 'import json,sys; a=json.load(open(sys.argv[1])); print("  answer_source:", a["answer_source"]); print("  headline:", a["headline_answer"])' "$WORK/engine.json"

if curl -fsS -m 3 http://localhost:11434/api/tags 2>/dev/null | grep -q 'qwen2.5:7b"'; then
  BACKEND="local Ollama qwen2.5:7b"
  export MINICI_LLM_URL=http://localhost:11434/v1 MINICI_LLM_MODEL=qwen2.5:7b
else
  BACKEND="mock OpenAI-compatible server (Ollama not reachable)"
  PORT=18431
  cat > "$WORK/mock_llm.py" <<'PY'
import http.server, json, sys

REPLY = ("Moving the one workflow to ARM64 saves about $8.23/mo of potential compute, "
         "with compute going from $101.32/mo to $98.29/mo.")

class Handler(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        self.rfile.read(int(self.headers.get("Content-Length", 0)))
        body = json.dumps({"choices": [{"index": 0, "message": {"role": "assistant", "content": REPLY}}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass

http.server.HTTPServer(("127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
PY
  python3 -I "$WORK/mock_llm.py" "$PORT" >/dev/null 2>&1 &
  MOCK_PID=$!
  sleep 1
  export MINICI_LLM_URL="http://127.0.0.1:$PORT/v1" MINICI_LLM_MODEL=mock-grounded
fi

echo "== ask with LLM: $BACKEND =="
"$M" ask "$Q" --path "$SHOW" --format json > "$WORK/answer.json" 2>"$WORK/answer.err"
[ -s "$WORK/answer.json" ] || { echo "FAIL: LLM ask produced no output"; cat "$WORK/answer.err"; exit 1; }
python3 -I -c 'import json,sys; a=json.load(open(sys.argv[1])); print("  answer_source:", a["answer_source"]); print("  headline:", a["headline_answer"]); [print("  bullet:", b) for b in a["bullet_receipts"]]' "$WORK/answer.json"

echo "== check: every \$ figure in the delivered answer appears in the engine JSON =="
GROUNDED=$(python3 -I -c '
import json, re, sys
engine = json.load(open(sys.argv[1]))
answer = json.load(open(sys.argv[2]))
known = [float(n.replace(",", "")) for n in re.findall(r"\d[\d,]*(?:\.\d+)?", json.dumps(engine))]
text = " ".join([answer["headline_answer"]] + answer["bullet_receipts"])
figs = re.findall(r"\$-?(\d[\d,]*(?:\.\d+)?)([A-Za-z]?)", text)
ok = True
for num, suffix in figs:
    if suffix or not any(abs(k - float(num.replace(",", ""))) < 0.005 for k in known):
        ok = False
print("yes" if ok else "no")
' "$WORK/engine.json" "$WORK/answer.json")
echo "numbers grounded: $GROUNDED"
[ "$GROUNDED" = yes ] || { echo "FAIL: ungrounded \$ figure in delivered answer"; fail=1; }

SRC=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["answer_source"])' "$WORK/answer.json")
case "$SRC" in
  llm:*) echo "OK: LLM reply accepted ($SRC)" ;;
  "template (LLM fallback:"*) echo "OK: LLM reply rejected, template kept ($SRC)" ;;
  *) echo "FAIL: unexpected answer_source: $SRC"; fail=1 ;;
esac

[ $fail -eq 0 ] && echo "RESULT: PASS" || echo "RESULT: FAIL"
exit $fail
