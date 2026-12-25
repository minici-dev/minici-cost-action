# MiniCI shrink: Verified Workflow Cuts Before You Merge

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-shrink-verified-workflow-optimizations/`
> - **Meta Title:** `MiniCI shrink: verified CI workflow optimizations`
> - **Meta Description:** `Run MiniCI shrink as a plan first. See verified before and after compute, storage and timeout numbers for a real repo, then decide what to apply.`
> - **Target Keywords:** `GitHub Actions optimization`, `CI workflow cost reduction`, `GitHub Actions timeout-minutes`, `GitHub Actions concurrency cancel-in-progress`

---

**Quick answer:** `minici shrink` reads your CI workflow files and proposes comment-preserving edits: cancel superseded pull request runs, cap job timeouts, use shallow checkouts where history is not needed, and shorten artifact retention. It re-runs the cost model on an edited copy and prints the difference, so each edit comes with a before and after number. A plain run is a dry run that leaves your repository unchanged until you pass `--apply` or `--out-file`.

## The bill grows one harmless diff at a time

Illustrative scenario: a 40-engineer team sees its CI bill grow over a quarter, and no single change stands out. A new matrix leg lands in a test job. A flaky integration job has no `timeout-minutes`, so a hang can run until the platform default stops it. The artifact upload keeps the default retention. Each pull request looks fine on its own, and every YAML diff is small.

The money sits where a diff does not show: superseded runs that keep going, jobs that can hang for hours, and artifacts kept far longer than anyone downloads them.

## What shrink changes

The help text describes `shrink` as a command that suggests or applies comment-preserving workflow optimizations, verified by a before and after diff report. This repository's plan used rules 001 to 004. The tool also has rules 005 to 009, provider-specific rules, and, with --security, SEC-006. MINICI-SHRINK-001 adds a `concurrency` group with `cancel-in-progress` set for pull request events. MINICI-SHRINK-002 sets `timeout-minutes: 30` on jobs that have none, replacing a platform default that the rule text gives as 360 minutes. MINICI-SHRINK-003 turns on a shallow, blobless checkout (`fetch-depth: 1`, `filter: blob:none`) for checkouts the tool classifies as history-independent. MINICI-SHRINK-004 sets `retention-days: 7` on `actions/upload-artifact`.

The "verified" part is mechanical. The tool writes the edited workflows into a temporary copy, runs the same cost analysis on it, and reports the difference from the original. For the rules in context and the benchmark results, read [the compute waste post](/blog/cut-github-actions-compute-waste-with-surgical-shrink/).

## Run it

Read the help, then run the plan from your repository root. A plan is the default, so no write flag is needed.

```bash
minici shrink --help
minici shrink --path .
minici shrink --path . --format json
minici shrink --path . --suggest-pr
```

On the MiniCI repository itself, which has eight files under `.github/workflows/`, the plan prints this receipt. Border lines and edit descriptions are trimmed here:

```
MINICI SURGICAL WORKFLOW SHRINK RECEIPT (7 file(s), 23 edit(s) • DRY-RUN)
  • Monthly Compute : $948.27/mo -> $870.33/mo (-77.94/mo • -8.2%)
  • Billed Mins/Run : 104.0m -> 94.0m (-10.0m/run)
  • Artifact Storage: $94.72/mo -> $18.95/mo (-75.77/mo)
  • Timeout Guard   : 6 -> 0 job(s) missing timeout-minutes
  1. [MINICI-SHRINK-001] .github/workflows/boundary.yml:L9 ...
  2. [MINICI-SHRINK-002] .github/workflows/boundary.yml:L12 ...
  3. [MINICI-SHRINK-003] .github/workflows/boundary.yml:L15 ...
```

`--suggest-pr` prints the same edits as GitHub suggestion blocks, which a reviewer can accept from a pull request comment. On this repository, a plan run left `git status` unchanged.

## How to read the output

| Line | What it tells you | What to check |
| --- | --- | --- |
| Monthly Compute | Modeled compute cost, before and after | A model number, not your invoice |
| Billed Mins/Run | Billed minutes per run | Run length change |
| Artifact Storage | Modeled storage cost from retention | Can artifacts live 7 days? |
| Timeout Guard | Jobs with no `timeout-minutes` | Your longest jobs |
| Numbered edits | Rule ID, file and line | Open that line in review |

Read the percentages first. The dollar figures come from the cost model `minici breakdown` uses, with default volume, since shrink has no volume flags.

## When not to use it

- **Timeouts.** Without telemetry, rule 002 sets timeout-minutes: 30. A legitimate job that runs longer will be stopped. Find your longest jobs with `minici breakdown --path . --all` before you apply.
- **Cancel-in-progress.** Rule 001 cancels superseded runs only on pull request events. If you need every push to finish, exclude those jobs.
- **Shallow checkouts.** A shallow clone breaks jobs that read git history, such as `git describe`, changelog generators or version scripts. The tool decides which checkouts are history-independent, so check any job that derives its version from tags. The detector does not recognise `git describe`, so exclude tag-reading jobs yourself.
- **The YAML check.** Before a write, the tool runs a conservative sanity check, not a YAML parser. It can refuse valid but unusual YAML, and then the original file stays put.
- **What "verified" covers.** Only the cost analysis. The tool does not run your jobs or tests.

## Questions people ask

### Does minici shrink change my repository when I run it?

Not in a plan run. Without `--apply`, `--write` or `--out-file`, it prints the receipt and leaves your workflow files alone. It uses a temporary copy under the system temp directory and deletes it before returning.

### What does --suggest-pr change?

Nothing in your repository. It formats the same edits as GitHub suggestion blocks, so a reviewer can accept each one from the pull request page.

### Is the verified number a forecast of my next invoice?

No. It is the cost model's before and after for the same workflows, useful for ranking edits. Your invoice depends on real run volume, runner prices and your plan, which the receipt does not see.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [How to cut GitHub Actions compute waste with surgical shrink](/blog/cut-github-actions-compute-waste-with-surgical-shrink/)
- [MiniCI accelerate: Rust tooling in CI, priced before you merge](/blog/minici-accelerate-rust-tooling-in-ci/)
