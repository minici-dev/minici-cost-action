# minici breakdown: The Monthly CI Bill and the Wait It Hides

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-breakdown-ci-cost-and-wait-time/`
> - **Meta Title:** `minici breakdown: CI Cost and Developer Wait Time`
> - **Meta Description:** `See the monthly CI bill and the developer wait time it hides with minici breakdown. Real local output, with every default assumption spelled out.`
> - **Target Keywords:** `CI/CD cost breakdown`, `GitHub Actions monthly cost`, `developer wait time CI`, `minici breakdown`

---

**Quick answer:** `minici breakdown` reads a repository's CI workflow files and estimates what each job costs per run and per month, how much of the free-tier quota those jobs burn, and how long a developer waits on the critical path. The wait time is priced separately from the runner bill, so in the repository used below it comes to more than twice the compute cost. Without run history, the job durations are static estimates, and the JSON output's `provenance_mode` field says so.

## The invoice is not where the surprise shows up

Picture a 40-engineer team that widens a test matrix on a Tuesday. The diff is a few lines of YAML, the check turns green, and nobody in review sees a dollar figure. The cost shows up weeks later as a higher CI total.

The cost that never reaches the invoice is the wait. If the slowest job on the pull request path takes 11 minutes, every developer who pushes sits through those 11 minutes before the check turns green.

## What `breakdown` does

Flags without a verb, such as `minici --path .`, run breakdown. A bare `minici` prints help. The top-level help describes breakdown as "Calculate CI/CD cost, free-tier quota usage %, and developer wait-time breakdown." For each workflow and each expanded matrix job, it prints billed minutes per run, the per-minute rate from the pricing catalog, the cost per run, and the monthly cost. By default it shows the 15 costliest job rows. `--all` prints every job.

The monthly figure assumes 433 runs: 25 pull requests a week, 4 pushes each, and 4.33 weeks a month. The wait figure assumes a $65 hourly developer rate and a 40 percent productivity-loss factor. The factor is fixed in `crates/minici/src/engine.rs` and has no flag. Each run's wait cost is critical-path hours times the rate times 0.40.

## Run it

Run it from the repository root:

```
minici breakdown --path .
minici breakdown --path . --format json --out-file breakdown.json
```

This is the table output from the minici-chatbot repository, which has 8 workflow files that expand to 28 jobs. The project header and some job rows are trimmed:

```
release.yml • build-matrix [macos-15-in... 2x macos-15-intel 12.0m $0.0620/m $0.744 $322.15/mo
public-validation.yml • validate [macos... 1x macos-latest 5.0m $0.0620/m $0.310 $134.23/mo
ci.yml • test-suite [macos-latest] 1x macos-latest 4.0m $0.0620/m $0.248 $107.38/mo
OVERALL TOTAL (433 runs/mo • paid tier) 28 expanded job(s) 104.0m … $2.190 $948.27/mo
• Free-Tier Quota : 160201 / 2000 pool mins (8010.1% of monthly quota) • Net Billed: $936.43/mo • Rounding Overhead: 15.1m/run ($105.37/mo)
• Dev Wait-Time : 11.4m critical path ($4.94/run • $2139.02/mo at 40% DORA …)
```

The surprise is the wait line. Gross compute is $948.27 a month, and the wait figure is $2,139.02, about 2.3 times larger. The single macOS job at the top of the table is $322.15 a month, about a third of the compute bill.

## How to read the output

- **Billed Mins** is what the vendor charges per run. GitHub rounds each job up to the next whole minute (`job_rounding` in `pricing/github.json`). **Rounding Overhead** is billed minus raw minutes, here 15.1 per run.
- **Monthly cost** is cost per run times 433.
- **Free-Tier Quota** weights minutes by operating system against the 2000-minute free pool. The `allowance_os_multipliers` in `pricing/github.json` set macOS at 10.33, so most of the 160201 weighted minutes come from the macOS rows.
- **Dev Wait-Time** shows the critical path, which is the longest chain of jobs linked by `needs:` on pull request and push workflows (or the longest single job, if that is longer), plus the wait cost per run and per month.

## When not to use it

- **The durations are estimates.** The verb's help says it works from run history, but this repository has no telemetry file, so the provenance is `static_heuristic`. In `analyze_github_job_block` in `crates/minici/src/engine.rs`, a checkout or artifact upload step adds 0.35 minutes, a test command adds 2.5, a build command adds 3.5, and other steps add 0.25. A test job that really runs for 25 minutes is estimated from those constants, not timed.
- **The wait figure is a model.** The $65 rate is a default and the 40 percent factor is fixed in the source. Use it for sizing, not payroll.
- **It is not a bill.** `--billing-csv` reconciles the breakdown against a billing export. Run history comes from the telemetry commands in [the sync post](/blog/minici-sync-telemetry-and-billing-csv/).

## Questions people ask

### Is the monthly dollar figure what my invoice will say?

No. It is built from your workflow files, the default volume of 433 runs, and catalog rates. Pass a billing export with `--billing-csv` to check it against a real bill. This post did not run that option.

### Why is the developer wait cost bigger than the runner bill?

Wait is priced per run at the developer rate times 40 percent, then multiplied by the monthly run count. An 11.4-minute critical path at $65 an hour costs $4.94 per run, and 433 runs make $2,139.02 a month. In this repository, the wait number is the larger one to bring to a planning meeting.

### What does `static_heuristic` mean in the output?

No telemetry file was found, so every job duration was estimated from the workflow YAML. The value appears as `provenance_mode` in the JSON output. When a telemetry file exists, the engine reports the provenance mode recorded there.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Diff a pull request's CI cost before it merges](/blog/minici-diff-pull-request-cost-change/)
- [Cut compute waste with surgical shrink](/blog/cut-github-actions-compute-waste-with-surgical-shrink/)
