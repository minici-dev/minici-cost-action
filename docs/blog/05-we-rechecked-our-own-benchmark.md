# We Rechecked Our Own Benchmark

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/we-rechecked-our-own-benchmark`
> - **Meta Title:** `We Rechecked Our Own CI Cost Benchmark`
> - **Meta Description:** `We posted CI cost figures that were projections, not measurements. Here is how we checked them against GitHub, GitLab and CircleCI data, what we found, and what we fixed in MiniCI.`
> - **Target Keywords:** `CI cost benchmark accuracy`, `GitHub Actions cost calculator`, `MiniCI`, `CI/CD FinOps`

---

## What We Posted

Our first GitHub Actions cost benchmark listed monthly dollar figures for ten large open-source repos. Those figures were not measurements. They came from a model: each workflow's matrix expanded, multiplied by an assumed PR cadence. We labelled them as if they were measured usage. That was wrong.

For example, we posted $5,395.87 a month for `pydantic/pydantic`. A full day measured on GitHub came to $257.82 a month at list price.

---

## How We Checked It

We compared three sources for the same UTC day:

1. **What we posted**, the model figures.
2. **What MiniCI measures**, from a build of this branch run against the provider's API.
3. **What the provider's own job data says**, from the GitHub Actions jobs API, GitLab's job data, and CircleCI's pipeline and job data.

The third source is the reference. We call it truth.

---

## What We Found

- **Five repos match GitHub's full-day data.** On pydantic, ollama, langchain, supabase, and flutter, the cost MiniCI displays is within 0.32% of GitHub's job data, and billed minutes are within 0.36%. The posted figures for those five were off by between −95% and +7,165%.
- **vscode is not a match.** Its measured minutes agree with GitHub (+0.17%), but its window was partial (2 job fetches failed), so MiniCI displayed a static estimate of $2,691.60/mo against GitHub's $9,347.94.
- **Three repos could not be verified.** `huggingface/transformers` has 12,464 job records with no runner label, so GitHub's side cannot be priced. `vercel/next.js` is missing 13 runs. `n8n-io/n8n` and `home-assistant/core` need more API quota than was available.

During this re-check we found a bug in MiniCI's own headline. Before the T65 fix, the measured headline could use YAML-estimated minutes instead of the measured ones. On pydantic it showed $351.03/mo, 36% above the $257.82/mo measured from the same day, even though its measured minutes were exact. The fix, in T65, makes the headline use the measured minutes for a full window. The numbers in this post are after that fix. The partial-window case above is still open, and we report it as it stands.

---

## What We Fixed in MiniCI

- **GitHub:** runs past the 1,000-run listing cap are now sharded by time. Never-run `cancelled` jobs are dropped, matching GitHub's usage page.
- **GitLab:** pagination was missing, `--days` was ignored, and skipped and unfinished jobs were handled wrongly. Macos, Windows, and private runners were also mispriced. Rate-limit failures now retry.
- **CircleCI:** the walk now goes pipelines → workflows → jobs, with per-job rounding and a documented rate for each resource class. Self-hosted jobs are excluded.

---

## The Accuracy We Can Stand Behind

- **GitHub Actions: 30 of 30 comparisons within 1%.** The comparison uses the same run IDs on both sides, sampled at up to 24 runs per repo per window. It is not a full-month comparison.
- **GitLab CI: 30 of 30 within 1%,** with a largest error of 0.97%. Some 30-day windows hit GitLab's 150-page cap, so both sides are lower bounds for those rows.
- **CircleCI: not yet.** Before our fix, an independent check found MiniCI 15% to 26% low on six repos. The fix made three repos exact (gatsby, amphtml, apollo-client). The current CSV has 25 of 30 rows within 1%. The five outside are 7-day windows where the truth is a sample. We are still measuring those.
- **Bitbucket Pipelines and Azure Pipelines: in progress.** We have no accuracy numbers to publish yet.

---

## Data

- GitHub Actions: [`docs/accuracy/github.csv`](https://github.com/minici-dev/minici-cost-action/blob/main/docs/accuracy/github.csv)
- GitLab CI: [`docs/accuracy/gitlab.csv`](https://github.com/minici-dev/minici-cost-action/blob/main/docs/accuracy/gitlab.csv)
- CircleCI: [`docs/accuracy/circleci.csv`](https://github.com/minici-dev/minici-cost-action/blob/main/docs/accuracy/circleci.csv)
- Corrected GitHub benchmark: [`docs/blog/data/benchmark-2026-11-25.csv`](https://github.com/minici-dev/minici-cost-action/blob/main/docs/blog/data/benchmark-2026-11-25.csv), with the frozen posted figures in [`docs/blog/data/blog-posted-2026-11-22.csv`](https://github.com/minici-dev/minici-cost-action/blob/main/docs/blog/data/blog-posted-2026-11-22.csv)

Read the corrected benchmark post for the full table: [GitHub Actions Cost Benchmark](/blog/github-actions-cost-benchmark-10-largest-open-source-repos/).
