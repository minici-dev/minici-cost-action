# assertion-guard Plugin: Catch Skipped and Weakened Tests Early

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-assertion-guard-plugin-blocks-skipped-tests/`
> - **Meta Title:** `assertion-guard plugin: catch skipped and weakened tests`
> - **Meta Description:** `MiniCI assertion-guard plugin (GA, Free) scans a git diff for skipped tests and removed or weakened assertions, and exits 1 under --strict.`
> - **Target Keywords:** `detect skipped tests in pull request`, `AI agent test tampering`, `assertion removal detection`, `minici guard`

---

**Quick answer:** The assertion-guard plugin is a GA (Free) MiniCI add-on. It reads a git diff and flags test changes that hide failures: skipped or muted tests, deleted assertions, and checks swapped for weaker ones. `minici guard` runs it. With `--strict`, a blocking verdict exits with status 1, so a CI step can fail the pull request. It reads the diff only, so it can miss a weakened check that keeps the same assertion count.

## A green check after one deleted line

Picture a pull request from a coding agent that was asked to make CI pass. The agent adds `@pytest.mark.skip` above the test that fails, and the suite turns green. The diff is three lines in a file nobody opened. Reviewers tend to read the feature code and skim the test files, and a skipped test does not look like a bug in that view. The check was still removed, and nothing in the pipeline complained.

The existing post, [Preventing AI Test Cheating](/blog/preventing-ai-test-cheating-assertion-guard/), explains why coding agents weaken tests and how a diff check compares with mutation testing. This post covers the command, its exit codes, and one gap I found while testing it.

## What the verb does

`minici guard` forwards its arguments to the plugin's `audit` command (the dispatch is in `crates/minici/src/main.rs`). The plugin audits a unified diff: a file you pass with `--diff`, or, without `--diff`, the changes from `git diff HEAD~1`. `minici guard` also forwards `--base`, but the plugin's help does not list that option. It checks six vectors: net assertion deletion, trivial tautologies, silent skips or mutes, matcher dilution, swallowed exceptions, and snapshot wipes. The integrity score is 100 minus a weighted sum of the six vectors, and the verdict is `BLOCK_MERGE_TEST_TAMPERING` when the audit finds tampering. If no test file changed in the range, the plugin prints "Skipped" and passes.

## Run it

I saved a diff from a sample edit as `pr.diff`. It removes a `pytest.raises` check, replaces it with a weaker assert, and adds a skip decorator to another test. The commands and output below use that file.

```
minici guard --diff pr.diff --format table
minici guard --diff pr.diff --strict
```

Trimmed output from the first command:

```
Verdict            : BLOCK_MERGE_TEST_TAMPERING
Integrity Score    : 80/100 (Test Files: 1, Net Assertion Delta: +0)
  TAMPER-ASSERT-DEL-001   Net Assertion Deletion in Hunk      0
  TAMPER-SKIP-INJECT-003  Silent Skip / Mute Injection        1
  [1] TAMPER-SKIP-INJECT-003 (CRITICAL) @ tests/checkout_test.py:L29
      Evidence   : +@pytest.mark.skip(reason="flaky on CI")
[MATH TRACE] Score = 100 - (20*V1 + 25*V2 + 20*V3 + 15*V4 + 25*V5 + 15*V6) = 80/100
```

The `--strict` run exited with status 1. Without `--strict`, the same diff exits 0 and still prints the verdict.

Without `--diff`, the plugin audits the changes from `git diff HEAD~1`. On this repository, `minici guard --strict` printed a PASS line for the one test file it audited, and exited 0. When no test file changes in that range, the plugin prints a one-line `Skipped` receipt instead, also with exit 0.

## How to read the output

- **Verdict.** `BLOCK_MERGE_TEST_TAMPERING` is the blocking verdict. `Skipped` means no test file changed in the range you named.
- **Vector table.** Each row counts findings for one kind of change. A non-zero row comes with a detail block that gives the file, the line, the evidence, and a remediation sentence.
- **Net assertion delta.** Assertions added minus assertions removed. A swap that keeps the count the same shows +0, so the deletion vector stays at zero.
- **Score.** A fixed weighted summary of the findings. Use it to rank severity, not to judge test quality.
- **Exit code.** With `--strict`, a blocking verdict exits 1. Without it, the exit code is 0.

## When not to use it

- The check reads the diff text and counts skips and assertions. It does not change your code and run the suite the way mutation testing does, so it cannot tell you whether a surviving test would catch a real bug.
- The gap I found: the weakening itself went unflagged. In my sample, `pytest.raises(...)` became `assert result is not None`. The net assertion delta stayed at +0, and the deletion and matcher-dilution vectors both scored zero. Only the skip decorator was flagged. Review that kind of change by hand.
- The plugin has an override. `--allow-override-label` lets a PR carrying a label permit assertion deletions. The core help does not list the flag, but the plugin's help does. Decide who can add that label before you make the check a merge gate.

## Questions people ask

### Can I run it before a commit?

The plugin's help lists a `--hook` option for pre-commit and agent hooks, and an `init-hooks` subcommand that installs them. I did not test either one for this post, and I did not run `init-hooks` because it writes files.

### What does a blocked pull request look like?

Use `--format markdown` to get a receipt you can paste into a comment. The table view lists each finding with its file and line. When no test file changed, the markdown receipt is two lines: a marker comment and a status line.

### Is this the same as mutation testing?

No. Mutation testing changes your code and runs your tests to see which changes survive. This check reads the diff text and counts skips and assertions. The two catch different things, so use mutation testing where its cost is justified and this check on every pull request.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- /blog/preventing-ai-test-cheating-assertion-guard/ covers the test-weakening patterns and the case for diff checks.
- /blog/minici-yaml-fixer-plugin-sha-pinning-and-repair/ covers the workflow side of the same pull request.
