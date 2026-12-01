# GitHub Actions Cost Benchmark: 10 of the Largest Open-Source Repos, Checked Against GitHub's Own Job Data

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/github-actions-cost-benchmark-10-largest-open-source-repos`
> - **Meta Title:** `GitHub Actions Cost Benchmark: 10 Large Repos, Re-Measured`
> - **Meta Description:** `GitHub Actions cost benchmark of VS Code, Pydantic, Next.js, Ollama, Supabase and 5 more large GitHub repos. Five are verified against GitHub's job data for 22 Nov 2026. Posted figures were projections, now corrected.`
> - **Target Keywords:** `GitHub Actions cost calculator`, `GitHub Actions pricing per minute 2026`, `CI/CD FinOps`, `GitHub Actions matrix cost`, `reduce GitHub Actions bill`, `GitHub Larger Runners pricing`, `MiniCI`

> **Correction (2026-11-25): the first version of this post presented projections as measurements.**
> - **What was wrong:** the USD per month figures in the first version were static projections (YAML matrix expansion × an assumed PR cadence). We labelled them as if they were measured usage. They were not. For pydantic the projection was $5,395.87/mo against a measured $257.82/mo, about 20 times higher.
> - **What we changed:** every figure is now either (1) measured for one UTC day (2026-11-22) and multiplied by 30, or (2) marked as not verified. The table below shows the old figure, the figure MiniCI displays, and GitHub's own job data side by side. Five repos match GitHub's job data (cost within 0.32%, minutes within 0.36%). vscode's displayed figure is a static estimate, because its measured window was partial. Transformers cannot be compared yet. Three repos are not verified.
> - **Headline fix (T65):** before the fix, MiniCI's measured headline could use YAML-estimated minutes. On pydantic that gave $351.03/mo, +36% against the measured $257.82/mo, while the measured minutes were exact. The numbers below are after the fix.
> - **Also corrected:** the earlier claim that CircleCI matched 30 of 30 repos within 1% was wrong. The current CSV shows 25 of 30. See the accuracy section.

---

## Why CI/CD Cost Remains Invisible Until the End-of-Month Invoice

Most CI/CD platforms report runner charges in monthly billing dashboards rather than inside Pull Requests. A reviewer sees a YAML diff that moves a job to an `8-core` runner or expands a `strategy.matrix`, and sees no dollar impact until the invoice arrives.

**[MiniCI](https://github.com/minici-dev/minici-cost-action)** estimates that impact locally and in CI. It expands workflow matrices, applies list-price runner rates, and posts a non-blocking cost receipt on each Pull Request. This post checks its numbers against GitHub's own job history instead of trusting a model.

---

## Result: Three Numbers Per Repository

Each repository has three figures, all in **USD per month** (one UTC day × 30, the same convention MiniCI uses for live data):

- **(a) Posted:** the figure in the first version of this post. It was a static projection, not a measurement.
- **(b) MiniCI displays:** the headline `gross_monthly_compute_cost_usd` from `minici breakdown --format json`, built from this branch (`minici 0.9.3`, crate version in `crates/minici/Cargo.toml`, includes the T65 headline fix). This is the number a user sees. The minutes it measured are shown next to it. If the window is partial, the headline can fall back to a static estimate, and the table says so.
- **(c) GitHub truth:** the sum of every non-skipped job's billed minutes from the same API data, times the list rate for its runner label.

| Repository | (a) Posted $/mo (projection) | (b) MiniCI displays $/mo | (c) GitHub truth $/mo | (b) vs (c) | (a) vs (c) | Billed min/day (MiniCI / GitHub) | Status |
| :--- | ---: | ---: | ---: | ---: | ---: | :--- | :--- |
| **`pydantic/pydantic`** | $5,395.87 | $257.82 | $257.82 | 0.00% | +1,992.9% | 449 / 449 | matches |
| **`ollama/ollama`** | $2,606.66 | $35.88 | $35.88 | 0.00% | +7,164.9% | 36 / 36 | matches |
| **`langchain-ai/langchain`** | $293.57 | $55.62 | $55.44 | +0.32% | +429.5% | 309 / 309 | matches |
| **`supabase/supabase`** | $284.05 | $97.92 | $97.92 | 0.00% | +190.1% | 1,398 / 1,403 (−0.36%) | matches |
| **`flutter/flutter`** | $94.39 | $1,857.42 | $1,857.42 | 0.00% | −94.9% | 1,975 / 1,975 | matches |
| **Matching subtotal (5 repos)** | **$8,674.54** | **$2,304.66** | **$2,304.48** | **+0.01%** | **+276.4%** | | |
| `microsoft/vscode` | $4,316.14 | $2,691.60 *(static estimate)* | $9,347.94 | −71.2% | −53.8% | 12,629 / 12,608 (+0.17%) | MiniCI's window was partial (2 job fetches failed), so the headline fell back to a YAML estimate |
| `huggingface/transformers` | $579.35 | $24,208.92 *(measured)* | not comparable | n/a | n/a | 143,138 / 1,737,266 | 12,464 of 14,970 GitHub job records have no runner label; truth prices them at $0 |
| `vercel/next.js` | $1,137.92 | not verified | not verified | n/a | n/a | n/a | 13 of 1,020 runs could not be fetched |
| `n8n-io/n8n` | $866.61 | not verified | not verified | n/a | n/a | n/a | full day needs about 2,400 API calls; not run |
| `home-assistant/core` | $1,394.26 | not verified | not verified | n/a | n/a | n/a | full day needs about 5,000 API calls; not run |

**Why the last five rows are not matches:**
- **vscode:** MiniCI's measured minutes match GitHub (+0.17%), but its window was partial (2 job fetches failed), so the displayed headline is the static YAML estimate, $2,691.60/mo. That is 71% below GitHub's $9,347.94. We did not retry it, to save API quota.
- **transformers:** 12,464 of 14,970 GitHub job records have an empty `labels` list. The harness prices them at $0 and counts their 1.73M minutes, while MiniCI's measured $24,208.92 uses a different basis. We cannot say which is right yet.
- **next.js:** our full-day pull is missing 13 of 1,020 runs after repeated API failures, so there is no complete truth figure.
- **n8n and home-assistant:** a full-day check needs about 2,400 and 5,000 API calls. The rate-limit window did not allow it, so they were not run.

The posted figures for the five unverified repos stay in the table only as a record of what we published. Do not quote them as spend.

### Why (b) and (c) agree, and why (a) did not

- **(b) vs (c) is under 0.4% on minutes for every verified repo.** Both sides read the same GitHub job records, so a gap means a parsing or rounding difference. MiniCI's sync fix (T34) handles the largest ones.
- **Supabase's job count is 3.4% below the raw API sum.** MiniCI drops about 26 `cancelled` jobs that ended within a second of starting. Those jobs never ran. Its 1,398 minutes match GitHub's usage figure from the T43 check.
- **(a) vs (c) is our error, not a MiniCI bug.** The posted figures were a model. They assumed every expanded matrix cell runs on every push, at a fixed cadence of 433 runs per month. We published them as if they were measured.

---

## How We Measured

> **How we measured (updated 2026-11-25)**
> - **Window:** 2026-11-22, 00:00:00–23:59:59 UTC (one day). Monthly = day × 30, the convention MiniCI uses for live data.
> - **Build:** `minici 0.9.3` from source (`crates/minici`, branch `t/T66`, which includes the T34 GitHub sync fix and the T65 headline fix). Run with `minici breakdown --repo <slug> --live --refresh --date 2026-11-22 --max-runs 1000 --format json`. Column (b) is that JSON's `gross_monthly_compute_cost_usd`.
> - **Truth data:** GitHub Actions REST API (`/actions/runs` and `/actions/runs/{id}/jobs`, all attempts). Skipped jobs excluded. Billing is `ceil(job seconds / 60)` per job.
> - **Rates:** GitHub list prices from `pricing/github.csv` (checked 2026-11-01): `ubuntu-latest` / `ubuntu-24.04` $0.006/min, `windows-latest` $0.01/min, `macos-latest` $0.062/min, 8-core Linux $0.022/min, 8-core Windows $0.042/min. Self-hosted and third-party runners bill $0 but their minutes still count.
> - **Caveat:** public repositories get standard runners free on GitHub. The dollar figures show what the same workload costs at list price, not what these projects pay.
> - **Raw data:** `docs/blog/data/benchmark-2026-11-25.csv` (measured rows) and `docs/blog/data/blog-posted-2026-11-22.csv` (the posted figures, frozen). Repeat with `scripts/refresh_benchmark.sh 2026-11-22`.

---

## Changelog (2026-11-25)

- **Correction box added.** The first version presented projections as measurements. We replaced them with measured one-day actuals × 30 for five repos and marked the other five as not verified.
- **Method changed:** pydantic moved from $5,395.87 to $257.82/mo, because the posted figure assumed every matrix cell ran on every push. vscode's GitHub truth is $9,347.94/mo, heavier than the posted $4,316.14 because its measured mix of 8-core Linux and Windows jobs is heavier than the model assumed. MiniCI's displayed figure there is $2,691.60, because its partial window fell back to a static estimate.
- **Matching repos (5 of 10):** pydantic, ollama, langchain, supabase, and flutter. MiniCI's displayed cost matches GitHub's job data.
- **Not comparable or not verified (5 of 10):** vscode (MiniCI's partial window showed a static estimate, −71%), transformers (unlabelled GitHub job records), next.js (13 runs missing), n8n and home-assistant (not run). The posted figures are shown for the record only.
- **Harness (T66):** column (b) now reads MiniCI's displayed headline instead of minutes × rates. The table reports status for partial windows and unlabelled truth jobs.
- **Accuracy claim corrected:** CircleCI is 25 of 30 within 1% in `docs/accuracy/circleci.csv`, not 30 of 30.
- **Removed:** the RSS, latency, and CPU columns and the hardware table. They were not re-measured in this refresh.
- **Version:** `minici v0.9.0` → `v0.9.3`.
- **Scripts:** `scripts/refresh_benchmark.sh` now reads the frozen posted figures from `docs/blog/data/blog-posted-2026-11-22.csv`.

---

## Other Providers: GitLab CI and CircleCI

Per-provider accuracy comes from `docs/accuracy/*.csv`, where each row compares MiniCI's live numbers with that provider's billing or job data for the same window:

| Provider | Rows | Within 1% | Largest absolute error | Source |
| :--- | :---: | :---: | :---: | :--- |
| GitHub Actions | 30 | 30 / 30 | within 1% on every row | `docs/accuracy/github.csv` |
| GitLab CI (gitlab.com) | 30 | 30 / 30 | 0.97% | `docs/accuracy/gitlab.csv` |
| CircleCI | 30 | 25 / 30 | 60.6% (sampled truth, 7-day window) | `docs/accuracy/circleci.csv` |

The five CircleCI rows outside 1% are all 7-day windows where the truth is a sample of pipelines, not the full window. The CircleCI fix (T50) made three repos exact (gatsby, amphtml, apollo-client, 0.0%). Before that fix, an independent check found −15% to −26% on six repos. We are still measuring the rest. Bitbucket Pipelines is supported but no popular public project runs on it, so this post does not include Bitbucket numbers.

---

## Four Engineering Insights

### 1. Pydantic's Posted Figure Was a Model, Not a Measurement
The verified day cost $257.82/mo at list price, against $5,395.87/mo in the posted figure. The posted number described what this workflow would cost if every matrix cell ran on every push, not what it did run.

### 2. vscode Is the Real Cost Driver in This Set
GitHub's job data puts vscode at $9,347.94/mo, which is most of the cost in this set. MiniCI's measured minutes agree (+0.17%), but its headline displayed $2,691.60/mo, because the window was partial and the headline fell back to a static estimate. Most vscode minutes are on 8-core Linux and Windows runners, so cost follows runner size and run volume. Right-sizing and concurrency cancellation are the first levers to test there, after the partial-window headline is fixed.

### 3. Measure Before You Trust a Projection
Every matching repo's posted figure was off by more than 2%, from flutter at −94.9% to ollama at +7,164.9%. A projection cannot catch that; only a measured day does. Re-run the benchmark each release with `scripts/refresh_benchmark.sh`.

### 4. Skipped and Never-Run Jobs Change the Count
Supabase shows 26 `cancelled` jobs that ended within a second of starting. MiniCI does not count them, and a raw API sum does, which is why the (c) column for supabase sits 0.36% above MiniCI's 1,398 minutes.

---

## Reproduce This Benchmark

```bash
# 1. Build minici from this repo (branch with the T34 sync fix)
cargo build --release --manifest-path crates/minici/Cargo.toml

# 2. Measure one repo for one UTC day against live GitHub data
crates/minici/target/release/minici breakdown --repo pydantic/pydantic --live --refresh \
  --date 2026-11-22 --max-runs 1000 --format json

# 3. Repeat the whole table (writes docs/blog/data/benchmark-<date>.csv)
scripts/refresh_benchmark.sh 2026-11-22
```

---

## Frequently Asked Questions (FAQ)

### How is GitHub Actions cost per Pull Request calculated?
GitHub bills each job by rounding its runtime up to the next whole minute (`ceil(seconds / 60)`), multiplied by the runner's per-minute list rate (for example, `$0.006/min` for `ubuntu-latest` 2-core, `$0.022/min` for 8-core Linux, `$0.062/min` for `macos-latest`). MiniCI expands `strategy.matrix` combinations statically to estimate a PR, and uses measured job history to check a day.

### Does MiniCI require GitHub tokens or send source code externally?
Static analysis (`breakdown`, `diff`, `shrink`, `comment`) runs locally and makes no network calls. The `--live` mode reads run and job metadata from the GitHub Actions API. Source code access is not required.

### Can MiniCI run inside GitHub Actions on every Pull Request?
Yes. Adding `uses: minici-dev/minici-cost-action@v1` with `compare-to: "origin/${{ github.base_ref }}"` and `post-pr-comment: "true"` posts a single auto-updating sticky Pull Request cost diff comment and always exits `0`, so builds are never blocked.
