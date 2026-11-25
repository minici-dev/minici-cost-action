#!/usr/bin/env bash
# Offline: rebuild a CSV from cached run dirs (/tmp/t25/run/<slug>_<d>d/.minici/github_window_audit.json) + cached truth. Usage: gh_rebuild_csv.sh OUT_CSV DAYS
set -u; CSV=$1; d=$2; here="$(cd "$(dirname "$0")" && pwd)"
echo "repo,window,truth_min,minici_min,truth_usd,minici_usd,delta_pct,root_cause,usd_delta_pct,runs_sampled,jobs_truth,jobs_minici" > "$CSV"
for w in /tmp/t25/run/*_${d}d; do a="$w/.minici/github_window_audit.json"; [ -s "$a" ] || continue
  r=$(jq -r .repo "$a"); t=$("$here/gh_truth.sh" "$r" "$(jq -r '.sampled_run_ids|join(",")' "$a")")
  echo "$t" | jq -r --argjson m "$(cat "$a")" --arg r "$r" --arg w "${d}d" '
  def pct(a;b): if b==0 then (if a==0 then 0 else 100 end) else ((a-b)/b*10000|round)/100 end;
  [$r,$w,.truth_min,$m.billed_mins,.truth_usd,$m.usd,pct($m.billed_mins;.truth_min),"",pct($m.usd;.truth_usd),($m.sampled_run_ids|length),.jobs,$m.jobs]|@csv' >> "$CSV"
done
