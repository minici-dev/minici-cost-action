#!/usr/bin/env bash
# GitHub Actions vendor truth (jobs API, filter=all) for a given set of run ids.
# Usage: tools/gh_truth.sh owner/repo run_id,run_id,...  -> prints one JSON line (same run sample minici audited).
# Billing: per-job ceil(sec/60), skipped excluded, ALL attempts (filter=all). Cache: gh-actions-evidence/live/github_t25/
set -u
r=$1; ids=$(echo "$2" | tr ',' ' ')
OUT="$(cd "$(dirname "$0")/../../../../gh-actions-evidence/live" && pwd)/github_t25"; mkdir -p "$OUT"
slug=${r/\//__}; days=0; total=0
for id in $ids; do
  f="$OUT/${slug}__run_$id.jsonl"
  if [ ! -s "$f" ]; then
    gh api --paginate "repos/$r/actions/runs/$id/jobs?per_page=100&filter=all" \
      --jq '.jobs[]|{run_id,run_attempt,id,name,conclusion,labels:(.labels//[]),runner_name,started_at,completed_at}|@json' > "$f.tmp" 2>/dev/null \
      && mv "$f.tmp" "$f" || { rm -f "$f.tmp"; echo "truth fetch failed run $id" >&2; exit 3; }
  fi
done
for id in $ids; do cat "$OUT/${slug}__run_$id.jsonl"; done | jq -s --arg r "$r" --argjson days "$days" --argjson total "${total:-0}" --argjson sampled "$(echo $ids | wc -w | tr -d ' ')" '
  def secs: if .completed_at and .started_at then ([(.completed_at|fromdate)-(.started_at|fromdate),0]|max) else 0 end;
  def lab: (.labels|map(ascii_downcase)|join("|"));
  def cores: (lab|capture("(?<n>[0-9]+)-?cores?")|.n|tonumber) // 2;
  def hosted: (.runner_name//"") as $n | ($n|test("^(GitHub Actions|Hosted Compute Agent)"));
  def rate: lab as $l
    | if ($l|test("s390x|ppc64le|riscv64|self-hosted")) then 0
      elif ($l|test("(^|\\|)(ubuntu|windows|macos)")|not) and (hosted|not) then 0
      elif ($l|test("macos")) then (if ($l|test("xlarge")) then 0.16 elif ($l|test("large|intel")) then 0.08 else 0.062 end)
      elif ($l|test("windows")) then (if ($l|test("arm")) then 0.010 else ({"2":0.010,"4":0.022,"8":0.042,"16":0.082,"32":0.162,"64":0.322}[(cores|tostring)] // 0.010) end)
      elif ($l|test("slim")) then 0.002
      elif ($l|test("arm")) then ({"2":0.005,"4":0.008,"8":0.014,"16":0.026,"32":0.050,"64":0.098}[(cores|tostring)] // 0.005)
      else ({"2":0.006,"4":0.012,"8":0.022,"16":0.042,"32":0.082,"64":0.162,"96":0.252}[(cores|tostring)] // 0.006) end;
  map(select(.conclusion!="skipped")) as $j |
  {repo:$r,days:$days,runs_in_window:$total,runs_sampled:$sampled,jobs:($j|length),
   failure_rate_pct:((($j|map(select(.conclusion=="failure"))|length)*1000/([($j|length),1]|max)|round)/10),
   truth_min:($j|map((secs+59)/60|floor)|add//0),
   truth_usd:((($j|map(((secs+59)/60|floor)*rate)|add//0)*10000|round)/10000),
   minutes_by_label:($j|group_by(lab)|map({key:.[0]|lab,value:(map((secs+59)/60|floor)|add)})|from_entries)}'
