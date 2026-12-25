# What a GitLab Merge Request Adds to Your CI Bill

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/gitlab-ci-cost-with-minici-merge-request-receipts/`
> - **Meta Title:** `GitLab CI Cost per Merge Request with MiniCI`
> - **Meta Description:** `Price each GitLab CI job from its runner tag, then see the change a merge request makes. Sample pipeline, real output, and the GitLab rates used.`
> - **Target Keywords:** `GitLab CI cost calculator`, `GitLab CI minutes cost per job`, `GitLab merge request CI cost`, `MiniCI GitLab`

---

**Quick answer:** MiniCI prices each GitLab CI job from its runner tag, using the rates in `pricing/gitlab.json`, which match the public `site/pricing/gitlab.csv`. It multiplies the cost per run by 433 runs a month, the default for 25 merge requests a week with four pushes each. An untagged job is priced at the small Linux rate of $0.01 per minute. The `minici comment gitlab` verb renders a merge request note on your machine and posts it only when you pass `--post` and a token.

## A merge request can add minutes nobody priced

A merge request adds a visual test job with `parallel: 3` on a large runner. The diff is eight lines of YAML. The reviewer checks the test logic, approves, and merges. Nobody saw the minutes. The bill shows up at the end of the month, when the change is weeks old.

The pipeline below is a sample built for this post, not a customer's. The base pipeline has five jobs, which expand to ten copies. The second commit adds the visual test job, so you can see what the diff reports.

## How the price is built

Monthly cost is three numbers multiplied together: billed minutes per run, the rate per minute for the runner, and runs per month. Here is the arithmetic for the unit-tests job, which runs six parallel copies on a small Linux runner:

- Billed minutes per run: 5.1, the sum across the six copies
- Rate on `saas-linux-small-amd64`: $0.01 per minute
- Cost per run: 5.1 × $0.01 = $0.051
- Runs per month: 433
- Monthly cost: $0.051 × 433 = $22.08

The breakdown table shows minutes to one decimal place. The cost columns use unrounded minutes, so multiplying a displayed row by hand can be off by a few cents.

The rates come from `pricing/gitlab.json`, which matches the public `site/pricing/gitlab.csv`. The runner tag in the YAML, such as `saas-linux-small-amd64`, maps to one of these SKUs:

| SKU in the CSV | vCPU | Rate per minute |
| :--- | :---: | :---: |
| `linux_x64_small` | 2 | $0.01 |
| `linux_x64_medium` | 4 | $0.02 |
| `linux_x64_large` | 8 | $0.03 |
| `linux_x64_xlarge` | 16 | $0.06 |
| `macos_medium_m1` | 4 | $0.06 |
| `linux_gpu_standard` | 4, with GPU | $0.07 |
| `self_hosted` | any | $0 |

The same file lists `plan_free` at 400 minutes a month, `plan_premium` at $29 per user per month with 10,000 minutes, and `compute_pack_1000` at $10 for 1,000 minutes.

Two details matter for the estimate. An untagged job is priced at `saas-linux-small-amd64`, the small Linux default in `crates/minici/src/engine.rs`. And `self_hosted` is $0 per minute in the CSV, so the dollar figure for your own runners is the SaaS price, not your VM bill.

The parser reads each job's `tags`, its `parallel` count, `parallel: matrix` expansion, `timeout`, `cache`, and artifact `expire_in`. A `parallel: 6` job counts as six jobs, and so does a matrix of two Node versions times three suites.

## Run it

Run these from the root of the repository. The first, third, and fifth commands only read. The second and fourth write a file, because of `--out-file`.

```
minici breakdown --path . --format table --all
minici breakdown --path . --format markdown --quiet --out-file minici-cost.md
minici diff --path . --compare-to origin/main --format table
minici comment gitlab --path . --compare-to origin/main --out-file minici-mr-note.md
minici shrink --path .
```

The breakdown table for the sample head branch, trimmed to the job rows and the total:

```
 WORKFLOW / JOB                              MATRIX × RUNNER           BILLED MINS    RATE/MIN    COST/RUN   MONTHLY COST
 .gitlab-ci.yml • build                      1x saas-linux-medium-...         0.8m   $0.0200/m      $0.017       $7.36/mo
 .gitlab-ci.yml • unit-tests                 6x saas-linux-small-a...         5.1m   $0.0100/m      $0.051      $22.08/mo
 .gitlab-ci.yml • e2e-tests                  1x saas-linux-large-a...         0.8m   $0.0300/m      $0.025      $11.04/mo
 .gitlab-ci.yml • macos-smoke                1x saas-macos-medium-m1          0.8m   $0.0600/m      $0.051      $22.08/mo
 .gitlab-ci.yml • container-image            1x saas-linux-small-a...         0.8m   $0.0100/m      $0.009       $3.68/mo
 .gitlab-ci.yml • visual-tests               3x saas-linux-large-a...         2.5m   $0.0300/m      $0.076      $33.13/mo
 OVERALL TOTAL (433 runs/mo • paid tier)     13 expanded job(s)              11.1m           -      $0.230      $99.37/mo
```

The diff against `origin/main` after the second commit, trimmed to the summary lines:

```
1. Matrix Jobs       : 10 jobs -> 13 jobs (+3 jobs)
2. Billed Mins / Run : 8.5m -> 11.1m (+2.5m / run)
3. Monthly CI Cost   : $66.25/mo -> $99.37/mo (+$33.12/mo • +50.0%)
4. Dev Wait Cost ($) : $318.98/mo -> $318.98/mo (+$0.00/mo)
5. Key Changes (1)   : Added job `visual-tests` (`.gitlab-ci.yml`): `3x saas-linux-large-amd64` (+$0.076/run)
```

The added job is one job with three parallel copies on a large runner. The table shows 2.5 billed minutes for the three copies together, at $0.076 per run. That per-run figure is rounded to three decimals, so 433 runs multiplied by it gives $32.91. The unrounded value gives the $33.13 in the job's monthly row. The diff reports +$33.12 a month. Quote that figure, because it is the change between the two runs.

The merge request note that `minici comment gitlab` renders carries the same numbers as a table. These are the rows a reviewer reads first:

| Metric | Base branch | MR branch (head) | Delta |
| :--- | :--- | :--- | :--- |
| Expanded matrix jobs | 10 jobs | 13 jobs | +3 jobs |
| Billed minutes per run | 8.5 mins | 11.1 mins | +2.5 mins / run |
| Monthly CI compute cost | $66.25/mo | $99.37/mo | +$33.12/mo (+50.0%) |
| Monthly developer wait cost | $318.98/mo | $318.98/mo | +$0.00/mo |

The note also prints a free-tier quota percentage. It is a separate calculation against the 400 free minutes in the plan, so a busy pipeline can show a figure far above 100%. Quote the dollar figures to finance.

## How to read the output

- **Expanded matrix jobs** counts `parallel` and `parallel: matrix` copies, not YAML job names.
- **Billed minutes per run** is the sum of each job's minutes across all copies.
- **Monthly compute cost** is cost per run times 433.
- **Developer wait cost** uses the critical path at $65 an hour with a 40% productivity loss. In this diff the wait line did not move, so the new job did not lengthen the critical path. It added compute cost only.

## Posting the note

`minici comment gitlab --post` needs a token. It uses `GITLAB_TOKEN` in a `PRIVATE-TOKEN` header, or `CI_JOB_TOKEN` in a `JOB-TOKEN` header, from `crates/minici/src/main.rs`. Without either, the command prints a warning and posts nothing. The merge request number comes from `CI_MERGE_REQUEST_IID`, and the project from `CI_PROJECT_ID` or `CI_PROJECT_PATH`.

`--behavior update` is the default and edits the existing note. `--behavior new` adds another note. The note carries a hidden MiniCI marker, so a later run can find and update it. This post did not post a note to a live merge request, so the posting path comes from the source and the help text.

## When not to use it

- The numbers are estimates from the YAML and the default run count, not from your pipeline history.
- The GitLab telemetry pull in `crates/minici/src/telemetry.rs` requests one page of 100 jobs. Use it as a sample, not a full month of history.
- The `--compare-to origin/main` flag needs that ref in the clone. A shallow clone may not include the target branch, so fetch it first.
- Self-hosted runners show $0 per minute, so they do not produce a dollar figure.
- The note's two hygiene lines, for superseded pushes and path filters, use GitHub Actions wording. The sample's GitLab file triggered both, so treat them as a known gap, not a to-do list.

## What to do this week

1. Run `minici breakdown --path . --format table --all` on your largest pipeline and read the top five rows.
2. Add `minici comment gitlab --compare-to` to merge request pipelines, with the target set to your default branch.
3. Tag every job that runs on a larger runner, so the price matches what you expect. Untagged jobs price as small Linux.
4. Set `timeout` on every job. The breakdown reports jobs without a timeout as a cost risk.

## Questions people ask

### How do I estimate GitLab CI cost for each merge request?

Run `minici diff --path . --compare-to origin/main --format table` in the merge request pipeline. It prices the head and the base with the same rates and reports the change per run and per month. The monthly figure assumes 433 runs, which you can change with `--prs-per-week` and `--pushes-per-pr`.

### Which GitLab runner rates does MiniCI use?

The rates in `pricing/gitlab.json`, which match `site/pricing/gitlab.csv`. Small Linux is $0.01 per minute, medium is $0.02, large is $0.03, xlarge is $0.06, the M1 macOS runner is $0.06, and the GPU runner is $0.07. Self-hosted runners are $0 in that file.

### Can MiniCI post the cost note to a GitLab merge request?

Yes, with `minici comment gitlab --post`. It needs `GITLAB_TOKEN` or `CI_JOB_TOKEN` in the environment. Without a token, the command renders the note and does not post it.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Bitbucket Pipelines cost per pull request with MiniCI](/blog/bitbucket-pipelines-cost-with-minici/)
- [What one pull request really costs in CI](/blog/what-a-pull-request-really-costs-in-ci/)
