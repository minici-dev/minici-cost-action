# MiniCI ask: Asking CI Cost Questions in Plain Language

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-ask-plain-language-ci-cost-questions/`
> - **Meta Title:** `MiniCI ask: plain-language CI cost questions`
> - **Meta Description:** `Ask MiniCI a CI cost question in plain English. Local routing, answers from your repo's cost model, and when anything leaves your machine.`
> - **Target Keywords:** `CI cost questions`, `GitHub Actions cost question`, `CI FinOps command line`, `minici ask`

---

**Quick answer:** `minici ask` takes a plain-English question about your CI spend, matches it to one of ten fixed cost intents, and answers from your repository's workflow files with the same analysis `minici breakdown` uses. For a local path with no optional endpoint set, the code paths we checked make no network requests. For a GitHub URL or slug, it first fetches the workflow files through the GitHub API.

## The question that needs an afternoon

Illustrative scenario: in a planning meeting, someone asks why the CI line grew last month. The engineer on call has a dashboard, a stack of workflow files and a deadline. The question is simple, but answering it means reading every workflow, multiplying runs by minutes and comparing runners. Most people give up and say "we'll look into it."

`ask` is a shortcut for that first pass. You type the question, and it returns a number from the local analysis, plus the command that shows the detail behind it.

## What ask does

The help text says `ask` answers a CI/CD cost question in plain language, using live cost math, and that routing is local and deterministic unless an endpoint variable is set. In practice there are three steps.

1. **Routing.** Keyword rules match the question to one of ten intents. For example, "which job is the most expensive" routes to `step_and_job_cost_driver`, questions about ARM64 or spot runners route to `runner_migration_roi`, and questions about tokens or permissions route to `permissions_security_audit`. A question that matches no keyword falls back to `breakdown_overview`.
2. **Optional classifier.** If you configure a local classifier endpoint, it chooses the intent instead. The endpoint must be a loopback address (127.0.0.1, localhost or ::1), and other hosts are ignored. The local file form is also accepted, and https loopback addresses are rejected. The help text names the variable.
3. **Answer.** The chosen intent runs the matching analysis, which is breakdown, the migrate receipt or the permissions audit, and prints the answer with a suggested next command.

## Run it

```bash
minici ask --help
minici ask "Which job is the top cost driver?" --path .
minici ask "Would ARM64 runners save money?" --path .
```

On the MiniCI repository, the first question returns this, trimmed only at the edges:

```
MINICI CONVERSATIONAL FINOPS RECEIPT (`step_and_job_cost_driver` • 95% conf)
  Q: Which job is the top cost driver?
  A: The primary cost driver in this repository is `build-matrix [macos-15-intel]` running on `macos-15-intel` at `$322.15/mo` (`12.0m/run`, `34.0%` of total spend).
     • Top Job Breakdown: `build-matrix [macos-15-intel]` costs `$322.15/mo` across `433` monthly runs (12.0m billed/run)
     • Primary Optimization Phase: `dependency_install` (~6h effort reclaims ~$142.26/mo)
  ▶ Next Action: `minici breakdown --path . --all`
```

The ARM64 question returns this:

```
MINICI CONVERSATIONAL FINOPS RECEIPT (`runner_migration_roi` • 93% conf)
  Q: Would ARM64 runners save money?
  A: Migrating eligible jobs to `github-arm64` modifies `8` workflow file(s) (`9` safe edits) and changes compute from `$948.27/mo` -> `$938.31/mo` (`-9.96/mo`).
     • ARM64 2-core potential savings: $19.05/mo
     • 6-Gate Safety Check
  ▶ Next Action: `minici migrate --path . --to github-arm64 --apply`
```

The second answer suggests a command with `--apply`. `ask` does not run it, and the runs above did not change the repository.

## How to read the output

- **The intent in the header** tells you which rule answered. Check it first, because a question you phrased oddly can land on the wrong intent.
- **The confidence** is a fixed value per keyword rule, for example 95% for cost-driver questions and 93% for runner questions. It shows which rule fired, not how sure the answer is.
- **The `A:` line** comes from the same analysis as `breakdown`, so the dollar figures match that command on the same path.
- **Next Action** is the command to run to see the numbers behind the answer.

## When not to use it

- **Unmatched questions.** A question with no keyword gets the overview. In a test with "How are we doing this quarter?", the header read `breakdown_overview` at 89%.
- **GitHub URLs and slugs.** A remote target is read through the GitHub API into a local cache, and the tool requests the repository and its workflow files. The question is not part of those requests. For a private repository, the tool needs a GitHub token it can find.
- **Not a billing reconciliation.** The answers come from the model and the workflow files, not from an invoice. For reconciliation, use `minici breakdown --billing-csv` with an export, as its help describes.

## Questions people ask

### Does ask send my question to a model or to MiniCI?

Not for a local path with no endpoint set. With a loopback endpoint set, the question is sent to that endpoint, and any API key in the TYPESAFE_API_KEY variable is sent as a bearer token. Routing is keyword rules, and the numbers come from the local analysis. A local classifier can choose the intent, but only at a loopback address. For a GitHub slug, the requests go to GitHub for the repository and its workflow files, and the question is not part of them.

### What does the confidence number mean?

For keyword routing, it is fixed per rule: 95% for cost-driver questions, 93% for runner questions and 89% for the overview fallback. Use it to see which rule fired, then run the Next Action command to check the numbers.

### Can I ask the same question from a pull request?

Yes. The CLI source sends `@minici` mentions in pull request comments through the same answer function, so the wording and the intents are the same (`crates/minici/src/main.rs`). Each answer still depends on the repository state that comment sees.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Inside minici ask: the interactive CI FinOps reasoning engine](/blog/minici-ask-interactive-ci-finops-reasoning-engine.html)
- [MiniCI catalog: inspect and override the pricing rates](/blog/minici-catalog-pricing-data-inspect-and-override/)
