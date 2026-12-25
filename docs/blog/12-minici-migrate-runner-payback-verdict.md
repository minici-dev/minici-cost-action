# MiniCI migrate: Runner Moves With a Payback Verdict

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-migrate-runner-payback-verdict/`
> - **Meta Title:** `MiniCI migrate: runner move payback verdict`
> - **Meta Description:** `Check a runner or CI platform move before you make it. MiniCI migrate prints the compute change, the ARM64 saving and a payback verdict from its model.`
> - **Target Keywords:** `GitHub Actions ARM64 runners`, `CI platform migration cost`, `payback period CI migration`, `GitHub Actions to GitLab CI cost`

---

**Quick answer:** `minici migrate` evaluates a runner move, such as `ubuntu-latest` to an ARM64 runner, or a move of your workflows to another CI platform. It prints the monthly compute change and the ARM64 saving, and for platform moves it adds a payback verdict that weighs the one-time engineering cost against the monthly change. It is a dry run unless you pass `--apply`, and the verdict comes from a model, so read it as an estimate.

## The runner that looked cheaper on paper

Illustrative scenario: a platform lead reads that ARM64 runners cost less per minute and moves the build to them. The saving is real on paper, but the team then spends its time fixing jobs that assumed x86. Another team prices a move to a different CI vendor from the license line alone and leaves out the rewrite.

Engineering time is part of the cost. The default developer rate in `minici breakdown` is $65 an hour, so every hour a move takes is one-time cost in the model.

## What migrate does

The help text says migrate evaluates or applies verified runner and platform migrations, with a cost payback verdict. It accepts these targets: `github-arm64`, `ubuntu-slim`, `self-hosted`, `aws-spot`, `gitlab-ci`, `circleci` and `bitbucket`.

Runner targets rewrite `runs-on` labels. The receipt reports that each edit passed six safety and cost gates. The `ask` answer to an ARM64 question lists the gates as protecting macOS and Windows jobs, GPU and KVM jobs, `--platform=linux/amd64` steps and deploy steps.

Platform targets translate the workflows into another CI's file and add a verdict. Its engineering hours come from a formula in `crates/minici/src/providers.rs`: 14 base hours per pipeline, scaled by source friction and complexity, then priced at the developer rate; the model also applies a 0.65 AST factor, 4 onboarding hours per developer (capped at 120), platform setup hours, and a 20% buffer. The verdict's inputs also include overlap months times the current TCO (providers.rs:1902-1975). The verdict appears only for CI platform targets, and it reads `MORE EXPENSIVE` when the model's target costs more per month.

## Run it

```bash
minici migrate --help
minici migrate --path . --to github-arm64
minici migrate --path . --to gitlab-ci
```

Both runs are plans. `--apply` writes files, so leave it off until you have reviewed the plan.

The ARM64 move on the MiniCI repository, trimmed to the lines that matter:

```
MINICI SURGICAL WORKFLOW MIGRATE RECEIPT (8 file(s), 9 edit(s) • DRY-RUN)
  • Monthly Compute : $948.27/mo -> $938.31/mo (-9.96/mo • -1.1%)
  • ARM64 Migration : saves $19.05/mo (same figure as `breakdown`)
  • Billed Mins/Run : 104.0m -> 104.0m (+0.0m/run)
  1. [MINICI-MIGRATE-001] .github/workflows/boundary.yml:L12 ...
```

The GitLab move on the same repository, same trimming:

```
  • Cross-Platform  : github-actions -> gitlab-ci (.gitlab-ci.yml)
  • Monthly Compute : $948.27/mo -> $925.54/mo (-22.73/mo • -2.4%)
  • Billed Mins/Run : 104.0m -> 91.8m (-12.2m/run)
  1. [MINICI-MIGRATE-IR7X7] .gitlab-ci.yml:L1 ...
```

Its layer line reports 300.9 hours of engineering effort and a total migration cost of $21147.30. That covers labor, dual-run overlap and platform setup. The verdict is `MORE EXPENSIVE`, with no payback.

## How to read the output

| Line | Read it as |
| --- | --- |
| Monthly Compute | The modeled change for the edited workflows |
| ARM64 Migration | The model's ARM64 saving, labeled as the breakdown figure |
| Billed Mins/Run | The change in minutes per run |
| Layer line (platform targets) | Engineering hours, one-time cost, payback and verdict |
| Optimize First | An estimate for in-place changes, not a verified total |

On this repository the github-arm64 edits change compute by $9.96 a month, but the ARM64 line says $19.05. The receipt does not reconcile the two, so do not add them or pick one until you know which figure you need.

The GitLab receipt also prints about $624.19 a month for in-place changes, in under 30 minutes. That is a model estimate built from capped ARM64, cancel and cache ratios, and storage savings from retention (optimizer.rs:4037-4043), not a sum of verified edits. The verified accelerate receipt for the same repository shows $136.83 a month of compute and $75.77 of storage.

## When not to use it

- **Engineering hours are a formula.** Replace them with your team's estimate before you decide.
- **No rate flag.** Migrate has no developer-rate option. It uses the breakdown default of $65 an hour unless `minici-usage.yml` sets `dev_hourly_rate_usd`.
- **Translation is a draft.** Review anything the translator does not model, such as custom actions, secrets and environment protection rules.
- **Check the rates your plan pays.** The catalog lists the GitLab small Linux SKU at $0.010 a minute and the GitHub `ubuntu-24.04-arm` SKU at $0.005 a minute (`minici catalog list --filter gitlab` and `--filter ubuntu-24.04-arm`). Those are list rates, and your plan may differ.

## Questions people ask

### Is the payback verdict a forecast?

No. It is the model's output from three inputs: the monthly compute difference, a formula for the one-time engineering hours and the default developer rate. Use it to decide whether a move deserves a closer look, not as a commitment.

### Why do the ARM64 figure and the edit total differ?

The receipt does not say. The ARM64 line repeats the breakdown figure, as its label says. The edit total comes from re-running the cost model on the edited workflows.

### Why does the GitLab receipt say more expensive?

The model prices the target platform higher per month for this workflow set, and the verdict reports that. The receipt does not list the per-platform figures, so compare the rates with `minici catalog list`, and read the plan tiers against your own invoice.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Safe CI architecture migration to ARM64](/blog/safe-ci-architecture-migration-arm64/)
- [GitLab CI cost with MiniCI merge request receipts](/blog/gitlab-ci-cost-with-minici-merge-request-receipts/)
