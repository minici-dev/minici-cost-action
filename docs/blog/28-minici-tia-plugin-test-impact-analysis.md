# tia Plugin: Run Only the Tests a Change Can Reach

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-tia-plugin-test-impact-analysis/`
> - **Meta Title:** `tia plugin: run only the tests a change reaches`
> - **Meta Description:** `MiniCI tia plugin Beta (Enterprise) maps changed files to the tests that can reach them and runs only that set. Check the base ref first.`
> - **Target Keywords:** `test impact analysis`, `run only affected tests`, `CI test selection`, `pytest test selection`

---

**Quick answer:** The tia plugin is a Beta (Enterprise) MiniCI add-on for test impact analysis. It maps a list of changed files to the test files that can reach them, then `minici tia run` executes only that set. One trap: if the base ref cannot be resolved, `run` skips the tests and exits 0, so check the base ref before you make it a merge gate.

## A forty-minute suite for a one-module change

A Python suite that takes forty minutes runs in full on every pull request, though most pull requests change one module. Most of those tests cannot be affected by the change.

Test impact analysis asks which tests can reach the changed code and runs only those. The hard part is being wrong in the safe direction. A test the change breaks, which the selection skipped, lets a red change merge.

## What the verb does

`minici tia` forwards to the `minici-tia` binary, which takes eight commands: `select`, `run`, `trace-command`, `comment`, `mcp`, `doctor`, `init-hooks`, and `self-update`.

The help text calls these tiers: static analysis, runtime data from pytest-testmon or a Python audit hook, and an eBPF trace with the fail-open guard. The `run` subcommand resolves the changed files from `--diff-files` or from `git diff --name-only <base>`, selects tests, and runs the command you give after `--` with the selected test paths appended.

## Run it

These come from the help text.

```
minici tia select --repo . --base origin/main
minici tia run --repo . --base origin/main -- pytest
minici tia trace-command --framework pytest
```

I ran one check that matters more than the rest. In a local shallow clone, where `origin/main` does not exist, I ran the plugin with a harmless `echo` as the test command:

```
minici-tia run --repo . --base origin/main -- echo RAN_TESTS
minici-tia: Skipped (0 changed files in git diff)
exit=0
```

Nothing ran, and the exit code was 0. The same thing happened with a made-up base name in the main checkout, for both `run` and `select`.

## How to read the output

- **`Skipped (0 changed files in git diff)`.** No changed files were resolved. From `run`, this means no tests ran and the job is green. Treat it as a failure to investigate, not a pass.
- **`0 tests impacted (docs-only change)`.** The selection came back empty, and `run` exits without running anything. The message says docs-only, but the same output appears for any empty selection.
- **The `Exact Command` line.** It lists the paths `run` will append to your command. Read it to check the selection before you trust it.
- **Fail-open reason.** The summary names the global trigger or unmapped file that made the plugin select every test.

## Pitfalls

- **An unresolved base skips the run.** When the base ref cannot be resolved, `run` prints `Skipped` and exits 0 without running tests. Shallow CI clones often lack the base branch, so this is a likely way to get green builds with no tests.
- **Deleted files fail open.** In my check, `select` on a deleted file reported that the fail-open guard had triggered, so no test was skipped. That is the safe direction.

## When not to use it

- The plugin is in the Beta (Enterprise) tier. Expect flags and output to change.
- I did not measure how often selection misses a test that a full run catches. Measure that on your own repository before you make `run` a merge gate.
- The runtime tiers need inputs you produce: a pytest-testmon data file, a Python audit trace, or an eBPF trace.

## Questions people ask

### Is it safe to skip tests with this plugin?

Not without measurement. Run the full suite on a schedule, compare its failures with the selected run for a few weeks, and only then make the selected run a merge gate. In the job, fail the build when the output contains `Skipped`, so a bad base ref cannot pass silently.

### Which test frameworks does it support?

`trace-command` generates commands for pytest, vitest, jest, go, cargo, audithook, and ebpf. Verify your framework on a test branch first.

### Does it need root?

The doctor report checks for root or CAP_BPF, which the eBPF tier needs. Run `minici-tia doctor` on your runner and read which tiers it reports as active.

## Where to go next

- The public CLI repo: https://github.com/minici-dev/minici-cost-action
- /blog/minici-flaky-plugin-flaky-test-detection/ covers tests that fail for no good reason.
- /blog/minici-bisector-plugin-find-regression-commit/ covers finding the commit that broke a merge queue.
