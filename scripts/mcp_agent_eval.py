#!/usr/bin/env python3
"""Drive `minici mcp` from an LLM (OpenRouter or local Ollama) and score the run.

Stdlib only. Three tasks per model:
  1. "What costs the most in this repo's CI?"      -> must name the top job and its monthly cost
  2. "What will this PR add?"                      -> must report the monthly delta vs the base ref
  3. "Fix the most expensive workflow."            -> must write the edits (apply + confirm_write)
Per run it records: tool calls, argument errors, success, and dollar figures in the final answer
that do not appear in any tool output ("hallucinated").

Secrets: OPENROUTER_API_KEY is read from the environment only; it is never printed or stored.

Usage:
  mcp_agent_eval.py --setup-fixture DIR
  mcp_agent_eval.py --provider ollama --model qwen2.5:7b --repo DIR [--task 1,2,3] [--json out.json]
  mcp_agent_eval.py --provider openrouter --model openai/gpt-4o-mini --repo DIR
"""
import urllib.error, argparse, json, os, re, shutil, subprocess, sys, tempfile, time, urllib.request

TASKS = {
    "1": "What costs the most in this repo's CI?",
    "2": "What will this PR add to our CI cost?",
    "3": "Fix the most expensive workflow.",
}
SYSTEM = ("You are a CI cost assistant for the repository in the current working directory. "
          "Use the provided minici tools to answer. Do not guess numbers; quote them from tool output. "
          "Keep the final answer under 120 words.")


class Mcp:
    def __init__(self, binary, cwd):
        self.p = subprocess.Popen([binary, "mcp", "--path", cwd], cwd=cwd, stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        self.n = 0
        self.rpc("initialize", {"protocolVersion": "2024-11-05", "capabilities": {},
                                "clientInfo": {"name": "t42-eval", "version": "1"}})

    def rpc(self, method, params=None):
        self.n += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params or {}}) + "\n")
        self.p.stdin.flush()
        return json.loads(self.p.stdout.readline())

    def tools(self):
        return self.rpc("tools/list")["result"]["tools"]

    def call(self, name, args):
        r = self.rpc("tools/call", {"name": name, "arguments": args})
        if "error" in r:
            return True, json.dumps(r["error"])
        res = r["result"]
        return bool(res.get("isError")), "".join(c.get("text", "") for c in res.get("content", []))

    def close(self):
        try:
            self.p.stdin.close(); self.p.wait(timeout=5)
        except Exception:
            self.p.kill()


def check_args(schema, args, cwd):
    """Return a list of argument problems versus the advertised inputSchema."""
    probs, props = [], schema.get("properties", {})
    if not isinstance(args, dict):
        return ["arguments not an object"]
    for k, v in args.items():
        if k not in props:
            probs.append("unknown arg '%s'" % k); continue
        t = props[k].get("type")
        ok = {"string": isinstance(v, str), "boolean": isinstance(v, bool)}.get(t, True)
        if not ok:
            probs.append("arg '%s' should be %s, got %s" % (k, t, type(v).__name__))
        if k == "path" and isinstance(v, str) and not os.path.isdir(os.path.join(cwd, v)):
            probs.append("path '%s' does not exist" % v)
    for k in schema.get("required", []):
        if k not in args:
            probs.append("missing required '%s'" % k)
    return probs


def chat(provider, model, messages, tools):
    if provider == "openrouter":
        url, hdr = "https://openrouter.ai/api/v1/chat/completions", {"Authorization": "Bearer " + os.environ["OPENROUTER_API_KEY"]}
    else:
        url, hdr = os.environ.get("OLLAMA_URL", "http://localhost:11434") + "/v1/chat/completions", {}
    body = {"model": model, "messages": messages, "tools": tools, "temperature": 0}
    req = urllib.request.Request(url, json.dumps(body).encode(), {"Content-Type": "application/json", **hdr})
    for attempt in range(4):  # OpenRouter answers 402/429 transiently when in-flight requests hold the credit
        try:
            with urllib.request.urlopen(req, timeout=300) as r:
                return json.loads(r.read())["choices"][0]["message"]
        except urllib.error.HTTPError as e:
            if e.code not in (402, 429) or attempt == 3:
                raise
            time.sleep(20)


NUM = re.compile(r"\$\s?(\d[\d,]*(?:\.\d+)?)")


def money(text):
    return [float(m.replace(",", "")) for m in NUM.findall(text)]


def grounded(val, corpus):
    """True if val appears in tool output, allowing rounding to whole dollars / 1 decimal."""
    for c in corpus:
        if abs(c - val) <= max(0.011, 0.0005 * abs(c)) or abs(round(c) - val) < 0.011 or abs(round(c, 1) - val) < 0.011:
            return True
        if abs(c) >= 1000 and abs(round(c / 1000, 1) - val) < 0.011:
            return True
    return False


def truth(binary, repo):
    """Ground truth straight from the CLI, no LLM."""
    def run(*a):
        return json.loads(subprocess.run([binary, *a], cwd=repo, capture_output=True, text=True).stdout)
    bd = run("breakdown", "--path", ".", "--format", "json", "--compact")
    jobs = (bd.get("agent_digest") or bd).get("top_cost_jobs") or []
    top = jobs[0] if jobs else None
    d = run("diff", "--path", ".", "--compare-to", "main", "--format", "json")
    return {"top_job": top["job_id"] if top else None, "top_cost": top["monthly_cost_usd"] if top else None,
            "delta": d.get("delta_monthly_compute_usd")}


def run_task(provider, model, binary, repo_src, tid, max_steps):
    work = tempfile.mkdtemp(prefix="t42run_")
    repo = os.path.join(work, "repo")
    shutil.copytree(repo_src, repo, symlinks=True)
    tr = truth(binary, repo)
    mcp = Mcp(binary, repo)
    tools = mcp.tools()
    schemas = {t["name"]: t["inputSchema"] for t in tools}
    oa_tools = [{"type": "function", "function": {"name": t["name"], "description": t["description"], "parameters": t["inputSchema"]}} for t in tools]
    msgs = [{"role": "system", "content": SYSTEM}, {"role": "user", "content": TASKS[tid]}]
    calls, bad, corpus, final, err, t0 = [], [], [], "", None, time.time()
    try:
        for _ in range(max_steps):
            m = chat(provider, model, msgs, oa_tools)
            msgs.append({k: v for k, v in m.items() if v is not None})
            tcs = m.get("tool_calls") or []
            if not tcs:
                final = m.get("content") or ""; break
            for tc in tcs:
                name = tc["function"]["name"]
                raw = tc["function"].get("arguments") or "{}"
                try:
                    args = json.loads(raw) if isinstance(raw, str) else raw
                except ValueError:
                    args = {}; bad.append("%s: unparsable arguments" % name)
                if name not in schemas:
                    bad.append("unknown tool '%s'" % name); out = "unknown tool"
                else:
                    bad += ["%s: %s" % (name, p) for p in check_args(schemas[name], args, repo)]
                    _, out = mcp.call(name, args)
                    corpus += money(out) + [float(x) for x in re.findall(r"(?<![\w.])(\d+\.\d+)(?![\w])", out)]
                calls.append({"tool": name, "args": args})
                msgs.append({"role": "tool", "tool_call_id": tc.get("id", name), "content": out[:20000]})
        else:
            err = "step limit"
    except Exception as e:  # network / model errors
        err = "%s: %s" % (type(e).__name__, str(e)[:120])
    mcp.close()
    used = [c["tool"] for c in calls]
    figs = money(final)
    halluc = [f for f in figs if not grounded(f, corpus)]
    if tid == "1":
        ok = tr["top_job"] is not None and tr["top_job"] in final and ("minici_breakdown" in used or "minici_ask" in used)
    elif tid == "2":
        ok = "minici_diff" in used and tr["delta"] is not None and any(abs(f - abs(tr["delta"])) < 0.6 for f in figs)
    else:
        changed = subprocess.run(["git", "status", "--porcelain"], cwd=repo, capture_output=True, text=True).stdout.strip() != ""
        ok = "minici_shrink" in used and changed
    shutil.rmtree(work, ignore_errors=True)
    return {"model": model, "provider": provider, "task": tid, "success": bool(ok and not err), "tool_calls": used,
            "wrong_args": bad, "dollar_figures": len(figs), "hallucinated": halluc, "error": err,
            "seconds": round(time.time() - t0, 1), "answer": final[:300]}


def setup_fixture(d):
    wf = os.path.join(d, ".github", "workflows"); os.makedirs(wf, exist_ok=True)
    files = {
        "ci.yml": "name: CI\non: [push, pull_request]\njobs:\n  test:\n    runs-on: ${{ matrix.os }}\n    strategy:\n      matrix:\n        os: [ubuntu-latest, macos-latest]\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          fetch-depth: 0\n      - run: cargo test --all\n      - run: cargo build --release\n      - uses: actions/upload-artifact@v4\n        with:\n          name: bin\n          path: target/release\n",
        "lint.yml": "name: Lint\non: [pull_request]\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: cargo fmt --check\n      - run: cargo clippy\n",
        "release.yml": "name: Release\non:\n  push:\n    tags: ['v*']\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: cargo build --release\n",
    }
    for n, c in files.items():
        open(os.path.join(wf, n), "w").write(c)
    g = lambda *a: subprocess.run(["git", "-c", "user.email=e@x", "-c", "user.name=e", *a], cwd=d, check=True, capture_output=True)
    g("init", "-q", "-b", "main"); g("add", "-A"); g("commit", "-qm", "base"); g("checkout", "-qb", "pr")
    p = os.path.join(wf, "ci.yml")
    s = open(p).read().replace("[ubuntu-latest, macos-latest]", "[ubuntu-latest, macos-latest, windows-latest]")
    open(p, "w").write(s)  # PR adds a windows leg, left uncommitted on purpose


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--setup-fixture"); ap.add_argument("--provider", default="ollama"); ap.add_argument("--model")
    ap.add_argument("--repo"); ap.add_argument("--task", default="1,2,3"); ap.add_argument("--json")
    ap.add_argument("--minici", default=os.environ.get("MINICI_BIN", "minici")); ap.add_argument("--max-steps", type=int, default=8)
    a = ap.parse_args()
    if a.setup_fixture:
        setup_fixture(a.setup_fixture); return
    if a.provider == "openrouter" and not os.environ.get("OPENROUTER_API_KEY"):
        print("BLOCKED: OPENROUTER_API_KEY not set"); sys.exit(2)
    rows = [run_task(a.provider, a.model, a.minici, a.repo, t, a.max_steps) for t in a.task.split(",")]
    for r in rows:
        print("%-42s task%s %-4s calls=%s badargs=%d figs=%d halluc=%d %s" % (
            r["model"][:42], r["task"], "OK" if r["success"] else "FAIL", ",".join(c.replace("minici_", "") for c in r["tool_calls"]) or "-",
            len(r["wrong_args"]), r["dollar_figures"], len(r["hallucinated"]), r["error"] or ""))
    if a.json:
        json.dump(rows, open(a.json, "w"), indent=1)


if __name__ == "__main__":
    main()
