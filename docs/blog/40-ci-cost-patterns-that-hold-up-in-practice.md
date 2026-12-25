# CI Cost Patterns That Hold Up in Real GitHub Workflows

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/ci-cost-patterns-that-hold-up-in-practice/`
> - **Meta Title:** `CI Cost Patterns That Hold Up in Real GitHub Workflows`
> - **Meta Description:** `Cost patterns our own GitHub Actions workflows already use, each with a file citation, a one-line reason, and a reusable YAML example you can parse.`
> - **Target Keywords:** `GitHub Actions concurrency cancel-in-progress`, `GitHub Actions timeout-minutes`, `GitHub Actions cost optimization`, `GitHub Actions fetch-depth`

---

**Quick answer:** Our eight GitHub Actions workflows already use seven patterns that save minutes: concurrency groups that cancel superseded runs, job timeouts, manual gates for expensive jobs, build jobs held behind their tests, Linux runners with a native arm64 build, full git history only where a job needs it, and short artifact retention. We have no cache keys and no path filters, so those are gaps, not patterns. The companion post, /blog/ci-cost-anti-patterns-we-found-in-our-own-workflows/, lists what we still need to fix.

## The situation

A cost review usually starts with what is wrong. The other half of the job is finding what a repo already does right, because those settings are easy to lose when a workflow gets copied and edited. We went through our eight files and listed the settings that change how many minutes a run bills.

Each pattern below has a file citation and one reason it saves time or money. The reasons come from the workflow itself, not from a benchmark.

## The patterns

### 1. Concurrency groups that cancel superseded runs

`minici-pr-bot.yml:9-11` and `public-validation.yml:26-28` set a `concurrency` group keyed to the pull request number and `cancel-in-progress: true`. A new push cancels the older run for the same pull request, so the superseded run stops billing. The breakdown counts both workflows as cancelling.

### 2. Timeouts on the expensive jobs

Seven jobs cap their runtime: `ci.yml:15` (20 minutes), `release.yml:21`, `:73`, and `:131` (15, 20, and 15 minutes), `public-validation.yml:35` (30 minutes), `public-validation.yml:65` (10 minutes), and `minici-pr-bot.yml:29` (10 minutes). A hung job stops at the cap instead of at the platform default. Six other jobs have no cap, as the companion post shows.

### 3. Expensive work behind an explicit gate

`public-validation.yml:12` and `:17` default both expensive options to `false`. The `validate` job at `:32` runs only for manual runs or the test branch, and `test-comment` at `:62` runs only for a manual run that sets the input. Reason: nothing expensive runs on an ordinary pull request unless someone asks for it.

`minici-pr-bot.yml:20-27` runs the `@minici` command only for OWNER, MEMBER, COLLABORATOR, and CONTRIBUTOR commenters (minici-pr-bot.yml:27) and skips bot comments (`:24`) and the bot's own sticky comment (`:25`). Reason: the bot cannot trigger itself in a loop, and an untrusted commenter cannot start a build.

### 4. Gate the build behind the tests

`ci.yml:28` (`needs: test-suite`), `release.yml:71` (`needs: verify-gates`), and `release.yml:129` (`needs: build-matrix`) hold back expensive jobs until their gate passes. Reason: a failing gate means the six release build legs never start.

### 5. Linux where Linux will do, and native arm64 where the target is arm64

`ci.yml:29`, `minici-pr-bot.yml:28`, `boundary.yml:12`, and `supply-chain.yml:17` all run on `ubuntu-latest`. The release builds the `aarch64-unknown-linux-musl` target on `ubuntu-22.04-arm` (`release.yml:83`). Reason: arm64 Linux bills at $0.005 a minute against $0.006 for x64 Linux (`site/pricing/github.csv`, rows `linux_arm64_2core` and `linux`), and the build runs on the same CPU as its target.

### 6. Full history only where a job needs it

Four checkouts set `fetch-depth: 0`: `minici-cost.yml:15`, `minici-pr-bot.yml:33`, `public-validation.yml:73`, and `release.yml:135`. Every other checkout keeps the default shallow clone. Reason: a full clone takes longer on every run, so only jobs that diff against a base branch or move tags pay for it.

### 7. Short retention on release artifacts

`release.yml:125` sets `retention-days: 7`. Reason: the publish job downloads the artifacts (`release.yml:136`) inside the same run, and the GitHub Release keeps the durable copy, so a week of artifact storage is enough.

### Pinned action SHAs: a supply-chain choice, not a cost one

Most checkouts pin the action to a full commit SHA, for example `ci.yml:21`. The pin does not change the bill, so we list it only for completeness. The pinning is mixed: `boundary.yml:15` uses `@v4`, `minici-cost.yml:17` uses `@v1`, and `supply-chain.yml:23` uses `@stable`.

### What we do not have yet

We have no cache keys and no path filters. The breakdown estimates $504.40 a month for caching the 22 jobs the cost model counts as uncached (0 of 28 expanded jobs use a cache), which is a model estimate, not a measurement. The companion post covers both gaps.

## A reusable example

This file combines the patterns above in one short workflow. It uses only settings the repo already uses.

```yaml
name: build
on:
  pull_request:
  push:
    tags: ["v*.*.*"]
  workflow_dispatch:
    inputs:
      live_sync:
        description: Sync telemetry (manual, off by default)
        type: boolean
        default: false

concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}

jobs:
  test:
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    steps:
      - uses: actions/checkout@v4
      - run: cargo test --locked

  build:
    needs: test
    if: startsWith(github.ref, 'refs/tags/v')
    runs-on: ${{ matrix.os }}
    timeout-minutes: 20
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-22.04-arm, ubuntu-24.04-arm]
    steps:
      - uses: actions/checkout@v4
      - run: cargo build --release --locked
      - uses: actions/upload-artifact@v4
        with:
          name: bin-${{ matrix.os }}
          path: target/release/app
          retention-days: 7

  sync:
    if: github.event_name == 'workflow_dispatch' && inputs.live_sync
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    steps:
      - run: echo "expensive sync, manual only"
```

Each part maps to a pattern: the `concurrency` block is pattern 1, the three `timeout-minutes` lines are pattern 2, the `needs` and `if` lines on `build` are pattern 4, the `sync` job is pattern 3, the arm64 matrix is pattern 5, and `retention-days: 7` is pattern 7. The `checkout` steps use the default shallow clone, as pattern 6 expects.

We parsed the file with Ruby's YAML module, since Python's `yaml` module is not installed on this machine. It loads with three jobs and the expected timeouts and `needs` values. Then we ran the breakdown on a scratch copy of the file, with the output trimmed to the lines that matter:

```
$ minici breakdown --path ./scratch-copy --format markdown
**Summary:** `1` workflow(s) • `4` expanded matrix job(s) • **`$34.64/mo`** gross compute ...
| `build.yml` | `test` | `1x ubuntu-24.04` | `4.0m` | `$0.0060/m` | `$0.024` | **`$10.39/mo`** |
| `build.yml` | `build [ubuntu-22.04-arm]` | `1x ubuntu-22.04-arm` | `5.0m` | `$0.0050/m` | `$0.025` | **`$10.83/mo`** |
| `build.yml` | `build [ubuntu-24.04-arm]` | `1x ubuntu-24.04-arm` | `5.0m` | `$0.0050/m` | `$0.025` | **`$10.82/mo`** |
| `build.yml` | `sync` | `1x ubuntu-24.04` | `1.0m` | `$0.0060/m` | `$0.006` | **`$2.60/mo`** |
```

The model recognized the concurrency expression, the timeouts, and the retention setting. It did not read the job-level `if:` lines, so `build` and `sync` are priced at 433 runs a month, the same as the pull request jobs. The tag-only and manual-only jobs are overcounted by that amount. The pattern works; the model's cadence logic does not follow `if:` yet.

## How to check your own repo

Run the breakdown from the repo root, then read the Pipeline Hygiene line for workflows without `cancel-in-progress`, and the Hung-Job Guardrail line for jobs without `timeout-minutes`. If both counts match what you expect, the settings took effect in the file the model reads. If you add a gate with `if:`, expect the model to still price that job at pull request frequency until the cadence logic changes.

## Questions people ask

### Is a concurrency group safe for release builds?

Yes, if you cancel only on pull requests. The example uses `cancel-in-progress: ${{ github.event_name == 'pull_request' }}`, so a tag build is never cancelled by a later push. Check your own release jobs before you copy the setting.

### Why keep a manual job at all?

Because some checks cost real money and a person should decide when to run them. The live telemetry sync in `public-validation.yml` is off by default for that reason, and it still runs on demand.

### Does pinning actions save money?

No. Pinning protects you from a changed action, not from a large bill. Keep it for the supply-chain reason and budget minutes separately.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- /blog/ci-cost-anti-patterns-we-found-in-our-own-workflows/ lists what we still need to fix in the same eight files.
- /blog/cut-github-actions-compute-waste-with-surgical-shrink/ explains how the shrink plan adds the missing timeouts and concurrency groups.
