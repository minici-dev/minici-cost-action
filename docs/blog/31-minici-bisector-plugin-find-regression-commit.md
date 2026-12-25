# bisector Plugin: Find the Commit That Broke Main

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-bisector-plugin-find-regression-commit/`
> - **Meta Title:** `bisector plugin: find the commit that broke main`
> - **Meta Description:** `MiniCI bisector plugin Beta (Pro) finds a regression commit by binary search, using about log2(N) test runs. Learn the modes and their limits.`
> - **Target Keywords:** `git bisect automation`, `find regression commit`, `merge queue bisect`, `binary search commit history`

---

**Quick answer:** The bisector plugin is a Beta (Pro) MiniCI add-on that finds the commit that broke a test. Given a known-good and a known-bad commit, it is built to run a binary search, so a range of 1,000 commits needs about 10 test runs. Only its commit-range mode is meant to run your test command. Its other modes either fold branches in memory to check conflicts, or simulate a queue from a list you type. Do not trust a culprit that came from a mode that did not run your tests.

## A merge queue, forty merges, one red build

Finding which of 40 merges broke main can take up to 40 full test runs. In an illustrative day, a merge queue landed 40 pull requests into main, and the build went red after the batch. Each of those runs waits in the same queue as everyone else's.

Binary search cuts that work. Test the middle commit. If it passes, the break is in the later half. If it fails, the break is in the earlier half or is that commit. Repeat on the half you kept. Each run removes half the remaining candidates.

## The idea, with numbers you can redo

Take 16 commits, numbered 1 to 16, where commit 11 is the first one that fails. Commits 1 to 10 pass.

1. Test commit 8. It passes, so the break is in 9 to 16.
2. Test commit 12. It fails, so the break is in 9 to 12.
3. Test commit 10. It passes, so the break is in 11 to 12.
4. Test commit 11. It fails, so 11 is the culprit.

Four runs found one commit out of 16. In general, a range of N commits needs about log2(N) runs, rounded up: 6 runs for 40 merges, 10 for 1,000.

The search assumes that once the test fails, it keeps failing. A flaky test breaks that assumption, and the search can then name the wrong commit.

## What the verb does

`minici bisector` forwards to the `minici-bisector` binary.

The binary has three modes.

- **Commit range (meant to run your tests).** With `--good`, `--bad`, and `--cmd`, it runs a binary search over the commits between them and runs your command at each probe.
- **Merge-queue fold (checks conflicts, guesses culprits).** With `--pr-branches`, or with branches it discovers, it folds each branch into the running base in memory, using `git merge-tree --write-tree`. A branch with a conflict is evicted before CI. Without `--culprits`, the tool decides which branches fail, so check its result.
- **Simulated (your list is the answer).** With `--culprits` or `--conflict-pairs`, nothing runs. The plugin models a queue around the list you typed.

## Run it

These commands come from the help text.

```
minici bisector bisect --repo . --good v1.4.0 --bad HEAD --cmd "cargo test --locked"
minici bisector merge-tree-check --repo . --base-branch main --branches pr-101,pr-102,pr-103
```

The first is meant to run the commit-range search. In my check on a scratch repository, a command that always fails still produced PASS (see below). The second folds three branches and reports conflicts. A flaky command gives a wrong culprit with full confidence.

## How to read the output

The report has three phases: an in-memory merge check, the search, and a cost receipt. Two lines need a close look:

- `Real git merge-tree --write-tree`: in my check this field read `SIM`, so treat a fold marked SIM as a simulation.
- `Execution Latency`: in my check a command that always fails still reported PASS, with a latency of 30 microseconds. That is too fast for a test run. Confirm the report shows your command ran.

## Pitfalls

- **The log2 count covers search probes only.** Phase 1, the `git merge-tree` step, runs before the search and is not part of the probe count.
- **Auto-discovery picks branches.** In my check, the tool folded one branch into its queue without any branch flag. `--real-only` makes it skip when fewer than two merge-queue branches exist. Read the report to see which branch it picked.

## When not to use it

- The plugin is in the Beta (Pro) tier. Expect flags and output to change.
- Do not use simulated mode to prove anything about your code.
- Do not use merge-queue culprits as a merge gate until you have checked them.

## Questions people ask

### What is a merge-tree?

`git merge-tree --write-tree` merges two commits and writes the result as a tree object, without touching your working folder.

### Why does a bisect need only about log2(N) runs?

Each run halves the candidates. Two runs leave a quarter, three leave an eighth. Since 2 to the power of 10 is 1,024, ten runs cover 1,000 commits.

### Can I run it on every merge?

Run it after a red build, on the range between the last green and the first red commit. Running it on every merge spends CI time on searches you may not need.

## Where to go next

- The public CLI repo: https://github.com/minici-dev/minici-cost-action
- /blog/minici-flaky-plugin-flaky-test-detection/ covers the flaky tests that can mislead a bisect.
- /blog/minici-tia-plugin-test-impact-analysis/ covers choosing which tests run on each change.
