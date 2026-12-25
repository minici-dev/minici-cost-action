# minici sync: Run Telemetry and Billing CSV Imports

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-sync-telemetry-and-billing-csv/`
> - **Meta Title:** `minici sync: Telemetry and Billing CSV Import`
> - **Meta Description:** `How minici sync pulls CI run telemetry with ETag caching, or imports a billing CSV, into one lock file that breakdown reads. Source-based.`
> - **Target Keywords:** `GitHub Actions telemetry`, `billing CSV CI cost`, `minici sync`, `ETag cache GitHub API`

---

**Quick answer:** `minici sync` writes one file, `.minici/telemetry.lock.json`, from either a live pull of CI run history or a billing CSV you already exported. Live pulls cover GitHub Actions by default and GitLab, CircleCI, and Bitbucket through their own flags. Once the file exists, `minici breakdown` uses measured job durations and invoice totals instead of estimates from the YAML. This post was written from the source and help text. I did not run `sync`, because it writes the lock file into the repository.

## The estimate and the invoice disagree

Picture a month where `breakdown` says CI compute is about $950, and the invoice comes in lower. Discounts and included allowances explain part of the gap. The estimate applies the plan tier's included minutes, but it cannot see the discount or allowance your invoice actually applied, because it works from the workflow YAML and default volumes. `sync` collects the two missing inputs, how long jobs actually ran and what was billed, into one file the other verbs read.

## What `sync` does

The help text says it syncs "live GitHub/GitLab/CircleCI/Bitbucket CI telemetry (ETag 304) or billing CSV into .minici/telemetry.lock.json." In `crates/minici/src/main.rs`, one call takes one branch, checked in this order:

1. `--gitlab`, `--bitbucket`, or `--circleci` pulls that vendor's run data as CSV into `.minici/<vendor>_telemetry.csv`, then parses it into the lock file.
2. `--billing-csv` reads a local file, merges its invoice totals onto any existing lock file, and saves the result.
3. Otherwise, the GitHub live pull runs for the repository slug.

The GitHub pull reads the run list, pull requests, cache usage, and repository record, then the jobs of runs. It skips runs whose status is set and is not `completed` (around line 1038 of `crates/minici/src/telemetry.rs`). Every request goes through one helper, `http_get_with_etag`, which sends a GET with `If-None-Match` when it has a saved ETag. A `304` is served from the body saved in `~/.minici/http_etag_cache`. The code comment says a `304` costs no rate-limit quota. I did not check that against GitHub's documentation. One exception: for a run's job list, a saved body is returned with no request at all when one exists (`crates/minici/src/telemetry.rs`, lines 598 to 613).

Without a token, `sync` reads at most 100 runs on one page. With a token, up to 1000 runs over 10 pages. The window is clamped to 1 to 365 days.

The lock file is written to a temporary file and then renamed into place, so `breakdown` never reads half a file. `breakdown` loads it in `analyze_path_with_telemetry_internal` (around line 4869 of `crates/minici/src/engine.rs`). Measured job durations and billed minutes then replace the YAML estimates for matching jobs, and the provenance field comes from the file.

## Run it

These are the forms a reader would use. Pick one, because each call runs one branch:

```
minici sync --path . --days 30 --max-runs 300
minici sync --repo owner/repo --days 30 --format json
minici sync --path . --billing-csv usage.csv
minici sync --gitlab group/project
```

The help output below is trimmed from `minici sync --help`. I did not run any of these commands:

```
--path <DIR>                   Repository root for .minici/telemetry.lock.json [default: .]
--repo <OWNER/REPO>            GitHub repository slug
--billing-csv <FILE>           FOCUS v1.1 or vendor billing CSV/TSV file
--days, --window-days <NUM>    Observation window in days (1..365) [default: 30]
--max-runs <NUM>               Maximum workflow runs to sample across pages [default: 300]
```

A successful GitHub pull prints one line with the slug, monthly run count, job profile count, ETag 304 hits, and lock file path (the format string is near line 4048 of `crates/minici/src/main.rs`).

## How to read the result

- **The lock file** is the main output. Open it, or run `breakdown` afterwards and compare its provenance line with the one from before the sync.
- **ETag 304 hits** count requests answered from the disk cache.
- **Invoice fields** come from the billing CSV. The import starts from the existing lock file, so run history already there is kept, and the provenance mode becomes `invoice_reconciled`.
- **Repo path.** `--path` puts the lock file in that checkout. `--repo` alone fetches the workflow files into `~/.minici/cache/repos/<owner>_<repo>/` (a contents API call, with a shallow `git clone --depth 1` as fallback) and writes the lock file there.

## When not to use it

- **It writes into your checkout.** `.minici/` is in this repository's `.gitignore` (line 8). Check that your own ignore rules cover it.
- **The GitHub sample is small without a token.** Without one, the code reads 100 runs on one page, which is often less than a month of history for a busy repository.
- **Ambient tokens need consent.** The pull checks the environment first, then a local `gh` login or `~/.minici/test-secrets.env`, and that second step needs consent. In CI, set `GITHUB_TOKEN` explicitly. The [permissions post](/blog/minici-permissions-token-audit-and-consent/) covers the consent order.
- **Billing CSV columns are matched by heuristics.** `parse_universal_billing_csv` in `crates/minici/src/telemetry.rs` picks columns from header names and sample values, so compare the totals with the invoice first.
- **A failed pull fails the step.** Every live branch exits with status 1 on error, including GitHub (around line 4067 of `crates/minici/src/main.rs`). That branch prints an `offline_fallback` status, but it loads no cached data, so expect a failed step, not a partial file.

## Questions people ask

### Does sync change anything in the CI provider?

No write request goes to the provider. Every telemetry call goes through one `curl` helper that sends a GET. Local writes are the lock file, the vendor CSVs under `.minici/`, the ETag cache, and, for `--repo` without `--path`, a cache folder under `~/.minici/cache/repos/`. That path also falls back to `git clone --depth 1`, which is a read, not a GET (`crates/minici/src/main.rs`, lines 675, 866, and 3927 to 3936). I read this from the source and did not trace it at runtime.

### Why does my sync only see 100 runs?

You are probably running without a token, which caps the sample at 100 runs on one page. Set `GITHUB_TOKEN` or `GH_TOKEN` to raise it to 1000.

### Can I import a billing CSV without any network access?

Yes, with `--path`. The `--billing-csv` branch reads a local file and makes no HTTP call. With `--repo` and no `--path`, sync first fetches the workflow files over HTTP. Check the totals against the invoice, because column matching is heuristic.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [minici breakdown: the monthly bill and the wait it hides](/blog/minici-breakdown-ci-cost-and-wait-time/)
- [minici permissions: what the token audit proves](/blog/minici-permissions-token-audit-and-consent/)
