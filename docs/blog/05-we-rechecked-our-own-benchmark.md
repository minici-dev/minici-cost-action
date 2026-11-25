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

- **Five repos could be checked against full-day GitHub data.** The posted figures were off by between −54% and +7,165%.
- **On those five, MiniCI matched GitHub's billed minutes within 0.36%** and USD within 0.10%.
- **Five repos are still not verified.** Our attempts at full-day pulls for `huggingface/transformers` and `vercel/next.js` did not finish cleanly, so we did not publish numbers for them.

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
