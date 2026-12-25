# MiniCI telemetry pull: GitLab, CircleCI and Bitbucket Run Data

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-telemetry-gitlab-circleci-bitbucket-runs/`
> - **Meta Title:** `MiniCI telemetry: GitLab, CircleCI, Bitbucket runs`
> - **Meta Description:** `Pull run and job data from GitLab, CircleCI and Bitbucket into a CSV with minici telemetry pull. Token sources, consent, columns and limits.`
> - **Target Keywords:** `GitLab CI cost data`, `CircleCI insights export`, `Bitbucket Pipelines cost`, `CI run telemetry CSV`

---

**Quick answer:** `minici telemetry pull` reads recent run or job records from GitLab, CircleCI or Bitbucket Pipelines with GET requests, and writes them to one CSV, by default `.minici/vendor_telemetry.csv`. It uses a token from your environment, or from a local CLI config after you consent. Know the limits before you trust a column: `--max-runs` is ignored for all three providers, `--days` changes only the CircleCI window, and every CircleCI status is written as success.

## The bill with no run data behind it

Illustrative scenario: a team on GitLab receives its platform bill and wants to know which pipelines drive the minutes. The dashboards show totals by project. Nobody has the run data in a file they can sort, filter or check against a budget.

A CSV of recent runs answers that question with your own data, and it is the input a later comparison needs. This post covers how the pull works, what it writes, and where it is weaker than it looks.

## What the pull does

The help describes `telemetry pull` as pulling GitLab CI, CircleCI or Bitbucket Pipelines run data into a normalized CSV. GitHub has its own `--repo` path, which writes a lock file and is not covered here.

Each provider has its own request. The GitLab pull asks the jobs API for one page of 100 jobs on `gitlab.com`, and the host is fixed in the code. The CircleCI pull takes an `org/repo` slug, reads it as a GitHub project, and asks the insights API for workflows in a reporting window. The Bitbucket pull reads the first page of 50 pipelines, then requests steps for the first eight pipelines and bills the rest from build time (telemetry.rs:1910, 1950).

Tokens come from the environment first. GitLab reads `MINICI_GITLAB_TOKEN` or `GITLAB_TOKEN`. CircleCI reads `MINICI_CIRCLE_TOKEN`, `CIRCLE_TOKEN` or `CIRCLECI_TOKEN`. Bitbucket reads `MINICI_BITBUCKET_TOKEN` or `BITBUCKET_TOKEN`. If none is set, the command may read a local CLI config, a local CircleCI config, or a MiniCI secrets file. They are read first, and the token is used only if consent is then granted. Consent comes from an interactive prompt, a consent file, or the `MINICI_CONSENT` variable. The `--consent` and `--yes` flags also grant it (main.rs:2778-2786). In a non-interactive run with no consent, the request goes out without a token.

## Run it

This post did not run `pull`, because it needs a token and network access. The commands and the output format below come from the help text and the source.

```bash
minici telemetry --help
minici telemetry pull --gitlab acme-group/payments-api --days 30 --out .minici/gitlab_jobs.csv
minici telemetry pull --circleci acme-org/payments-api --days 30 --out .minici/circleci_workflows.csv
minici telemetry pull --bitbucket acme-workspace/payments-api --out .minici/bitbucket_steps.csv
```

The slugs are examples. Replace them with your own project, org or workspace.

Both GitLab and Bitbucket write one header in the billing-export style, followed by one row per GitLab job or Bitbucket pipeline:

```
ChargePeriodStart,ServiceName,ResourceName,SkuId,ConsumedQuantity,ConsumedUnit,ListCost,BilledCost
```

CircleCI writes a different header, one row per workflow:

```
PROJECT_NAME,WORKFLOW_NAME,TOTAL_CREDITS,JOB_RUN_SECONDS,JOB_BUILD_STATUS
```

## How to read the output

- **GitLab and Bitbucket** put the project or workspace/repo in `ResourceName`. For GitLab, `SkuId` is the runner SKU from the job's first tag. For Bitbucket, `SkuId` is always `bitbucket-1x`.
- **Minutes and dollars.** `ConsumedQuantity` is in minutes. For the first eight sampled Bitbucket pipelines, minutes sum each step's rounded-up minutes times its size multiplier. The rest use build time with no multiplier. `ListCost` and `BilledCost` hold the same value, so the file carries no discount.
- **Scaling.** When the sample is full (100 GitLab jobs, or 50 Bitbucket pipelines) and does not reach back 30 days, the code scales the sample to a 30-day rate. That figure is an extrapolation.
- **CircleCI.** `TOTAL_CREDITS` is per workflow for the window, and `JOB_RUN_SECONDS` is the mean run time.

## When not to use it

- **`--max-runs` does nothing here.** It is parsed, but no GitLab, CircleCI or Bitbucket branch uses it.
- **`--days` affects CircleCI only.** Only 7, 60 and 90 change the window. Any other value, including 14, uses the 30-day window.
- **GitLab is gitlab.com only.** The host is fixed in the code, so self-managed GitLab is not reached by this flag.
- **CircleCI status is not real.** `JOB_BUILD_STATUS` is written as `success` for every row (`crates/minici/src/telemetry.rs:1853`, the CircleCI row format). Workflows with zero credits are dropped (`crates/minici/src/telemetry.rs:1851`). Do not use that file for failure or flake rates.
- **Missing timestamps get a fixed date.** A GitLab job or Bitbucket pipeline without a timestamp is written with 2026-11-01.
- **Bitbucket dollars use a fixed rate.** The Bitbucket pull multiplies billed minutes by $0.010, a constant in the code, rather than reading the catalog. The catalog's `bitbucket-1x` rate is also $0.010 today.
- **Untagged GitLab jobs are priced as small Linux runners.** A job with no tag uses the `saas-linux-small-amd64` SKU.
- **Rate limits can return old rows.** On a 403 with `x-ratelimit-remaining: 0`, the helper returns the last cached body as fresh. A rate-limited pull can then write old rows without an error (telemetry.rs:705-716).

## Questions people ask

### Does the pull change anything in my repository or my CI?

It sends GET requests, writes one CSV at the path you pass to `--out`, and caches each response under `~/.minici/http_etag_cache/` (telemetry.rs:556-561, 690-696). A search of the curl calls in the telemetry module found no request bodies and no non-GET methods.

### Do I need a token for public projects?

Not strictly. If no token is found, the request goes out without an auth header. Whether the provider returns data then depends on the project's visibility and the provider's rate limits.

### What does --days change?

Only the CircleCI reporting window, and only for the values 7, 60 and 90. GitLab and Bitbucket return what the first page holds, and the scaling step estimates a 30-day rate from that page.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [GitLab CI cost with MiniCI merge request receipts](/blog/gitlab-ci-cost-with-minici-merge-request-receipts/)
- [Bitbucket Pipelines cost with MiniCI](/blog/bitbucket-pipelines-cost-with-minici/)
