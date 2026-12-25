# What One Pull Request Really Costs in CI

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/what-a-pull-request-really-costs-in-ci/`
> - **Meta Title:** `What One Pull Request Costs in CI: Worked Math`
> - **Meta Description:** `A step-by-step CI cost model for one pull request: 4 pushes, 433 runs a month, $65 an hour at 40% wait loss. Real MiniCI output included.`
> - **Target Keywords:** `cost of a pull request CI`, `CI cost per pull request`, `GitHub Actions cost per PR`, `developer wait time CI cost`

---

**Quick answer:** One pull request costs its pushes times the cost of one workflow run, plus the developer time spent waiting on those runs. On the MiniCI repository a run costs $2.19 in runner minutes, and the default of 4 pushes per pull request makes that $8.76 per PR. At the default $65 an hour and a 40% loss factor, the waiting adds $19.76 per PR, so one PR costs about $28.52 in this model.

## The question a CTO asks, and why it has no single answer

A CTO asks what a pull request costs. The answer is a formula with three inputs: how many runs a PR creates, what one run costs in runner minutes, and how long the developers wait on each run. Each input can be measured, and each has a default that is not your number.

The two inputs people forget are pushes and waiting. A PR that gets pushed ten times runs the pipeline ten times. A slow pipeline costs developer time on every one of those runs, even when the runner bill is small.

## The inputs

| Input | Value | Where it comes from |
| :--- | :---: | :--- |
| PRs per week | 25 | `minici` default, set with `--prs-per-week` |
| Pushes per PR | 4 | `minici` default, set with `--pushes-per-pr` |
| Runs per month | 433 | 25 × 4 × 4.33 = 433.0, rounded (`crates/minici/src/engine.rs`, line 5518) |
| Cost per run | $2.190 | `minici breakdown` on this repository |
| Critical path per run | 11.4 minutes | `minici breakdown` on this repository |
| Developer rate | $65 per hour | `minici` default, set with `--dev-hourly-rate` |
| Productivity loss | 40% | Constant in `crates/minici/src/engine.rs` |

The breakdown ran with `--path .` on this repository. The default run nets $936.43 a month after a free-quota credit. With `--tier paid`, it gives $948.27.

## The arithmetic, step by step

Work through these in order. You can redo each one with a calculator.

1. **Runs per week.** 25 PRs × 4 pushes = 100 runs a week.
2. **Runs per month.** 25 × 4 × 4.33 = 433.0, rounded (`crates/minici/src/engine.rs`, line 5518).
3. **Runner cost per month.** $2.190 × 433 = $948.27. This matches the breakdown's gross monthly figure.
4. **Runner cost per PR.** $2.190 × 4 = $8.76. Check it another way: $948.27 ÷ 108.25 PRs a month (433 ÷ 4) is also $8.76. The breakdown reports the same $8.76 as its unit cost per merged PR.
5. **Wait per run.** 11.4 ÷ 60 hours × $65 × 0.40 = $4.94.
6. **Wait per month.** $4.94 × 433 = $2,139.02. The breakdown shows the same figure.
7. **Wait per PR.** $4.94 × 4 = $19.76.
8. **All-in per PR.** $8.76 + $19.76 = $28.52.

Step 5 is the one people question. The 11.4 minutes is the critical path, the longest chain of dependent jobs, not the total minutes. The code uses the larger of the dependency-path total and the longest single job (`crates/minici/src/engine.rs`, line 5508). The 40% is a fixed productivity-loss assumption in the engine, not a measurement of your team. Wait cost is a model for comparing changes. It is not cash on an invoice.

## A change, priced the same way

Here is one change, priced the way a reviewer would price it. The CI workflow `.github/workflows/ci.yml` runs its test suite on Ubuntu and macOS. A pull request adds Windows to that matrix. I tested it on two copies of the workflow folder, one unchanged and one with the Windows entry added, and nothing was committed:

```
minici diff --base-path base-workflows --head-path head-workflows --format table
```

The output:

```
Matrix Jobs        : 28 jobs -> 29 jobs (+1 jobs)
Billed Mins / Run  : 104.0m -> 108.0m (+4.0m / run)
Monthly CI Cost    : $948.27/mo -> $965.59/mo (+$17.32/mo, +1.8%)
Dev Wait Cost      : $2139.02/mo -> $2139.02/mo (+$0.00/mo)
Key Changes (1)    : Added job `test-suite [windows-latest]` (`.github/workflows/ci.yml`): `1x windows-latest` (+$0.040/run)
```

The arithmetic behind those lines:

- The new job bills 4.0 minutes at $0.010 per minute, which is minici's catalog rate for Windows (`crates/minici/src/catalog.rs`, line 289), not a vendor figure. That is $0.040 per run.
- Per PR, that is 4 pushes × $0.040 = $0.16.
- Per month, that is $0.040 × 433 = $17.32, which matches the diff.
- The wait line did not move, because the model's critical path did not change.

The 4.0 minutes is a static estimate for a job with no run history. A real Windows job might take longer, which is the first thing to check before a reviewer relies on the number.

## How the same change scales

The formula scales linearly with pushes. Keep the Windows job from above and change only the push count. At 10 pushes per PR, the runs are 25 × 10 × 4.33 = 1,083 a month, and the job costs $0.040 × 1,083, which is about $43 a month. A team that pushes often pays for every extra push, so the push count belongs in the review, not just the job count.

## Limits you should state with the number

- The minutes come from the YAML, not from measured run times. The `--live` flag in the top-level help syncs run history from GitHub. Anonymous mode works on public repos. It reads one page and has a lower rate limit (`crates/minici/src/telemetry.rs`, lines 826-829, 842-848, and 915). I did not run it for this post.
- The 40% wait factor is a hardcoded constant (`crates/minici/src/engine.rs`, line 5680) with no CLI flag. Changing it means editing the source.
- The default run count assumes 25 PRs a week. A team with 6 PRs a week has a different bill, so replace the default.
- Wait cost is for comparing changes, not for budgeting payroll.

## What to do this week

1. Replace the defaults with your own numbers. Count PRs and pushes from your version control system, not from memory, and pass them with `--prs-per-week` and `--pushes-per-pr`.
2. Run `minici breakdown --path . --format table` and write down the cost per run and the critical path.
3. Put the formula in your pull request template, so a reviewer can redo the arithmetic.
4. Price one workflow change in review this week with `minici diff`, and attach the output to the pull request.
5. Decide whether to sync live run history. The estimate becomes measured only after you do.

## Questions people ask

### How much does one pull request cost in CI?

Multiply the cost per run by the number of pushes. On the MiniCI repository that is $2.19 times 4, or $8.76 in runner minutes. Add developer wait for the all-in figure, which is $19.76 per PR at the default $65 an hour and 40% loss factor.

### How many CI runs does a pull request create?

One run per push, if every push triggers the same workflows. The default is 4 pushes per PR, and 25 PRs a week makes about 433 runs a month. Change both with `--pushes-per-pr` and `--prs-per-week`.

### How do I price one CI change in a pull request?

Run `minici diff` with the base and head, either as directories (`--base-path` and `--head-path`) or as a Git ref (`--compare-to origin/main`). The output gives the change in jobs, billed minutes, and dollars per month.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Diff a pull request's CI cost before it merges](/blog/minici-diff-pull-request-cost-change/)
- [Full-stack FinOps for pull request costs with MiniCI](/blog/infracost-and-minici-full-stack-finops-pull-request-costs/)
