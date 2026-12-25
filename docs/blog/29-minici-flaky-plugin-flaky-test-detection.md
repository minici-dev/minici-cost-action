# flaky Plugin: Find Flaky Tests and Check What Is Real

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-flaky-plugin-flaky-test-detection/`
> - **Meta Title:** `flaky plugin: find flaky tests and check reports`
> - **Meta Description:** `MiniCI flaky plugin Beta (Pro) flags flaky-test patterns in CI reports and test code. Its run retry turns a flake into a pass, so read its output.`
> - **Target Keywords:** `flaky test detection`, `find flaky tests CI`, `quarantine flaky tests`, `flaky tests CI cost`

---

**Quick answer:** The flaky plugin is a Beta (Pro) MiniCI add-on for finding flaky tests. Its audit reads JUnit rerun markers, scans test code for patterns that cause flakes, and parses a kernel trace you supply. The audit's default includes a retry tier. Its `run` subcommand executes a command, retries it, and reports a pass when a retry passes. Read its reports as leads to check, not as proof.

## A red main branch and a rerun button

Flaky tests make red builds meaningless. In an illustrative team of 40 engineers, the main branch fails about one run in ten. Engineers press rerun until the build turns green, and each rerun uses the full matrix of runners. The flaky test stays in the suite, because each rerun hides it. The reruns add up on the invoice.

A flaky test passes and fails on identical code. The usual causes are shared state between tests, timing assumptions, unseeded randomness, and test order. The fix belongs in the test or its setup. A plugin can help you find the test, but it cannot make the test deterministic.

## What the verb does

`minici flaky` forwards its arguments to the `minici-flaky` binary. The core help lists `audit`, `heal`, `ebpf`, `mock-bleed`, `shards`, `dag`, and `comment`. The plugin's usage text also lists `run`, `doctor`, and `init-hooks`.

The most important split is this: `run` executes your tests, and so do the retry tiers in `audit` and `heal`. Scans read files. heal, init-hooks, and self-update do more.

- **Tier 1, JUnit markers.** `audit` scans JUnit XML for `<flakyFailure` and `<rerunFailure` elements. Your test runner writes those, so the plugin reads a report and does not rerun anything.
- **Tier 3, code patterns.** The scan flags shapes that often cause flakes. Examples: `vi.mock()` without `importOriginal`, `vi.spyOn()` with no restore in `afterEach`, `vi.useFakeTimers()` with no `useRealTimers()`, Python `random` calls with no seed, fixed `time.sleep` waits, Playwright fixed waits and `networkidle`, and naive `datetime.now()`.
- **Tier 4, trace file.** The `ebpf` subcommand parses a bpftrace file you produce, through `--trace-file`. It does not attach probes.
- **Shards and DAG.** `shards` models duration skew between CI shards with a simulated shard count and a 30% gate. `dag` looks for `needs:` links that may be false dependencies.

The `--fix` option writes auto-heal patches and a quarantine manifest under `.minici/`.

The `run` subcommand is the one that executes your command. It sets `PYTHONHASHSEED=42`, `TZ=UTC`, `LC_ALL=C.UTF-8`, and `SOURCE_DATE_EPOCH=1700000000`. The `--retries <N>` flag sets the retry count. If an attempt passes, it prints "HEALED on retry" and exits 0.

## Run it

These commands come from the help text and the plugin's usage.

```
minici flaky audit --path . --tier all --format markdown --report flaky-report.md
minici flaky run -- pytest
minici-flaky doctor
```

`audit` reads files. With `--tier 1` or `--tier 3`, it wrote no new files in my check. `run` executes `pytest` under the fixed environment above. `doctor` reports which tiers the host can use, including root or CAP_BPF for the live eBPF tier.

## How to read the output

- **Tier status column.** Read the findings and their file paths instead.
- **DAG critical-path minutes.** On a project with no CI workflow file, the tool still printed 6.65 minutes for the current path and 6.32 for the optimized path. These figures are not measured from your workflow. Do not quote them as results.
- **The `HEALED on retry` line.** It means one attempt failed and a later one passed. Keep that line in the log. It is the evidence that a flake exists.
- **Quarantine manifest and patch.** Review both before you act on them. The manifest lists tests the tool wants to quarantine, and the patch contains suggestions, not applied edits.

## When not to use it

- The plugin is in the Beta (Pro) tier. Expect flags and output to change.
- Retries hide flakes. `run` exits 0 when a retry passes, so a flaky suite can stay green for months. Track the `HEALED` count over time.
- Static patterns are heuristics. A hit marks a shape worth reading, not a proven flake.
- The eBPF tier needs a trace file you produce, and live capture needs root or CAP_BPF. Check `doctor` on your runner before you plan around it.
- The help says `--path` accepts a public GitHub URL. I did not check what the audit does with a URL.
- This post has no detection rates or accuracy figures.

## Questions people ask

### What makes a test flaky?

A flaky test passes and fails on identical code. The usual causes are shared state between tests, timing assumptions, unseeded randomness, and test order. The fix goes in the test or its setup.

### Does the audit change my test files?

Not with `--tier 1` or `--tier 3`, as far as my check showed. With `--fix`, the plugin writes auto-heal patches and a quarantine manifest under `.minici/`. Read the patch before you apply any part of it.

### Will running the retry make my CI greener?

Yes, and that is the risk. A retry that passes turns a red job into a green one with exit code 0. Use `run` to find which tests need repair, keep its HEALED lines in the log, and fix the test instead of relying on the retry.

## Where to go next

- The public CLI repo: https://github.com/minici-dev/minici-cost-action
- /blog/minici-tia-plugin-test-impact-analysis/ covers choosing which tests run on each change.
- /blog/minici-assertion-guard-plugin-blocks-skipped-tests/ covers tests that were skipped or weakened, by a person or an agent.
