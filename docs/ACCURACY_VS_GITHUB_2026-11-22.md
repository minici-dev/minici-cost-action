# MiniCI accuracy vs GitHub Actions usage, 2026-11-22 (UTC)

Ground truth: `headline` column of the evidence `manifest.csv` (GitHub Actions usage page, 22/11/2026 to 22/11/2026, UTC, no filters). Job column = UI "Total job runs" (excludes skipped jobs).

minici: `breakdown --repo <slug> --live --refresh --date 2026-11-22 --max-runs 1000 --format json`, `metrics` block. Run with `GITHUB_TOKEN` from `gh auth token` (never printed).

## Result

| repo | truth minutes | minici minutes | % error | truth jobs | minici jobs | status |
|---|---:|---:|---:|---:|---:|---|
| pydantic/pydantic | 449 | 449 | 0.0% | 120 | 120 | exact |
| denoland/deno | 95 | 95 | 0.0% | 10 | 10 | exact |
| freeCodeCamp/freeCodeCamp | 56 | 56 | 0.0% | 13 | 13 | exact |
| microsoft/vscode | 12599 | 12572 | -0.2% | 2731 | 2745 | within 5% |
| supabase/supabase | 1398 | 1404 | +0.4% | 748 | 777 | jobs +3.9%, within 5% |
| ggml-org/llama.cpp | 38431 | 16029 | -58.3% | 3566 | 1577 | **FAIL: API page cap** |

Window mode for every row is `full` except llama.cpp, which is `partial` ("API page cap reached before window start").

## Bug found and fixed (before this run)

Live syncs were counting runs outside the requested day. Two causes, both in `crates/minici/src/telemetry.rs`:

1. **Run objects were cut in half.** Run bodies were split on `{"id":`. Pull-request runs contain nested `{"id":` objects (`pull_requests[].head.repo`) before `created_at`, so `created_at` was lost. A run with no `created_at` skipped the window check and was counted. Before the fix, deno showed 12 runs and 4720 min against truth 1 run and 95 min. Fix: `split_run_objects` keeps each top-level run (`<digits>,"name":`) whole. Regression test: `split_run_objects_keeps_created_at_after_nested_ids`.
2. **Busy repos never reached the day.** The runs list is newest-first with a 1000-run cap, so supabase, vscode and llama returned 0 runs for 22 Nov. Fix: absolute windows send `created=<from>..<to>` on the runs URLs. Rolling windows are unchanged.

Commit `877563c` on `t/T02`. The four T17 window commits (`0c63683`, `2d0550f`, `fff21a9`, `284f3d9`) were cherry-picked onto this branch first, because `--date` only existed on `t/T17`.

## Explanations for the remaining errors

- **vscode (-0.2% minutes, +0.5% jobs):** within tolerance. Not investigated further.
- **supabase (+3.9% jobs):** 777 vs 748 job runs. Minutes are within 0.4%. The evidence jobs file also has 776 non-skipped rows against the UI's 748, and 3 rows with null timestamps. The UI and the API appear to disagree slightly on job-run counting. Cause not confirmed.
- **llama.cpp (-58%): not fixed.** The day had 2055 runs. `--max-runs` is clamped to 1000 and pagination stops at 10 pages, so the cap is hit before the window is covered. The result is `partial`. Covering this needs more pages or per-day sharding, which is a feature change and was not made here. The `gh-actions-evidence/live` llama metrics file is itself a `sampled_00-06Z` sample, so it cannot be used as a full-day truth check either.
- **pydantic jobs_all = 140 (not 178):** minici drops runs whose conclusion is `skipped` before counting jobs. This does not affect billed minutes or job runs.
- **Reruns:** none. All pydantic jobs in the evidence file have `run_attempt = 1`.
- **Timezone:** window is UTC for both sides, so no offset error.
- **Rounding:** billed minutes use per-job `ceil(seconds/60)`, as in the evidence files.

## Open questions

- llama.cpp: raise the page cap, or shard the window by hour with `created=`, to reach 2055 runs?
- supabase: which job-run definition does the UI use for the +29 difference?
- `telemetry.rs` still splits pull and job bodies on `{"id":`. Jobs did not show the problem in these runs, but pull-request parsing may have the same issue.
