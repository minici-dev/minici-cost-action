# MiniCI accuracy vs GitHub Actions usage, 2026-11-22 (UTC)

Ground truth: `headline` column of the evidence `manifest.csv` (GitHub Actions usage page, 22/11/2026 to 22/11/2026, UTC, no filters). Truth jobs = UI "Total job runs", which excludes skipped jobs.

minici numbers: the 1-day window metrics files `gh-actions-evidence/live/<owner__repo>.window_1d_2026-11-22.metrics.json` (`billed_minutes`, `job_runs`). A fresh live run was not made in this pass; the live Bash call was refused by the permission system (see the results file).

## Result

| repo | truth minutes | minici minutes | % error | truth jobs | minici jobs | status |
|---|---:|---:|---:|---:|---:|---|
| pydantic/pydantic | 449 | 449 | 0.0% | 120 | 120 | exact |
| denoland/deno | 95 | 95 | 0.0% | 10 | 10 | exact |
| freeCodeCamp/freeCodeCamp | 56 | 56 | 0.0% | 13 | 13 | exact |
| microsoft/vscode | 12599 | 12608 | +0.07% | 2731 | 2761 | jobs +1.1%, within 5% |
| supabase/supabase | 1398 | 1403 | +0.36% | 748 | 776 | jobs +3.7%, within 5% |
| ggml-org/llama.cpp | 38431 | 5772 | -85.0% | 3566 | 562 | **OPEN: window file is a `sampled_00-06Z` slice** |

## llama.cpp (-85%): not a full-day number

- The window file's `window.mode` is `sampled_00-06Z`, not `full`. It covers only 00:00-06:00 UTC, and it reports 2055 runs. The UI total covers the whole day.
- No code in `crates/minici/src` writes a `sampled_` mode. The current code marks an incomplete window as `partial` ("API page cap reached before window start"), so this file was not produced by the current CLI.
- The current code still has a real limit. Live sync is capped at 1000 runs and 10 pages (`telemetry.rs`, `max_pages`), and llama.cpp had 2055 runs that day. A full-day figure needs hourly `created=` sharding, which is a feature change. It was not made here because it cannot be verified without a live run.

## Other notes

- pydantic: `jobs_all` is 178 in the window file (skipped jobs included). `job_runs` is 120 (skipped excluded), which matches the UI.
- supabase: the jobs file has 923 jobs, 147 skipped, leaving 776. That equals minici's `job_runs`. The UI shows 748, a 28-job gap. Reruns (81 jobs with `run_attempt` >= 2) and cancelled jobs (67) do not account for it. Cause not confirmed.
- Timezone: every window is UTC on both sides, so there is no offset error.
- Rounding: billed minutes use per-job `ceil(seconds/60)`.

## Open items

- llama.cpp: run a full-day live sync, or add hourly sharding, then regenerate the llama row.
- supabase: confirm the UI's job-run definition for the 28-job gap.
