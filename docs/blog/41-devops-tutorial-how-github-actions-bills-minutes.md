# How GitHub Actions Bills Minutes: A Beginner's Tutorial

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/devops-tutorial-how-github-actions-bills-minutes/`
> - **Meta Title:** `How GitHub Actions Bills Minutes: Beginner Tutorial`
> - **Meta Description:** `Learn how GitHub Actions bills minutes: per-job rounding, runner rates, public versus private repos, and a worked calculation you can redo by hand.`
> - **Target Keywords:** `how GitHub Actions bills minutes`, `GitHub Actions per-minute rate`, `GitHub Actions public repo free`, `GitHub Actions included minutes`

---

**Quick answer:** GitHub bills each job on its own, rounds each job's time up to the next whole minute, and multiplies those minutes by a rate that depends on the runner's operating system. Standard hosted runners in public repositories are free. In private repositories, a monthly included amount covers usage first, and only the excess is billed. A five-minute Linux job that runs 433 times a month costs $12.99 at the published rate.

## The concept: a bill is minutes times a rate

A continuous integration (CI) run is a set of jobs, and each job runs on a runner, which is a machine that GitHub hosts for you. Billing adds up each job's minutes. It does not use the clock time of the whole workflow. If you understand that, the rest of the bill follows from three facts: rounding, rates, and the included amount.

## Step 1: Each job rounds up on its own

GitHub's runner pricing notes say it plainly: "GitHub rounds the minutes and partial minutes each job uses up to the nearest whole minute" (`docs/pricing-sources/github-actions-runner-pricing.txt`, line 14). The rounding applies per job, not per workflow. The repo's price table marks it as `ceil_minute_per_job` (`site/pricing/github.csv`).

That means one second costs a full minute. A job that takes 4 minutes and 1 second bills 5 minutes. A job that takes exactly 4 minutes bills 4. Four matrix legs that each take 4 minutes and 1 second bill 20 minutes, not the 16 minutes and 4 seconds you might expect.

## Step 2: The runner sets the rate

Each runner type has its own per-minute price. These are the published rates the repo records:

| Runner | Rate per minute | Repo source |
| :--- | ---: | :--- |
| Linux 2-core x64 | $0.006 | `github.csv` row `linux`; billing notes, baseline table |
| Linux 2-core arm64 | $0.005 | `github.csv` row `linux_arm64_2core` |
| Windows 2-core x64 | $0.010 | `github.csv` row `windows` |
| macOS 3-core | $0.062 | `github.csv` row `macos` |

Do not confuse two multipliers. The repo's quota model weights minutes 1x for Linux, 2x for Windows, and 10x for macOS (`docs/CAPABILITIES_AND_LIMITATIONS.md`, line 69). Those are the model's weights for comparing quota use. The real price ratios are about 1.7x for Windows and 10.3x for macOS, computed from the table above.

## Step 3: The included amount is dollars, not minutes

GitHub gives each plan a monthly included amount. The billing notes state it as money: "The included compute usage is expressed as a monetary amount, not a fixed number of minutes" (`docs/pricing-sources/github-actions-billing.txt`, line 114). The Free plan includes $12 of compute, and the Pro plan includes $18.

Divide the included amount by a rate to get minutes:

- $12 / $0.006 = 2,000 Linux 2-core minutes. This matches the `plan_free` row in `github.csv`, which lists 2,000.
- $12 / $0.010 = 1,200 Windows minutes.
- $12 / $0.062 = about 193 macOS minutes.

The same $12 covers very different amounts of work depending on the runner. The pricing page is the place to confirm which runner types draw from the included amount. Our CSV marks 2-core rows as drawing from it and 4-core rows as not, while the billing notes say larger runners can draw from it on Team and Enterprise plans (`docs/pricing-sources/github-actions-billing.txt`, line 18). Check that on the pricing page before you plan around it.

## Step 4: Public and private repositories differ

The billing notes say standard hosted runners in public repositories are free (`docs/pricing-sources/github-actions-billing.txt`, lines 21 and 115-116). Larger runners are still billed for public repositories (line 23). Self-hosted runners are free under the same notes (line 22).

Our pricing file marks the self-hosted row, `$0.002` per minute, as "announced, not in effect" (`site/pricing/github.csv`, row `self_hosted`). Treat that as a status from our file, and check the provider's page before you count on it either way.

The repo's cost code applies the public exemption only to GitHub Actions and Azure runners, and only when the repository is marked public (`crates/minici/src/providers.rs`, lines 170-172). If visibility is unknown, the exemption does not apply, so the estimate is priced as if the repo were private. Storage is different: the cost code treats artifact storage as unlimited for public repositories (`crates/minici/src/engine.rs`, line 5964). Our pricing notes do not say that, so check it against the provider's storage page before you rely on it.

## Worked calculation you can redo by hand

Start with one Linux job that takes 4 minutes and 20 seconds per run. Use the repo's default run count: 25 pull requests a week, 4 pushes per pull request, and 4.33 weeks a month, which gives 433 runs (`crates/minici/src/engine.rs`, line 5518). Those inputs are assumptions. Swap in your own.

1. Round the job's time up: 4 minutes 20 seconds is 4.33 minutes, which bills as **5 minutes**.
2. Multiply by the Linux rate: 5 × $0.006 = **$0.030 per run**.
3. Multiply by the run count: 433 × $0.030 = **$12.99 per month**.

The repo's breakdown prints the same $12.99 for a five-minute Linux job (`public-validation.yml`, the `validate` job on `ubuntu-latest`). Now change one input:

- The same job on macOS: 5 × $0.062 = $0.310 per run, and 433 × $0.310 = **$134.23 per month**. That is about ten times the Linux figure, and the breakdown prints $134.23 for the same macOS job.
- The same job, but it finishes in 4 minutes exactly: 4 × $0.006 = $0.024 per run, and 433 × $0.024 = **$10.39 per month**. The one-second difference between 4:00 and 4:01 is worth 433 × $0.006 = **$2.60 a month**.

Failed runs bill too. GitHub's example is a 10-minute workflow that fails after 5 minutes: the 5 minutes count, and a successful re-run adds its own minutes, for 15 total (`docs/pricing-sources/github-actions-billing.txt`, line 79).

## Questions people ask

### Why does my invoice differ from the estimate?

The estimate uses an assumed run count, and the invoice uses your real one. Redo the three steps above with your count from the billing usage page.

### Do failed jobs cost money?

Yes. You pay for the minutes they used, rounded up per job. A job that fails early is cheap, and one that fails after a long test run is not.

### Is a public repository always free?

Not entirely. Standard hosted runners in public repositories are free, but larger runners are billed (`docs/pricing-sources/github-actions-billing.txt`, line 23). Check the storage rules for your case on the provider's page.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- /blog/devops-tutorial-matrix-builds-and-caching-for-beginners/ explains how a matrix multiplies these jobs, and how caching changes the minutes.
- /blog/ci-cost-anti-patterns-we-found-in-our-own-workflows/ applies these rules to a real set of workflow files.
