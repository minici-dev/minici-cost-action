# Matrix Builds and Caching for Beginners: Time and Cost

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/devops-tutorial-matrix-builds-and-caching-for-beginners/`
> - **Meta Title:** `Matrix Builds and Caching for Beginners`
> - **Meta Description:** `What a GitHub Actions matrix is, how it multiplies jobs, and how caching changes time and cost, with a small workflow and a hand calculation.`
> - **Target Keywords:** `GitHub Actions matrix`, `GitHub Actions cache`, `GitHub Actions matrix cost`, `GitHub Actions dependency caching`

---

**Quick answer:** A matrix runs one job for every combination of its values, so two operating systems and two Python versions create four jobs, and each job bills separately. A cache makes a job faster by reusing downloads from an earlier run. It lowers the bill only when the shorter job rounds down to fewer whole billed minutes, because GitHub rounds each job up.

## The concept: one job per combination

Most teams test more than one environment: several operating systems, several language versions, or both. Writing a separate job for each one is tedious and easy to get wrong. A matrix lets you list the values once, and the runner creates one job for each combination.

The catch is that each job is billed on its own. Every combination is a separate runner, a separate set of minutes, and a separate charge. A matrix saves you typing. It does not save you minutes.

## Step 1: Count the jobs before you run them

Here is a small workflow. It is valid YAML, and we parsed it to confirm the job count.

```yaml
name: tests
on:
  pull_request:

jobs:
  test:
    runs-on: ${{ matrix.os }}
    timeout-minutes: 15
    strategy:
      matrix:
        os: [ubuntu-24.04, macos-15]
        python: ["3.12", "3.13"]
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-python@v5
        with:
          python-version: ${{ matrix.python }}
          cache: pip
      - run: python -m pip install -r requirements.txt
      - run: python -m pytest
```

Read it line by line:

- `on: pull_request:` runs the workflow on every pull request.
- `runs-on: ${{ matrix.os }}` picks the runner for each combination.
- `timeout-minutes: 15` stops a hung job at 15 minutes.
- `strategy: matrix:` holds the lists. `os` has 2 values and `python` has 2, so there are 2 × 2 = 4 combinations.
- `cache: pip` tells the setup step to save and reuse pip downloads between runs (general knowledge about actions/setup-python, not from this repo).
- The last two `run:` lines install dependencies and run the tests.

Parsed, the file has four combinations: Ubuntu and macOS, each with Python 3.12 and 3.13. Count combinations before you merge a matrix change by multiplying the length of each list.

Our own repo shows the effect. `matrix.yml` lists nine operating systems on line 21, so that one workflow creates nine jobs on every pull request.

## Step 2: Multiply the cost by hand

Each job bills its own rounded minutes at its runner's rate. Here are the rates the repo records (`site/pricing/github.csv`): $0.006 per minute for Linux 2-core x64, and $0.062 for macOS 3-core.

Use a made-up but simple input: each job takes 6 minutes. Replace it with the number from your own run history.

1. Linux job: 6 minutes × $0.006 = $0.036.
2. macOS job: 6 minutes × $0.062 = $0.372.
3. Per push, the tiny matrix runs two Linux jobs and two macOS jobs: 2 × $0.036 + 2 × $0.372 = **$0.816**.
4. Per month, at the repo's default of 433 runs: $0.816 × 433 = **$353.33**.

Now remove the macOS legs. The Linux legs alone cost 2 × $0.036 × 433 = **$31.18**. The two macOS legs add the other $322.15. The expensive part of this matrix is the operating system, not the number of Python versions.

## Step 3: What a cache changes

A cache stores files from one run and restores them in the next. With `cache: pip`, the pip download folder is reused, so `pip install` does not fetch the same packages again. Caches are usually keyed by a hash of the requirements file, so a changed file gets a fresh cache. That key behavior is general knowledge about GitHub's cache action. Check the action's docs for your version.

The repo's cost model assumes a pip install drops from 45 to 150 seconds cold to 5 to 15 seconds cached (`crates/minici/src/catalog.rs`, line 160). That is a modeled range, not our measurement.

A cache changes two things, and they are not the same. **Time** falls when the cached step is shorter. **Cost** falls only when the billed minutes fall, because GitHub rounds up each job. Work through both with an assumed timeline: setup 0.5 minutes, tests 3.0 minutes, and install 1.5 minutes cold or 0.25 minutes cached.

- **Cold run:** 0.5 + 1.5 + 3.0 = 5.0 minutes, billed as **5 minutes**. On macOS, 5 × $0.062 = $0.310.
- **Cached run:** 0.5 + 0.25 + 3.0 = 3.75 minutes, billed as **4 minutes**. On macOS, 4 × $0.062 = $0.248.

The cache moved one whole billed minute, so it lowered the cost of that job.

Now try the rounding case. The cold run takes 4.6 minutes and the cached run takes 4.1 minutes. Both bill 5 minutes. The job finishes 30 seconds sooner, but the bill does not change at all. A cache is worth checking against the bill, not just the stopwatch.

## Step 4: Caches have their own storage bill

Cache storage has its own allowance: 10 GB per repository is included (`docs/pricing-sources/github-actions-billing.txt`, line 40), and usage above that is billed at $0.07 per GB-month (line 164).

## Questions people ask

### Does a bigger matrix always cost more?

Yes, per run, because every combination bills its own minutes. It does not always take longer, because the combinations run in parallel. Time and cost move separately, so track both.

### Will a cache always make my build faster?

No. The first run on a new key is cold, and a small install gains little. Measure one cold and one cached run before you count on it.

### Can I turn a cache off?

Yes. Remove the `cache:` line, or set it to `false` where the action supports that option. The repo's parser treats an explicit `cache: false` as no cache (`crates/minici/src/engine.rs`, line 1408).

## Where MiniCI fits

The repo's cost tool, MiniCI, expands every matrix in your workflows and prints the cost of each job. `minici breakdown --path .` is the command.

Two details matter. The tool reads step estimates from `# est-minutes: 3` comments (`crates/minici/src/engine.rs`, line 1347). The accepted forms are `est-minutes:` and `estimated-minutes:` (engine.rs:1347-1349). We tested a one-job workflow with comments of 3 and 4 minutes. Written as `# est-minutes:`, it priced 7.0 billed minutes. Written as `# est:`, the same job billed 1.0 minute, so the 3 and 4 minute comments were not used. The cache effect is also a formula: it trims steps estimated above 1.5 minutes by about 8 to 17 percent (`engine.rs`, around line 1903). Replace that estimate with measured minutes before you rely on it.

The test workflow is below, with `# est-minutes:` comments. It has one job and two steps, and each step has an estimate comment above it. The `# est:` version differed only in the comment prefix.

```yaml
name: est-check
on:
  pull_request:

jobs:
  test:
    runs-on: ubuntu-24.04
    steps:
      # est-minutes: 3
      - run: echo step one
      # est-minutes: 4
      - run: echo step two
```

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- /blog/devops-tutorial-how-github-actions-bills-minutes/ covers per-job rounding and the runner rates used here.
- /blog/ci-cost-anti-patterns-we-found-in-our-own-workflows/ shows a matrix, a missing cache, and the cost we found in our own files.
