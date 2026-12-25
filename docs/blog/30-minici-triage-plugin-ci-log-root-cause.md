# triage Plugin: Sort a Failed CI Log Into a Root Cause

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-triage-plugin-ci-log-root-cause/`
> - **Meta Title:** `triage plugin: root cause of a failed CI log`
> - **Meta Description:** `MiniCI triage plugin Beta (Community) sorts a failed CI log into a category, a recommended action, and a retry policy. Tested on a sample log, with one miss.`
> - **Target Keywords:** `CI log root cause analysis`, `classify CI failures`, `should I retry a failed CI job`, `CI failure triage tool`

---

**Quick answer:** The triage plugin is a Beta (Community) MiniCI add-on that reads a failed CI log and assigns one of four categories: real code bug, transient flake, infrastructure runner issue, or configuration drift. It also reports a recommended action, a retry policy, and the first error line it found. Run `minici triage analyze --log ci-failure.log`. Treat the category as a first guess, because on my test log it chose the wrong one.

## A forty-minute queue and a log nobody reads

On-call engineers often rerun a red build because reading its log takes too long. The log runs to thousands of lines of compiler progress and download bars, and somewhere in the middle is the one error line that matters. Reading the whole log takes longer than a rerun, so the engineer reruns. The rerun fails the same way, and the team has spent two queue slots learning nothing.

Triage tools answer the first question on-call engineers ask: is this worth a retry, or does someone need to fix something? A good answer saves the rerun and points at the line that matters.

## What the verb does

`minici triage analyze` strips ANSI color codes and spinner noise, keeps the window around the failure, and classifies the result. The plugin's help names four categories: `REAL_CODE_BUG`, `TRANSIENT_FLAKE`, `INFRA_RUNNER_ISSUE`, and `CONFIG_ENV_DRIFT`. The output also includes a recommended action, a retry policy, a confidence score, and an estimate of what wasted re-runs cost on a named runner. The cost estimate defaults to `ubuntu-latest-8-core`.

The plugin's other subcommands are `compress`, which prints the reduced log under a one-line size summary, plus `mcp` and `self-update`. `analyze` accepts `--json` for a schema-locked result, `--markdown` for a pull request comment, and `--diff` to correlate the failure with a patch.

## Run it

This post uses a 15-line synthetic CI log. It contains an OpenSSL build error and a line saying the runner image needs `libssl-dev`. The commands and output below come from that synthetic log.

```
minici triage analyze --log ci-failure.log
```

Trimmed output, with the box borders removed:

```
Verdict / Category : REAL_CODE_BUG (93% confidence, DO_NOT_RETRY)
Log Compression    : 15 lines -> 4 lines (77.1% noise stripped)
Failing Location   : .github/workflows/ci.yml:1 (diff_correlated: false)
Root Error         : error[E0000]: failed to run custom build command for `openssl-sys v0.9.103`
Recommended Action : BLOCK_MERGE_AND_FIX_CODE
FinOps Impact      : $98.56/mo wasted re-run spend prevented (github, ubuntu-latest-8-core)
```

The category is the problem in this run. The log's own text points at a missing system package on the runner, which is an environment problem, and I would have called it `CONFIG_ENV_DRIFT` or `INFRA_RUNNER_ISSUE`. The tool called it `REAL_CODE_BUG`. Its compressed summary also dropped the `libssl-dev` line, so the summary alone would not have shown the fix.

To see the compressed log by itself:

```
minici triage compress --log ci-failure.log
```

The output reports `896 B -> 205 B (77.1% reduction)`, then the four lines it kept: the step header, the error line, and the two lines that close the build step.

## How to read the output

- **Category.** One of the four labels. `REAL_CODE_BUG` means the code or tests fail on their own. `TRANSIENT_FLAKE` means a retry may pass. `INFRA_RUNNER_ISSUE` points at the machine. `CONFIG_ENV_DRIFT` points at workflow or environment settings.
- **Recommended action and retry policy.** These follow from the category. `DO_NOT_RETRY` says a rerun will not help, according to the tool.
- **Confidence.** Shown as a percent in the table and as a number from 0 to 1 in JSON.
- **Failing location.** Read it together with `diff_correlated`. When that field is false, the file and line were not tied to your diff. My sample named no workflow file, yet the tool still reported one.
- **FinOps line.** An estimate of re-run spend on the runner named in the output. The dollar figure is a fixed estimate and cannot rank failures.

## When not to use it

- The plugin is in the Beta (Community) tier.
- The category is a heuristic. The sample above is a case where it chose the wrong one. When the log contains an environment hint, read the raw log before you act.
- Compression can drop the line that matters. On my sample it kept four of 15 lines, and it dropped the hint line that named the fix.
- The location is not a diagnosis. When the log names no file, the tool still returns one.
- I did not set up a local model for this post, and I did not check network calls. The zero-egress post covers the local model path.

## Questions people ask

### Can triage replace reading the log?

No. Use the category to decide between a retry and a fix, then read the root error line and the lines around it. My sample shows why: the category needed a person to correct it.

### What do the four categories mean?

`REAL_CODE_BUG` means the code or tests fail on their own, so fix the change. `TRANSIENT_FLAKE` means the failure may not repeat, so one retry is a reasonable first step. `INFRA_RUNNER_ISSUE` means the machine or its network is at fault. `CONFIG_ENV_DRIFT` means the workflow or environment no longer matches what the job expects.

### Does it send my logs anywhere?

I do not know, and I did not test it. I ran `analyze` with an empty environment and no config file, and it returned a verdict. I did not check network traffic, so do not use this post as a data-handling answer. For the local model setup, read the zero-egress post.

## Where to go next

- The public CLI repo: https://github.com/minici-dev/minici-cost-action
- /blog/zero-egress-ci-log-triage-local-ollama/ covers the local model setup for log triage.
- /blog/minici-flaky-plugin-flaky-test-detection/ covers failures that come and go on the same code.
