# GitHub Actions Cost Benchmark: 10 of the Largest Open-Source Repos, Checked Against GitHub's Own Job Data

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/github-actions-cost-benchmark-10-largest-open-source-repos`
> - **Meta Title:** `GitHub Actions Cost Benchmark: 10 World-Scale Repos, Verified`
> - **Meta Description:** `GitHub Actions cost benchmark of VS Code, Pydantic, Next.js, Ollama, Supabase & 5 more large GitHub repos, re-measured with MiniCI 0.9.3 against GitHub's job data for 22 Nov 2026.`
> - **Target Keywords:** `GitHub Actions cost calculator`, `GitHub Actions pricing per minute 2026`, `CI/CD FinOps`, `GitHub Actions matrix cost`, `reduce GitHub Actions bill`, `GitHub Larger Runners pricing`, `MiniCI`

---

## Why CI/CD Cost Remains Invisible Until the End-of-Month Invoice

Most CI/CD platforms report runner charges in monthly billing dashboards rather than inside Pull Requests. A reviewer sees a YAML diff that moves a job to an `8-core` runner or expands a `strategy.matrix`, and sees no dollar impact until the invoice arrives.

**[MiniCI](https://github.com/minici-dev/minici-cost-action)** estimates that impact locally and in CI. It expands workflow matrices, applies list-price runner rates, and posts a non-blocking cost receipt on each Pull Request. This post checks its numbers against GitHub's own job history instead of trusting a model.

---

## Result: Three Numbers Per Repository

Each repository has three figures, all in **USD per month** (one UTC day × 30, the same convention MiniCI uses for live data):

- **(a) Posted:** the figure in the first version of this post. It came from a static model (YAML matrix expansion × an assumed PR cadence), not from observed usage.
- **(b) MiniCI now:** `minici 0.9.3` measuring the same UTC day from GitHub's Actions API.
- **(c) GitHub truth:** the sum of every non-skipped job's billed minutes from the same API data, times the list rate for its runner label.

| Repository | (a) Posted $/mo | (b) MiniCI now $/mo | (c) GitHub truth $/mo | (b) vs (c) | (a) vs (c) | Billed min/day (b / c) |
| :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| **`pydantic/pydantic`** | $5,395.87 | $257.82 | $257.82 | 0.00% | +1,992.9% | 449 / 449 |
| **`microsoft/vscode`** | $4,316.14 | $9,357.00 | $9,347.94 | +0.10% | −53.8% | 12,572 / 12,608 (−0.29%) |
| **`ollama/ollama`** | $2,606.66 | $35.88 | $35.88 | 0.00% | +7,164.9% | 36 / 36 |
| **`langchain-ai/langchain`** | $293.57 | $55.44 | $55.44 | 0.00% | +429.5% | 309 / 309 |
| **`supabase/supabase`** | $284.05 | $97.92 | $97.92 | 0.00% | +190.1% | 1,398 / 1,403 (−0.36%) |
| **Verified subtotal (5 repos)** | **$12,896.29** | **$9,804.06** | **$9,795.00** | **+0.09%** | **+31.7%** | |
| `flutter/flutter` | $94.39 | *not re-verified* | *not re-verified* | n/a | n/a | n/a |
| `huggingface/transformers` | $579.35 | *not re-verified* | *not re-verified* | n/a | n/a | n/a |
| `vercel/next.js` | $1,137.92 | *not re-verified* | *not re-verified* | n/a | n/a | n/a |
| `n8n-io/n8n` | $866.61 | *not re-verified* | *not re-verified* | n/a | n/a | n/a |
| `home-assistant/core` | $1,394.26 | *not re-verified* | *not re-verified* | n/a | n/a | n/a |

**Why five repos are not re-verified:** GitHub's job API has no bulk endpoint, so a full day for those five repos needs about 6,500 job requests. Our cached truth data for them is a 00–06 UTC sample, which cannot be compared to a full day. The posted figures are kept, marked as unverified, until a full-day pull fits in the API quota.

### Why (b) and (c) agree, and why (a) does not

- **(b) vs (c) is under 0.4% on minutes for every verified repo.** Both sides read the same GitHub job records, so a gap means a parsing or rounding difference, and MiniCI's sync fix handles that. Supabase's job count is 3.4% below the raw API sum: MiniCI drops about 26 `cancelled` jobs that ended within a second of starting. Those jobs never ran and are not on GitHub's usage page, which shows 1,398 minutes and 748 jobs. MiniCI's 1,398 minutes matches that page exactly.
- **(a) vs (c) is a methodology gap, not a MiniCI bug.** The posted figures assume every expanded matrix cell runs on every push, at a fixed cadence of 433 runs per month. Pydantic's posted $5,395.87/mo rests on 933.70 billed minutes per run, while its measured day had 120 job executions and 449 billed minutes in total. The posted numbers overstate pydantic by about 20×, and they understate vscode by about half, because vscode's observed mix of 8-core Linux and Windows merge-queue jobs is heavier than the model assumed.

---

## How We Measured

> **How we measured (updated 2026-11-25)**
> - **Window:** 2026-11-22, 00:00:00–23:59:59 UTC (one day). Monthly = day × 30, the convention MiniCI uses for live data.
> - **Build:** `minici 0.9.3` from source (`crates/minici`, branch `t/T43`, which includes the T34 GitHub sync fix). Run with `minici breakdown --repo <slug> --live --refresh --date 2026-11-22 --max-runs 1000 --format json`.
> - **Truth data:** GitHub Actions REST API (`/actions/runs` and `/actions/runs/{id}/jobs`, all attempts), cached from the 2026-11-22 pull. Skipped jobs excluded. Billing is `ceil(job seconds / 60)` per job.
> - **Rates:** GitHub list prices from `pricing/github.csv` (checked 2026-11-01): `ubuntu-latest` / `ubuntu-24.04` $0.006/min, `windows-latest` $0.01/min, `macos-latest` $0.062/min, 8-core Linux $0.022/min, 8-core Windows $0.042/min. Self-hosted and third-party runners bill $0 but their minutes still count.
> - **Caveat:** public repositories get standard runners free on GitHub. The dollar figures show what the same workload costs at list price, not what these projects pay.
> - **Raw data:** `docs/blog/data/benchmark-2026-11-25.csv`. Repeat with `scripts/refresh_benchmark.sh 2026-11-22`.

---

## Changelog (2026-11-25)

- **Method changed:** posted static projections replaced with measured one-day actuals × 30. This is the largest change: pydantic moved from $5,395.87 to $257.82/mo, because the posted figure assumed every matrix cell ran on every push.
- **Measured repos (5 of 10):** pydantic $5,395.87 → $257.82; vscode $4,316.14 → $9,357.00 (heavier than the model assumed); ollama $2,606.66 → $35.88; langchain $293.57 → $55.44; supabase $284.05 → $97.92.
- **Sync fix:** this build includes the T34 GitHub sync fix (runs sharded past the 1,000-run cap; top-level JSON parsing; never-run `cancelled` jobs dropped). Before the fix, `deno` reported 12 runs and 4,720 minutes for a day that had 1 run and 95 minutes.
- **Not re-verified (5 of 10):** flutter, transformers, next.js, n8n, home-assistant. Posted figures kept, marked as unverified.
- **Removed:** the RSS, latency, and CPU columns and the hardware table. They were not re-measured in this refresh and will come back only with a new benchmark run.
- **Version:** `minici v0.9.0` → `v0.9.3`.

---

## Other Providers: GitLab CI and CircleCI

Per-provider accuracy comes from `docs/accuracy/*.csv`, where each row compares MiniCI's live numbers with that provider's billing or job data for the same window:

| Provider | Repos checked | Within 1% | Largest absolute error | Source |
| :--- | :---: | :---: | :---: | :--- |
| GitLab CI (gitlab.com) | 30 | 30 / 30 | 0.97% | `docs/accuracy/gitlab.csv` |
| CircleCI | 30 | 30 / 30 | 0.00% | `docs/accuracy/circleci.csv` |

GitHub Actions is the only provider re-measured in this refresh (5 of 10 verified, see above). Bitbucket Pipelines is supported but no popular public project runs on it, so this post does not include Bitbucket numbers.

---

## Four Engineering Insights

### 1. Pydantic's Posted Figure Was a Model, Not a Measurement
The verified day cost $257.82/mo at list price, against $5,395.87/mo in the posted figure. Read the posted numbers as "what this workflow shape would cost if every matrix cell ran every push," not as spend.

### 2. vscode Is the Real Cost Driver in This Set
At $9,357/mo, vscode accounts for about 95% of the verified subtotal. Most of its minutes are on 8-core Linux and Windows runners, and about half of those jobs run in the merge queue, so cost follows runner size and run volume. Right-sizing and concurrency cancellation are the first levers to test there.

### 3. Measure Before You Trust a Projection
Every verified repo's posted figure was off by more than 2%, from vscode at −53.8% to ollama at +7,164.9%. A projection cannot catch that; only a measured day does. Re-run the benchmark each release with `scripts/refresh_benchmark.sh`.

### 4. Skipped and Never-Run Jobs Change the Count
Supabase shows 26 `cancelled` jobs that ended within a second of starting. GitHub's usage page does not count them, and neither does MiniCI. A raw API sum does, which is why the (c) column for supabase sits 0.36% above GitHub's own 1,398-minute total.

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
