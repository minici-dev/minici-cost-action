# yaml-fixer Plugin: Pin Action SHAs and Repair Workflow YAML

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-yaml-fixer-plugin-sha-pinning-and-repair/`
> - **Meta Title:** `yaml-fixer plugin: pin action SHAs and repair YAML`
> - **Meta Description:** `MiniCI yaml-fixer plugin (GA, Free) pins GitHub Action tags to commit SHAs and writes workflow repairs as a patch you review.`
> - **Target Keywords:** `pin GitHub Actions to commit SHA`, `GitHub Actions workflow linter`, `minici shrink with-fixer`, `GitHub Actions supply chain security`

---

**Quick answer:** The yaml-fixer plugin is a GA (Free) MiniCI add-on. It checks GitHub Actions workflow files against 100 rules (50 cost, 50 security). It pins the actions in its built-in table to full commit SHAs and reports any action outside that table. Reach it through `minici shrink --with-fixer`, or run `minici-yaml-fixer` directly. Nothing in your repo changes unless you pass a write flag.

## A tag that moved under a green build

A workflow that passed review in March can change without anyone touching the YAML. It calls `uses: actions/upload-artifact@v4`, and a tag is only a pointer that the action's owner can move. Someone pushes a new commit under that tag, the next run executes it, and the diff in your repo never shows the change. A commit SHA does not move. Pinning to one is the standard fix, and for each action it is a one-line edit.

The same file usually has cost problems too. A pull request workflow with no `concurrency` block lets every superseded push run to the end, and a job with no `timeout-minutes` waits six hours by default when a runner hangs. Each fix is small, but together they are tedious, so they tend to wait.

## What the verb does

`minici shrink --with-fixer` runs the workflow optimizer, then calls `minici-yaml-fixer`. The shrink help describes the flag as "Also pin actions to commit SHAs, via the minici-yaml-fixer tool." The same flag also turns on `--security`, which the help describes as injecting least-privilege `GITHUB_TOKEN` permissions. The code sets both options together in `crates/minici/src/main.rs`.

The fixer is a separate binary that MiniCI does not download. `minici plugin install yaml-fixer` only checks for it. The binary also runs on its own: `audit` reports, `fix` writes patched YAML and a unified diff to an output directory, and `rules` prints the catalog.

Pinning is table-driven. The fixer maps about 74 actions to a commit SHA and a release label in a static table, `VERIFIED_ACTION_SHAS` in the fixer's source. It does not look anything up online. I searched its source for HTTP and shell-out calls and found none outside a test name. An action missing from the table is reported as an unpinned tag and left as it is.

## Run it

Check that MiniCI can see the fixer:

```
minici plugin list
minici plugin install yaml-fixer
```

When the binary is found, the install command says it is already installed. When it is not found, the command prints an error and exits with status 1. Either way it downloads nothing.

Audit one workflow. The audit only reads the file:

```
minici-yaml-fixer audit --workflow .github/workflows/ci.yml
```

Trimmed output from this repository's `ci.yml`, with the remaining findings omitted:

```
MiniCI YAML Audit: 4 Triggered Rule(s) (4 total findings across 1 workflow(s) • 100 rules active)
[HIGH] FINOPS-CONCURRENCY-001   (  1x across  1 wf • Est. Savings: -$27.65/mo) -> Missing concurrency cancel-in-progress: true on PR-triggered workflow (zombie superseded PR runs run to completion)
  Fix      : Inject top-level concurrency: { group: ${{ github.workflow }}-${{ github.ref }}, cancel-in-progress: true }
  Locations: ci.yml:1
[HIGH] FINOPS-MATRIX-OS-009     (  1x across  1 wf • Est. Savings: -$576.00/mo) -> Premature Multi-OS PR matrix executes 10x-cost macOS / 2x-cost Windows runners on every draft PR commit
  Fix      : Run Linux fast-path on `pull_request` and gate full macOS/Windows OS cross-matrix to `push: main` / `release`
  Locations: ci.yml:19
```

The savings figures use the tool's default of 600 runs a month. Pass `--runs-per-month` with your own number before you quote one.

Dry-run the optimizer with the fixer step. Without `--apply`, it writes nothing:

```
minici shrink --path . --with-fixer
```

Trimmed output from this repository:

```
MINICI SURGICAL WORKFLOW SHRINK RECEIPT (7 file(s), 25 edit(s) • DRY-RUN)
  Monthly Compute : $948.27/mo -> $859.07/mo (-89.20/mo • -9.4%)
  Billed Mins/Run : 104.0m -> 92.0m (-12.0m/run)
  Artifact Storage: $94.72/mo -> $18.95/mo (-75.77/mo)
  Timeout Guard   : 6 -> 0 job(s) missing timeout-minutes
```

To read the fixer's changes as a patch, run `fix` into a directory you choose:

```
minici-yaml-fixer fix --workflow .github/workflows/ci.yml --output-dir yaml-review
```

The command prints how many fixes it applied and where the patch is, `yaml-review/workflow-fixes.patch`. My sample already pinned its actions, so I tested pinning on a scratch copy with `actions/checkout@v4`, `actions/cache@v4`, and `some-org/unknown-action@v1`. The patch pinned the first two to table SHAs and left the third at `@v1` as a finding. The original file was unchanged. These are the hunks from the sample run:

```
+concurrency:
+  group: ${{ github.workflow }}-${{ github.ref }}
+  cancel-in-progress: true
...
   verify-action:
     needs: test-suite
-    runs-on: ubuntu-latest
+    runs-on: ubuntu-24.04-arm
+    timeout-minutes: 30
```

## How to read the output

- **Rule IDs.** Each finding carries an ID such as `FINOPS-CONCURRENCY-001`. `minici-yaml-fixer rules` prints all 100 with their priority and auto-fix status.
- **Savings column.** It is an estimate. Use it to rank findings, not to forecast a bill.
- **The MINICI-SEC-PINACT line.** Its presence means the fixer pass ran. It has no before and after text, so it does not say what changed. If the line is missing, the pass did not run, and the receipt does not warn you. I saw this when the fixer binary was not on the search path.
- **Runner changes.** The ARM64 rule proposes `runs-on: ubuntu-24.04-arm`. That is a platform change, so check that the job's tools and binaries run on ARM64 before you accept it.
- **Partial fixes.** For the macOS matrix finding, the patch added a comment and left the matrix alone. Read every hunk.

## When not to use it

- The fixer is a separate binary. Every runner that needs it must have it installed.
- This post covers the review path: `audit`, then `fix` into a directory you choose. It does not cover `shrink --apply`, or the fixer's `--in-place` flag. I did not run either one while writing this post.
- The table's SHAs are only as good as the table. I did not verify them against each action's release page, so check the ones you depend on.
- The auto-fixes can change runner types and job timing. Those decisions belong to the people who own the pipeline.

## Questions people ask

### Does minici-yaml-fixer change my workflow files on its own?

No. `audit` only reports, and `fix` writes patched YAML and a unified diff into an output directory that you choose. The overwrite flags, `--in-place` and `--apply`, are separate. Review the patch before you copy any hunk into the repo.

### Why does the audit show a dollar figure?

Each finding is multiplied by a runner rate and a monthly run count. The default run count is 600 a month, set by `--runs-per-month`. Replace it with your own number before you put the figure in a budget.

### Which actions does the fixer pin?
Only the actions in its built-in table. Anything else is reported as an unpinned tag and left as it is.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- /blog/cut-github-actions-compute-waste-with-surgical-shrink/ covers the cost side of the shrink verb.
- /blog/minici-assertion-guard-plugin-blocks-skipped-tests/ covers the test side of the same pull request.
