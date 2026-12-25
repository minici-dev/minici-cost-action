# minici diff: The CI Cost a Pull Request Adds Before Merge

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-diff-pull-request-cost-change/`
> - **Meta Title:** `minici diff: CI Cost Change for Each Pull Request`
> - **Meta Description:** `Compare a pull request's CI cost with its base branch using minici diff. Real local output, the base-ref trap, and how to read the percent.`
> - **Target Keywords:** `pull request CI cost`, `GitHub Actions cost diff`, `minici diff`, `CI cost review before merge`

---

**Quick answer:** `minici diff` compares the CI workflows in a pull request with a base ref, such as `origin/main`, and reports the change in expanded jobs, billed minutes, monthly compute cost, and developer wait cost. A reviewer cannot get that number from the YAML diff, because the cost depends on how many jobs the matrix expands into and where they run. If the base ref is missing from the checkout, the tool first tries to clone it from GitHub, and it falls back to an empty base only if that clone also fails. The whole workflow set then looks new.

## The YAML diff does not show the bill

Picture a reviewer approving a pull request that adds a matrix across three operating systems. The diff is short, the tests pass, and the change merges. Nobody in review sees that the matrix turns one job into several, or that the critical path grows.

Those effects land on the invoice and in every developer's wait after the merge. A diff tool puts the number in front of the reviewer while the pull request is still open.

## What `diff` does

`minici diff` builds two cost reports and compares them. The base is whatever `--compare-to` names. The code resolves a git ref with `git archive` into a temporary directory, then runs the same analysis as `breakdown` on it. The head is the directory at `--path`, including uncommitted changes. `compute_diff` in `crates/minici/src/engine.rs` subtracts the base from the head.

The base has no default that means "the branch this pull request targets." The code's default is the current directory, which is also the head, so a bare `minici diff` run in the repository root reports zero. You have to name the base.

## Run it

Run it from the repository, after the base ref has been fetched:

```
minici diff --path . --compare-to origin/main
minici diff --path . --compare-to origin/main --format markdown --out-file minici-diff.md
```

A comparison against `origin/main` only shows a change when the branch edits workflow files, so check the output for your own branch. To show a diff with a real cost change, the run below compares the working tree with git's empty tree. That is a fixed object every git repository recognizes, and it stands in for a base with no workflows. The output shows what adding all eight workflow files would add to the monthly estimate:

```
minici diff --path . --compare-to 4b825dc642cb6eb9a060e54bf8d69288fbee4904
```

```
Comparing            : `git-ref:4b825dc642cb6eb9a060e54bf8d69288fbee4904` (Base) -> `.` (PR Head)
1. Matrix Jobs       : 0 jobs -> 28 jobs (+28 jobs)
2. Billed Mins / Run : -0.0m -> 104.0m (+104.0m / run)
3. Monthly CI Cost   : $0.00/mo -> $948.27/mo (+$948.27/mo • +0.0%)
4. Dev Wait Cost ($) : $0.00/mo -> $2139.02/mo (+$2139.02/mo) [Assumed Rate Configurable]
   5. Key Changes (29)   : Added job `boundary-check` (`.github/workflows/boundary.yml`): `1x ubuntu-latest` (+$0.012/run)
                          Added job `test-suite [ubuntu-latest]` (`.github/workflows/ci.yml`): `1x ubuntu-latest` (+$0.024/run)
                          Added job `test-suite [macos-latest]` (`.github/workflows/ci.yml`): `1x macos-latest` (+$0.248/run)
                          ... +26 additional workflow/job delta(s)
```

## How to read the output

- **Comparing** names the base and head. A base that reads `git-ref:` followed by your ref was resolved. A plain path was not.
- **Matrix Jobs** and **Billed Mins / Run** show the jobs and billed minutes each run gains.
- **Monthly CI Cost** is the change at the default volume: 25 pull requests a week, 4 pushes each, 433 runs a month. Set `--prs-per-week` and `--pushes-per-pr` to match your team.
- **Dev Wait Cost** uses the `--dev-hourly-rate` default of $65 and the fixed 40 percent factor.
- **Key Changes** lists each added or changed job with its per-run cost. Use it to decide which job to shrink first.
- **The percent is zero when the base is zero.** The `delta_pct` line in `compute_diff` returns 0 whenever the base cost is not positive, so `+0.0%` in the run above is a rule, not a measurement. Read the dollar figure.

## When not to use it

- **A missing base ref is the common failure.** A shallow checkout does not have `origin/main`. The tool prints a warning that says "Comparing against empty base" (`crates/minici/src/main.rs`, around line 3322; `-q` and `--format json` silence it), and every job in the pull request then looks new. In CI, check out with full history (`fetch-depth: 0`) so the ref exists.
- **Do not depend on the fallback.** When a ref is not found, the source treats a two-part name such as `origin/main` as a GitHub `owner/repo` slug and builds a clone URL from it (`is_remote_repo_spec` and the clone URL in the same file). Confirm the ref resolves before you read the result.
- **It is the same estimate as breakdown.** Without run history, durations come from the YAML, as explained in [the breakdown post](/blog/minici-breakdown-ci-cost-and-wait-time/).
- **The head is your working tree.** Uncommitted workflow edits count, so a number can change before anything is committed.

## Questions people ask

### What should I pass to `--compare-to` in CI?

The branch the pull request targets, such as `origin/main`, with full history so the ref exists. The repository's `action.yml` runs the diff step only when its `compare-to` input is set, and passes that value straight through as `--compare-to`.

### Why does my diff show +0.0% when the base has no workflows?

The percent is computed only when the base monthly cost is above zero. Otherwise the code returns 0, so the dollar change is the only useful number in that case.

### Is the diff the bill for this pull request?

No. It is the difference between two static estimates at the default monthly volume, unless you change `--prs-per-week` and `--pushes-per-pr`. Treat it as the size of the change, not an invoice line.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Breakdown: the monthly bill and the wait it hides](/blog/minici-breakdown-ci-cost-and-wait-time/)
- [Comment: one sticky cost comment on each pull request](/blog/minici-comment-sticky-pr-cost-comment/)
