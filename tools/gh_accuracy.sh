#!/usr/bin/env bash
# Usage: tools/gh_accuracy.sh MINICI_BIN OUT_CSV owner/repo DAYS
# Runs `minici sync` (writes .minici/github_window_audit.json), fetches vendor truth for the SAME sampled runs, appends one CSV row.
set -u; BIN=$1; CSV=$2; r=$3; d=$4; here="$(cd "$(dirname "$0")" && pwd)"
rem=$(gh api rate_limit --jq .resources.core.remaining); reset=$(gh api rate_limit --jq .resources.core.reset)
if [ "$rem" -lt 150 ]; then echo "quota $rem; sleeping until reset" >&2; sleep $((reset-$(date +%s)+10)); fi
[ -s "$CSV" ] || echo "repo,window,truth_min,minici_min,truth_usd,minici_usd,delta_pct,root_cause,usd_delta_pct,runs_sampled,jobs_truth,jobs_minici" > "$CSV"
w=/tmp/t25/run/${r/\//__}_${d}d; rm -rf "$w"; mkdir -p "$w"
"$BIN" sync --repo "$r" --days "$d" --max-runs 300 --path "$w" --format json >/dev/null 2>"$w/err" || { echo "sync failed $r $d" >&2; exit 1; }
a="$w/.minici/github_window_audit.json"; [ -s "$a" ] || { echo "no audit for $r $d" >&2; exit 1; }
ids=$(jq -r '.sampled_run_ids|join(",")' "$a")
t=$("$here/gh_truth.sh" "$r" "$ids")
echo "$t" | jq -r --argjson m "$(cat "$a")" --arg r "$r" --arg w "${d}d" '
  def pct(a;b): if b==0 then (if a==0 then 0 else 100 end) else ((a-b)/b*10000|round)/100 end;
  [$r,$w,.truth_min,$m.billed_mins,.truth_usd,$m.usd,pct($m.billed_mins;.truth_min),"",pct($m.usd;.truth_usd),($m.sampled_run_ids|length),.jobs,$m.jobs]|@csv' | tee -a "$CSV"
echo "$t" > "$w/truth.json"
