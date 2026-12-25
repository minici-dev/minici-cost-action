# What a Bitbucket Pipelines Pull Request Adds to Your Bill

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/bitbucket-pipelines-cost-with-minici/`
> - **Meta Title:** `Bitbucket Pipelines Cost per Pull Request with MiniCI`
> - **Meta Description:** `Price Bitbucket Pipelines steps by size, from 1x to 32x, and see what a pull request adds. Sample file, real output, and a YAML anchor gap.`
> - **Target Keywords:** `Bitbucket Pipelines cost`, `Bitbucket Pipelines pricing per minute`, `Bitbucket pull request CI cost`, `bitbucket-pipelines.yml size`

---

**Quick answer:** MiniCI prices each Bitbucket Pipelines step from its `size`, where 1x is $0.01 per minute, 2x is $0.02, 4x is $0.04, and 8x is $0.08 in `site/pricing/bitbucket.csv`, and then multiplies by runs per month. In the current parser, a step written as a YAML alias (`- step: *name`) loses its name and its size, so it bills at the 1x rate. Aliased steps also default to 4.0 minutes (`crates/minici/src/engine.rs`, line 2913), which adds a cost of their own. Expand aliased steps into full blocks and check the total against the expanded file before you rely on it.

## A size 8x step runs on every push

A pull request pipeline gets an end-to-end step at `size: 4x`. Someone copies the deploy step from the main branch pipeline, which is `size: 8x`, into the pull request section as well. Every push now runs both. Nobody looks at the size, because the size is one line in a file that mostly shows commands.

Bitbucket prices minutes by size. A 4x step bills four times the minute rate of a 1x step, so a size change is a cost change. The file in this post is a sample I wrote for the test, not a customer's pipeline.

## How the price is built

Monthly cost is billed minutes per run, times the rate for the step's size, times runs per month. The per-minute rates in the table below match `site/pricing/bitbucket.csv`. The binary embeds a different file, `pricing/bitbucket.json` (`crates/minici/src/catalog.rs`, line 846), whose plan prices are $3.65 and $8.00 per user per month, where the CSV has $3.30 and $6.60.

| Size | Rate per minute | Billing rule in the CSV |
| :--- | :---: | :--- |
| 1x | $0.01 | Rounded up per job |
| 2x | $0.02 | Rounded up per job |
| 4x | $0.04 | Rounded up per job |
| 8x | $0.08 | Rounded up per job |
| 16x | $0.16 | Rounded up per job |
| 24x | $0.24 | Rounded up per step, standard plan |
| 32x | $0.32 | Rounded up per step, standard plan |

The same file lists the plan allowances: 50 minutes a month on the free plan, 2,500 on standard at $3.30 per user per month, 3,500 on premium at $6.60 per user per month, and $10 for each extra 1,000 minutes. Self-hosted runners are $0 per minute.

The rounding rule matters for short steps. Under the per-job rule in the CSV, a 1.2-minute step bills as two minutes. The breakdown output shows that overhead as its own line.

The parser reads steps under `pipelines:`. It skips steps under `definitions:` because they are templates, and it reads a `size:` line inside a step to pick the runner (`crates/minici/src/engine.rs`, around lines 2655 and 2793). That is the part that goes wrong with aliases. A step written as `- step: *build` has no body in the `pipelines:` section, because its body sits in `definitions:`. The parser counts the step, gives it a generic name, and bills it at the default 1x rate.

## Run it

Run these from the repository root. The `comment` line writes a file only because of `--out-file`.

```
minici breakdown --path . --format table --all
minici breakdown --path . --format markdown --quiet --out-file minici-cost.md
minici diff --path . --compare-to origin/main --format table
minici comment bitbucket --path . --compare-to origin/main --out-file minici-pr-note.md
```

I ran the breakdown on two versions of the same sample. The first writes every step out in full. The second uses YAML anchors for the build and test steps, which is a common way to keep a file short. These are the totals:

```
Expanded file (sizes written out)
  Build        1x bitbucket-2x   5.0m  $0.0200/m   $0.100   $43.30/mo
  Build        1x bitbucket-2x   5.0m  $0.0200/m   $0.100   $43.30/mo
  Test         1x bitbucket-1x   4.0m  $0.0100/m   $0.040   $17.32/mo
  Lint         1x bitbucket-1x   2.0m  $0.0100/m   $0.020    $8.66/mo
  E2E          1x bitbucket-4x   2.0m  $0.0400/m   $0.080   $34.64/mo
  Deploy       1x bitbucket-8x   1.0m  $0.0800/m   $0.080   $34.64/mo
  OVERALL TOTAL (433 runs/mo, paid tier)                    $181.86/mo

Anchored file (same steps, written as *aliases)
  step-1       1x bitbucket-1x   4.0m  $0.0100/m   $0.040   $17.32/mo
  step-2       1x bitbucket-1x   4.0m  $0.0100/m   $0.040   $17.32/mo
  step-3       1x bitbucket-1x   4.0m  $0.0100/m   $0.040   $17.32/mo
  Lint         1x bitbucket-1x   2.0m  $0.0100/m   $0.020    $8.66/mo
  E2E          1x bitbucket-4x   2.0m  $0.0400/m   $0.080   $34.64/mo
  Deploy       1x bitbucket-8x   1.0m  $0.0800/m   $0.080   $34.64/mo
  OVERALL TOTAL (433 runs/mo, paid tier)                    $129.90/mo
```

The expanded total is $181.86 a month, and the anchored total is $129.90. The three aliased steps (two builds and the test) all bill at 1x. In the expanded file, the builds bill at 2x. The minute estimate also differs, 4.0 against 5.0 for a build. An alias has no visible script, so the parser uses a 4.0-minute default (`crates/minici/src/engine.rs`, line 2913).

The expanded file is the one to trust until the parser reads aliased steps correctly.

## How to read the output

- Each row is one step. A `parallel` block counts each of its steps.
- Billed minutes are static estimates from the YAML, not measured run times.
- The rate column is the size's rate from the CSV. The runner column shows the size the parser assigned, so a `bitbucket-1x` on a step you meant as 2x is the first thing to check.
- The rounding overhead line shows how much the per-job rounding adds per run.

## Posting the note

`minici comment bitbucket --post` sends a sticky note to the pull request. It reads `BITBUCKET_TOKEN`, or `BITBUCKET_ACCESS_TOKEN`, and sends it as a bearer token. The pull request number comes from `BITBUCKET_PR_ID`, and the repository from `BITBUCKET_REPO_FULL_NAME`. A later run finds the note by its title text, `MiniCI Pull Request CI/CD Cost Diff` (`crates/minici/src/main.rs`, lines 2023 and 2081). Without a token, the command prints a warning and posts nothing. I did not post a note during this work.

## When not to use it

- The numbers are estimates from the YAML and the default run count. They do not include pipelines you trigger from the Bitbucket interface and do not keep in the file.
- Aliased steps undercount, as shown above.
- The Bitbucket telemetry pull requests one page of 50 pipelines (`crates/minici/src/telemetry.rs`). Use it for a sample, not a full month.
- Self-hosted runners do not produce a dollar figure, because the CSV lists them at $0.

## What to do this week

1. Run `minici breakdown --path . --format table --all` and compare each row's size with the `size:` you wrote.
2. Expand any `- step: *name` alias into a full block until the parser reads those sizes correctly.
3. Add `max-time` to steps that can hang. Bitbucket enforces max-time; MiniCI only reads it (`crates/minici/src/engine.rs`, line 2761).
4. Compare your monthly minutes from the breakdown with the 50-minute free allowance and the 2,500-minute standard allowance.
5. Turn on `comment bitbucket --post` only after you have scoped the token.

## Questions people ask

### How much does a Bitbucket Pipelines minute cost?

According to `site/pricing/bitbucket.csv`, a 1x step is $0.01 per minute, 2x is $0.02, 4x is $0.04, 8x is $0.08, and 16x is $0.16. The 24x and 32x sizes are $0.24 and $0.32 on the standard plan. Plan allowances are separate: 50 free minutes, 2,500 on standard, 3,500 on premium, and $10 for each extra 1,000 minutes.

### Does MiniCI handle Bitbucket YAML anchors?

Only partly. It counts aliased steps, but it does not read their name or size from the `definitions:` block, so they bill at the 1x rate. Expand them into full step blocks and compare the total with the expanded file before you rely on the number.

### Can MiniCI post a cost note on a Bitbucket pull request?

Yes. `minici comment bitbucket --post` posts a sticky note using `BITBUCKET_TOKEN` or `BITBUCKET_ACCESS_TOKEN`. Without a token it prints a warning and does not post.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [What a GitLab merge request adds to your CI bill](/blog/gitlab-ci-cost-with-minici-merge-request-receipts/)
- [What one pull request really costs in CI](/blog/what-a-pull-request-really-costs-in-ci/)
