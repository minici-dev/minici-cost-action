#!/usr/bin/env bash
# Vendor truth for CircleCI via v2 Insights (all branches): per-workflow credits + per-job runs x mean seconds.
# Usage: CIRCLECI_TOKEN=... truth_circleci_insights.sh <org/repo> <last-24-hours|last-7-days|last-30-days>
# Prints one JSON line: {repo,window,runs,jobs,failed_runs,truth_min,truth_credits,truth_usd,fail_pct}. Token is only sent as a header.
set -u
repo=$1; win=$2; slug=gh/$repo; API=https://circleci.com/api/v2/insights/$slug
H="Circle-Token: ${CIRCLECI_TOKEN:?}"
pages() { # $1 base url -> concatenated items (all pages)
  local url=$1 tok="" out="" body
  for _ in $(seq 1 20); do
    body=$(curl -gs -m 60 -H "$H" "$url${tok:+&page-token=$tok}")
    jq -e '.items' <<<"$body" >/dev/null 2>&1 || { echo "non-JSON from $url" >&2; return 1; }
    out+=$(jq -c '.items[]' <<<"$body")$'\n'
    tok=$(jq -r '.next_page_token // ""' <<<"$body"); [ -z "$tok" ] && break
  done
  printf '%s' "$out"
}
wfs=$(pages "$API/workflows?reporting-window=$win&all-branches=true") || exit 2
secs=0; jobs=0
while read -r wf; do
  [ -z "$wf" ] && continue
  enc=$(jq -rn --arg n "$wf" '$n|@uri')
  js=$(pages "$API/workflows/$enc/jobs?reporting-window=$win&all-branches=true") || exit 2
  r=$(jq -s '[.[]|{r:.metrics.total_runs, s:(.metrics.total_runs*.metrics.duration_metrics.mean)}]|{r:(map(.r)|add//0), s:(map(.s)|add//0)}' <<<"$js")
  secs=$(jq -n "$secs + $(jq .s <<<"$r")"); jobs=$((jobs + $(jq .r <<<"$r")))
done < <(jq -r '.name' <<<"$wfs")
jq -sc --arg repo "$repo" --arg win "$win" --argjson secs "$secs" --argjson jobs "$jobs" '
  {repo:$repo, window:$win, runs:(map(.metrics.total_runs)|add//0), jobs:$jobs, failed_runs:(map(.metrics.failed_runs)|add//0),
   truth_min:($secs/60*100|round/100), truth_credits:(map(.metrics.total_credits_used)|add//0)}
  | .truth_usd=(.truth_credits*0.0006*10000|round/10000) | .fail_pct=(if .runs>0 then (.failed_runs*1000/.runs|round/10) else 0 end)' <<<"$wfs"
