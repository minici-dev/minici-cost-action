#!/usr/bin/env bash
# Re-run the blog 01 GitHub Actions benchmark: build minici from this checkout, measure each repo for one
# UTC day with `minici breakdown --live`, compare against the GitHub job data for the same day, and write
# docs/blog/data/benchmark-<RUN_DATE>.csv. Usage: scripts/refresh_benchmark.sh [DATE] [owner/repo ...]
# Env: TRUTH_DIR (cached GitHub job JSONL, default ../../../gh-actions-evidence/live), RUN_DATE (output file date),
#      MINICI_JSON_DIR (reuse <owner__repo>.json already pulled instead of calling the API again).
# Needs gh auth or GITHUB_TOKEN for the live pull. Blocked rows (sampled or missing truth) skip the live pull.
# Comparison is in billed minutes (rate-free) and monthly USD. minici_usd_month is minici's own
# gross_monthly_compute_cost_usd from --format json (the headline users see), NOT minutes x rates.
# truth_usd_month is GitHub truth minutes x list rates x 30 (minici's "1d actuals x 30/1" convention).
set -u; cd "$(dirname "$0")/.."
DATE=${1:-2026-11-22}; shift 2>/dev/null || true
REPOS=${*:-"microsoft/vscode flutter/flutter ollama/ollama huggingface/transformers vercel/next.js langchain-ai/langchain n8n-io/n8n supabase/supabase home-assistant/core pydantic/pydantic"}
TRUTH_DIR=${TRUTH_DIR:-../../../gh-actions-evidence/live}
WORK=${MINICI_JSON_DIR:-$(mktemp -d /tmp/refresh_benchmark.XXXXXX)}; mkdir -p "$WORK"
MINICI=crates/minici/target/release/minici
# GitHub-hosted list rates (USD/min) from pricing/github.csv; labels not listed bill $0 (self-hosted/third-party)
RATES='{"ubuntu-latest":0.006,"ubuntu-24.04":0.006,"ubuntu-22.04":0.006,"windows-latest":0.01,"macos-latest":0.062,"macos-15-intel":0.062,"vscode-large-runners-ubuntu-8-core":0.022,"vscode-large-runners-ubuntu-8-core-merge-queue":0.022,"vscode-large-runners-windows-8-core":0.042,"vscode-large-runners-windows-8-core-merge-queue":0.042}'
OUT=${OUT:-docs/blog/data/benchmark-${RUN_DATE:-$(date +%F)}.csv}
(cd crates/minici && cargo build --release -q 2>/dev/null) || { echo "build failed" >&2; exit 1; }
# header written once so repos can be run one at a time (delete $OUT first for a fresh table)
[[ -s "$OUT" ]] || echo "repo,window_utc,window_mode,truth_job_runs,minici_job_runs,truth_min,minici_min,min_diff_pct,truth_usd_month,minici_usd_month,usd_diff_pct,blog_posted_usd_month,blog_vs_truth_pct,unmapped_billed_min_truth_minici,status" > "$OUT"
for r in $REPOS; do
  s=${r/\//__}; cache="$TRUTH_DIR/${s}__${DATE}.jobs.jsonl"; mode=$(cut -d' ' -f1 "$TRUTH_DIR/${s}__${DATE}.mode" 2>/dev/null)
  status=OK
  # only full-day truth is comparable; sampled (00-06Z) or missing caches skip the live pull to save API quota
  if [[ "$mode" == sampled* || ! -s "$cache" ]]; then status="BLOCKED_TRUTH_${mode:-missing}"
  elif [[ ! -s "$WORK/$s.json" ]]; then "$MINICI" breakdown --repo "$r" --live --refresh --date "$DATE" --max-runs 1000 --format json --out-file "$WORK/$s.json" >/dev/null 2>"$WORK/$s.err" || status=MINICI_FAILED; fi
  mini=$(jq -c --argjson rates "$RATES" '.metrics as $m | {mode:$m.window.mode, runs:$m.job_runs, min:$m.billed_minutes,
     usd:.gross_monthly_compute_cost_usd,
     unmapped_min:([$m.minutes_by_runner|to_entries[]|select($rates[.key]==null)|.value]|add // 0)}' "$WORK/$s.json" 2>/dev/null) || mini='{}'
  # blank job records (id null) carry no minutes and are skipped
  truth='{}'; [[ "$status" != BLOCKED* ]] && truth=$(jq -s -c --argjson rates "$RATES" 'def secs: if .completed_at and .started_at then ([(.completed_at|fromdate)-(.started_at|fromdate),0]|max) else 0 end;
     def bill: ((secs+59)/60|floor);
     map(select(.conclusion!="skipped" and .id!=null)) as $j
     | ($j|group_by(.labels|join("|"))|map({key:(.[0].labels|join("|")), value:(map(bill)|add)})|from_entries) as $m
     | {runs:($j|length), min:($m|to_entries|map(.value)|add//0),
        usd:($m|to_entries|map(.value*($rates[.key]//0))|add//0),
        unmapped_min:($m|to_entries|map(select($rates[.key]==null)|.value)|add//0)}' "$cache" 2>/dev/null) || truth='{}'
  # OK only when both sides are comparable: minici window full, and every truth job has a runner label
  if [[ "$status" == OK ]]; then
    if [[ "$(jq -r '.metrics.window.mode // ""' "$WORK/$s.json" 2>/dev/null)" != full ]]; then status=MINICI_PARTIAL_WINDOW
    elif [[ "$(jq -s '[.[]|select(.id!=null and .conclusion!="skipped" and ((.labels//[])|length)==0)]|length' "$cache" 2>/dev/null)" != 0 ]]; then status=TRUTH_UNLABELLED_JOBS
    fi
  fi
  posted=$(awk -F, -v r="$r" '$1==r{print $3}' docs/blog/data/blog-posted-2026-11-22.csv)
  row=$(jq -rn --arg r "$r" --arg d "$DATE" --arg st "$status" --arg posted "${posted:-0}" --argjson m "${mini:-{\}}" --argjson t "${truth:-{\}}" '
     def pct(a;b): if (b//0)==0 then "n/a" else (((a-b)/b)*100*100|round/100|tostring) end;
     ($m.usd//0) as $mu | (($t.usd//0)*30) as $tu | ($posted|tonumber) as $pu |
     [$r,$d,($m.mode//"n/a"),($t.runs//"n/a"),($m.runs//"n/a"),($t.min//"n/a"),($m.min//"n/a"),
      pct($m.min//0;$t.min//0), (if $t.usd==null then "n/a" else $tu*100|round/100 end),
      (if $m.usd==null then "n/a" else $mu*100|round/100 end), pct($mu;$tu), $pu, pct($pu;$tu),
      ((($t.unmapped_min//"n/a")|tostring)+"/"+(($m.unmapped_min//"n/a")|tostring)), $st] | @csv')
  echo "$row" >> "$OUT"; echo "$row"
done
echo "wrote $OUT (minici JSON in $WORK)"
