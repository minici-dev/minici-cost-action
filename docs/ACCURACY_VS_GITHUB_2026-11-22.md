# Accuracy vs GitHub UI 2026-11-22

Window: 2026-11-22 to 2026-11-22, UTC, `minici breakdown --date 2026-11-22 --tz UTC --max-runs 1000`.
Truth: `manifest.csv` `headline` (GitHub UI "Total minutes" / "Total job runs").

| Repo | Truth minutes | Minici minutes | % error | Truth jobs | Minici jobs |
|------|---------------|----------------|---------|------------|-------------|
| supabase/supabase | 1398 | 1404 | +0.4% | 748 | 777 |
| freeCodeCamp/freeCodeCamp | 56 | 56 | 0.0% | 13 | 13 |
| microsoft/vscode | 12599 | 12572 | -0.2% | 2731 | 2745 |
| pydantic/pydantic | 449 | 449 | 0.0% | 120 | 120 |
| ggml-org/llama.cpp | 38431 | 17176 | -55.3% | 3566 | 1636 |
| denoland/deno | 95 | 95 | 0.0% | 10 | 10 |

## Errors above 5%

- **llama.cpp (-55%): run cap, not billing math.** The day has more runs than the 1000-run cap. Minici sets `partial` with "API page cap reached before window start". The cap counts skipped and no-op runs too: 766 runs were counted, so about 234 of the 1000 were skipped (inferred from the cap check in `telemetry.rs`). Fix: query the Actions runs API in hourly `created=` slices. Not done in this ticket.

## Notes on smaller gaps

- **supabase jobs (+3.9%)**: minici 777 vs UI 748. The per-job file gives 776 non-skipped jobs and 1403 billed minutes, so the UI job count is 28 below the per-job count even after skipped jobs are excluded. Minutes are within 0.4%.
- **vscode**: the per-job file has three interleaved GitHub "Server Error" bodies, so the per-job cross-check is incomplete. Per-job non-skipped gives 2758 jobs and 12608 minutes, and minici is within 0.2% of the UI headline.

## Per-job cross-check (non-skipped jobs, billed = sum of ceil(seconds/60))

| Repo | Jobs | Billed min |
|------|------|------------|
| supabase | 776 | 1403 |
| freeCodeCamp | 13 | 56 |
| vscode | 2758 (3 error pages skipped) | 12608 |
| pydantic | 120 | 449 |
| llama.cpp | 562 (sampled 00-06Z file only) | 5772 |
| deno | 10 | 95 |

Five of six repos match the UI on minutes within 0.4%. llama.cpp stays open for the run-cap reason above.
