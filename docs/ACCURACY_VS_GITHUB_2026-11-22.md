# MiniCI accuracy vs GitHub Actions usage, 2026-11-22 (UTC)

Ground truth: `headline` column of the evidence `manifest.csv` (GitHub Actions usage page,
period 22/11/2026 to 22/11/2026, timezone UTC, no filters). The CSV exports are missing from the
evidence folder, so only the headline totals are available.

## Result

| repo | truth minutes | minici minutes | % error | truth jobs | minici jobs | minici data source |
|---|---:|---:|---:|---:|---:|---|
| supabase/supabase | 1398 | n/a | n/a | 748 | n/a | live_telemetry |
| freeCodeCamp/freeCodeCamp | 56 | n/a | n/a | 13 | n/a | live_telemetry |
| microsoft/vscode | 12599 | n/a | n/a | 2731 | n/a | static_heuristic (live sync failed) |
| pydantic/pydantic | 449 | n/a | n/a | 120 | n/a | live_telemetry |
| ggml-org/llama.cpp | 38431 | n/a | n/a | 3566 | n/a | live_telemetry |
| denoland/deno | 95 | n/a | n/a | 10 | n/a | live_telemetry |

No percentage error can be computed. `minici breakdown` does not emit a minutes total or a job-run
count for any time window, so there is no minici value to compare against the truth.

## Why the minici columns are n/a

1. **No day-scoped window.** `breakdown --days N` is a rolling window ending at the current time
   (`crates/minici/src/telemetry.rs`, `cutoff_window = now - N*86400`). There is no `--date` or
   `--since/--until`. A window that starts at 22 Nov 00:00 UTC also includes 23 and 24 Nov.
2. **No total output.** The JSON output is a cost model: `billed_mins_per_run` (a per-run average),
   `monthly_runs` (extrapolated), and `monthly_billed_mins`. None of these is the sum of billed
   minutes or the count of jobs in a window.
3. **Run-count cap.** `--max-runs` is capped at 1000. On 22 Nov, GitHub recorded 2055 workflow
   runs for llama.cpp, so even a rolling window could not cover the day.

Reference only (GitHub API `actions/runs?created=2026-11-22..2026-11-22`, UTC; these are workflow
runs, not jobs, so they are not comparable to the manifest's job-run column):
supabase 781, freeCodeCamp 4, vscode 534, pydantic 12, llama.cpp 2055, deno 9.

## Defects found while running the CLI

- **`--live` is required for real data.** Without it, `breakdown` returns
  `provenance_mode: static_heuristic` with `monthly_runs: 433.0` for every repo. The numbers look
  plausible and are not from the repo's runs.
- **Silent fallback.** A failed live sync (`telemetry.rs`, `runs_p1_resp is None`) drops to the static
  heuristic without any warning.
- **Hard 6 s curl cap.** `http_get_with_etag_inner` ran `curl -m 6`. The vscode runs page 1
  (~1.8 MB) measured 5.9–6.3 s from curl directly, so it was aborted. The cap is now 30 s
  (`telemetry.rs`, `-m` argument). This is not sufficient on its own: vscode still falls back to
  static after the change, so the cause of that second failure is unresolved.

## Open questions

- Should the CLI gain a UTC-day mode (`--date YYYY-MM-DD`) that sums billed minutes and job runs
  for that day? That is a feature, not a bug fix, so it was not implemented here.
- What causes the vscode live sync to fail after the timeout change? Needs a traced run of
  `sync_github_live_telemetry_window` for that repo.
- Should `breakdown` warn or refuse when it falls back to `static_heuristic`?
