# CI Cost Anti-Patterns in Our Own GitHub Workflows

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/ci-cost-anti-patterns-we-found-in-our-own-workflows/`
> - **Meta Title:** `CI Cost Anti-Patterns in Our Own GitHub Workflows`
> - **Meta Description:** `We ran MiniCI on our eight GitHub Actions workflows. Six jobs lack timeouts, nothing caches, and macOS legs drive most of the modeled bill.`
> - **Target Keywords:** `CI cost anti-patterns`, `GitHub Actions timeout-minutes`, `GitHub Actions matrix cost`, `reduce GitHub Actions bill`

---

**Quick answer:** Our eight GitHub Actions workflows have six jobs with no `timeout-minutes`, no cache step in any file, and a nine-leg OS matrix that runs on every pull request. The breakdown prices the set at $948.27 a month, and macOS legs make up 76 percent of that. The total is a what-if, not an invoice, because it counts the release workflow, which runs on tag pushes and manual dispatch (release.yml:4-7) at pull request frequency.

## The situation

A pull request that adds one job to a matrix looks like a six-line diff. The bill for it arrives a month later. The owner asked us to check our own repo before we recommended the tool to anyone. Our eight workflows expand to 28 jobs per run. Some of that fan-out is intended, and some is not.

## What the tool does

`minici breakdown` expands each workflow's matrices, prices every job at the rates in `crates/minici/src/catalog.rs`, and multiplies by a run count. The default is 433 runs a month: 25 pull requests a week, 4 pushes each, times 4.33 weeks (`crates/minici/src/engine.rs`, line 5518). The JSON labels that figure `assumed_pr_volume`. We ran `minici shrink` without `--apply` or `--write`, so no file changed.

## Run it

```
$ minici breakdown --path .
 WORKFLOW / JOB                              MATRIX x RUNNER     BILLED MINS  RATE/MIN  COST/RUN  MONTHLY COST
 release.yml • build-matrix [macos-15-in...  2x macos-15-intel        12.0m   $0.0620/m    $0.744    $322.15/mo
 public-validation.yml • validate [macos...  1x macos-latest           5.0m   $0.0620/m    $0.310    $134.23/mo
 ci.yml • test-suite [macos-latest]          1x macos-latest           4.0m   $0.0620/m    $0.248    $107.38/mo
 matrix.yml • matrix [macos-15-intel]        1x macos-15-intel         3.0m   $0.0620/m    $0.186     $80.54/mo
 ...
 OVERALL TOTAL (433 runs/mo • paid tier)     28 expanded job(s)     104.0m   -           $2.190    $948.27/mo
```

## What we found

### 1. Six jobs have no timeout

These jobs set no `timeout-minutes`: `boundary.yml:10`, `ci.yml:27` (`verify-action`), `matrix.yml:13` (`matrix`), `matrix.yml:51` (`self-test`), `minici-cost.yml:10`, and `supply-chain.yml:15`. A hung job then runs until the platform's default limit. The cost code assumes that default is 360 minutes (`crates/minici/src/optimizer.rs`, line 992), so check the current value on the provider's docs. The breakdown lists $73.44 a month as the exposure for six-hour hangs. That is an estimate.

### 2. Nothing caches

No workflow file contains a cache step or a cache input, and all 27 rows in the JSON `jobs` array show `uses_cache: false`, from 13 job definitions. Cargo compiles cold on every run, including `minici-pr-bot.yml:47`, which builds the CLI on every pull request event. The cost code's Rust cache range (`catalog.rs`, line 147) is a model input, not our measurement.

### 3. The CLI is compiled eleven times per pull request

A pull request to any branch triggers them. (ci.yml:5, matrix.yml:5, and minici-pr-bot.yml:4 have no branch filter.) Between them they run `cargo build --release` eleven times: once at `ci.yml:37`, nine times at `matrix.yml:29` (one per runner), and once at `minici-pr-bot.yml:47`. `cargo test` at `ci.yml:24` compiles two more times, on Ubuntu and macOS. None of them shares a cache or an artifact, so this is duplicated work and the cheapest finding to fix.

### 4. macOS legs carry most of the modeled bill

The per-job figures add up to $724.84 of the $948.27 (76 percent) on macOS runners. Two of those legs are required: the release builds Darwin binaries (`release.yml:88-95`). The others need a question asked:

- `ci.yml:19` runs the regression suite on `macos-latest` on every pull request. The crate has no `target_os` branches. The only use of the OS constant is an info line at `crates/minici/src/plugins.rs:176`. We found no code path that needs macOS to test. There may be a reason outside the code, so ask whoever added it before deleting it.
- `matrix.yml:21` adds two more macOS legs on every pull request. That workflow exists to test platforms, so we would keep them.

The breakdown prices `macos-15-intel` at the same $0.062 per minute as `macos-latest`. The repo's billing notes list $0.062 for macOS 3-core or 4-core, Intel included (`docs/pricing-sources/github-actions-billing.txt`, lines 153-155). We have not checked the live pricing page.

### 5. No path filters, and a nine-leg matrix on every pull request

None of the eight files has a `paths:` filter. `matrix.yml` (lines 3-7) runs all nine legs for a docs-only change. The breakdown estimates $379.31 a month of selective-run savings, which is a model estimate. Keep `ci.yml` on every pull request. For `matrix.yml`, a filter over `crates/**`, the install script, and the workflow file is the obvious first step, and it needs its own test.

### 6. Five pull request workflows have no concurrency group

`boundary.yml`, `ci.yml`, `matrix.yml`, `minici-cost.yml`, and `supply-chain.yml` run on pull requests without a `concurrency` block, so a second push leaves the first run going. The breakdown counts six workflows without `cancel-in-progress`. The sixth is `release.yml`, which runs on version tags (lines 4-6) and on manual dispatch (line 7), and does not need it. The $117.82 a month for superseded runs is the model's estimate.

### 7. Two artifact uploads keep the default retention

`public-validation.yml:53-59` and `supply-chain.yml:41-46` set no `retention-days`. `release.yml:125` sets seven. The storage dollars depend on an assumed 0.25 GB per run (the JSON `usage` block). The table reports 35-day retention while that block says 30, so treat the $94.72 figure as soft.

### What we did not find

- **Windows jobs that Linux could replace.** The Windows legs in `release.yml` build the `.exe` files, and `matrix.yml` tests them.
- **Larger or self-hosted runners.** Every `runs-on` label in the eight files is a standard GitHub-hosted runner.

## Where the model overstates

- **Release counted as pull request traffic.** `workflow_triggers_on_pr_or_push` in `crates/minici/src/engine.rs` (line 3990) treats any `push:` block as pull request cadence. So `release.yml`, which runs on version tags (lines 4-6) and on manual dispatch (line 7), is priced at 433 runs a month and accounts for $413.08 of the total. Multiply the model's $0.954 per release run by your real release count.
- **Gated validation.** `public-validation.yml:32` limits its validate job to manual runs and one branch, but the model still counts that workflow at 433 runs, for $157.61.
- **Visibility.** Standard hosted minutes are free in public repositories (`docs/pricing-sources/github-actions-billing.txt`, lines 21 and 115-116). We did not set `MINICI_REPO_VISIBILITY`, so the public exemption (`crates/minici/src/providers.rs`, line 171) did not apply. The table does not say which visibility it used.
- **Three shrink savings figures.** The plan header says $77.94 a month. The JSON field `in_place_shrink_monthly_savings_usd` says $624.19, and the breakdown's next action says $616.38. We quote only the header, which matches the before and after compute.

## Worked example: a shrink plan, not applied

```
$ minici shrink --path . --format markdown
### MiniCI Surgical `shrink` Plan (`7` file(s) • `-77.94/mo` verified compute delta)
- **Before → After Compute:** `$948.27/mo` → **`$870.33/mo`** (`-8.2%`)
- **Before → After Billed Mins/Run:** `104.0m` → **`94.0m`**
- **Before → After Artifact Storage:** `$94.72/mo` → **`$18.95/mo`**
- **Hung-Job Timeout Guard:** `6` → **`0`** job(s) missing `timeout-minutes`
```

The leading emoji is removed. The 23 edits cover concurrency, timeouts, checkout depth, and retention, and none changes a runner label. The markdown shows only six edits and does not say the list is cut short.

## What to do this week

1. Add `timeout-minutes` to the six jobs in finding 1. Start at 15 or 20 minutes after checking the slowest run in the Actions tab.
2. Add a cargo cache to `matrix.yml` and `minici-pr-bot.yml` first, since both compile on every pull request. Measure one run before and after.
3. Ask who added the macOS leg in `ci.yml:19`. Keep it with a written reason beside the matrix entry, or delete it.
4. Add a `paths:` filter to `matrix.yml` and confirm that a docs-only pull request skips it.
5. Add a `concurrency` group to the five pull request workflows. The pattern is in `minici-pr-bot.yml:9-11`.

## Questions people ask

### Does this mean our CI bill is $948 a month?

No. It is what the same jobs would cost in a private repository at 433 runs a month, with the release workflow counted at pull request frequency. Multiply your own per-run figures by your run counts from the billing usage page.

### Should we just delete the macOS test leg?

Not without an owner. The crate has no operating-system branches that would need it, but the leg may guard a behavior the code does not show. Ask first.

### Can shrink apply these fixes for us?

Yes, with `--apply`, which writes verified comment-preserving patches to disk. We did not run it. Review each patch and run CI once before merging, because the shallow checkout edits assume the job needs no git history, and we did not check each job.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- /blog/ci-cost-patterns-that-hold-up-in-practice/ covers what this repo already does well.
- /blog/cut-github-actions-compute-waste-with-surgical-shrink/ explains how the shrink plan works.
