# MiniCI cloud-sync: Trend Ledger and PR Policy Gate

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-cloud-sync-trend-ledger-and-policy-gate/`
> - **Meta Title:** `minici cloud-sync: Trend Ledger and Policy Gate`
> - **Meta Description:** `What minici cloud-sync sends to the trend ledger, field by field, and how --enforce-policy decides whether a pull request fails CI.`
> - **Target Keywords:** `minici cloud-sync`, `CI cost trend ledger`, `CI cost policy gate`, `pull request cost delta`

---

**Quick answer:** `minici cloud-sync` sends twelve cost and repository fields for a repository to the MiniCI Cloud trend ledger, including the branch name and commit SHA. With `--compare-to` it adds the monthly cost change of the pull request. With `--enforce-policy` it exits 1 only when the server reports that the change exceeds the org threshold, and a failed upload passes silently.

## One matrix edit, three weeks later

Picture a pull request that changes one `runs-on` line and adds a platform to a matrix. The diff looks like two lines. The monthly bill arrives three weeks later, and by then several more pull requests have merged on top of it. This is an illustrative scenario, not a real customer.

A trend ledger answers what the bill cannot: which change moved the number. That only works if each run records its numbers when the change lands. This repository expands to 28 jobs across 8 workflows today.

## What cloud-sync sends

`cloud-sync` runs the local analysis on `--path` (default `.`), builds a payload, and posts it to `/v1/cloud/ingest` with your key. The logic lives in `crates/minici/src/main.rs`, lines 5088 to 5223. The help calls the data "anonymized run KPIs", which is misleading. The repository name, branch name, and commit SHA leave the machine as they are.

The payload has exactly these twelve fields (lines 5165 to 5179):

| Field | Where the value comes from |
| :--- | :--- |
| `repo` | GitHub slug from the remote, else GitLab or Bitbucket slug, else the folder name |
| `provider` | First detected provider, `github-actions` by default |
| `branch` | `git rev-parse --abbrev-ref HEAD`, or `main` if git fails |
| `commit_sha` | `git rev-parse HEAD`, empty if git fails |
| `expanded_jobs` | Total expanded matrix jobs |
| `billed_mins_per_run` | Billed minutes per run |
| `gross_monthly_usd` | Gross monthly compute cost |
| `net_billed_monthly_usd` | Net billed monthly compute cost |
| `dev_wait_monthly_usd` | Monthly developer wait cost |
| `cost_per_pr_usd` | Cost per merged pull request |
| `spend_anomaly_active` | The spend anomaly flag, true or false |
| `pr_delta_monthly_usd` | Monthly cost change against `--compare-to`, 0.00 without it |

No workflow YAML, source file, or HTML report is in the payload. The repo and branch fallbacks are at `crates/minici/src/main.rs` lines 1186 to 1217.

## Run it

Run this from the repository root:

```
minici breakdown --path . --format markdown
```

At the default of 433 runs a month, this repository reports these values, which match the fields above:

- 28 expanded matrix jobs (`expanded_jobs`)
- 104.0 billed minutes per run (`billed_mins_per_run`)
- $948.27 per month gross (`gross_monthly_usd`) and $936.43 net billed (`net_billed_monthly_usd`)
- $2139.02 per month developer wait (`dev_wait_monthly_usd`)
- $8.76 per merged pull request (`cost_per_pr_usd`)

The output does not show `spend_anomaly_active`.

The upload needs a saved key:

```
minici cloud-sync --path . --compare-to origin/main --enforce-policy
minici cloud-sync --path . --format json
```

`--compare-to` takes a git ref or a directory. Without it, `pr_delta_monthly_usd` is 0.00.

## How to read the output

I did not run the upload. These are the strings and exit codes the code produces.

| Output | Exit code | What it means |
| :--- | :---: | :--- |
| "Synced CI KPIs to MiniCI Cloud" with the repo, the gross figure, and a badge link | 0 | The upload was accepted. |
| "Org FinOps Policy Gate" with the PR delta and "exceeds configured org threshold" | 1 | The server response contained `"exceeded":true`. |
| "--enforce-policy needs a key" | 2 | The gate fails closed when no key is set. |
| "No MINICI_KEY configured" on stderr (not printed with `--quiet`) | 0 | Nothing was sent, and the gate did not run. |
| Nothing printed | 0 | The upload failed. The gate passed. |

## When not to use it as a hard gate

- A failed upload prints nothing and exits 0 (`crates/minici/src/main.rs`, lines 5205 to 5222). The no-key path with `--enforce-policy` exits 2 instead. The two failure paths disagree.
- Without `--compare-to`, the delta is 0.00, so the gate has no change to test.
- The threshold lives on the server. The CLI never shows it, and the server code is not in this repository.
- Repository names, branches, and commit SHAs go to the ledger, so the data is not anonymous.

To fail the job when the check cannot run, capture the `--format json` output and fail on empty stdout, since a failed upload prints nothing. I have not run this against the server.

## Questions people ask

### What exactly does minici cloud-sync send?

Twelve fields: the repository name, provider, branch, commit SHA, expanded job count, billed minutes per run, three monthly cost figures, cost per merged pull request, a spend anomaly flag, and a monthly pull request delta. It sends no workflow files, source code, or HTML report.

### Does --enforce-policy block a pull request when the upload fails?

No. A failed request prints nothing and exits 0, so the pull request passes. Only a successful response that contains the exceeded flag exits 1.

### Do I need --compare-to for the policy gate?

Yes. Without it the CLI sends 0.00 as the pull request delta, so the gate has nothing to test against the threshold. Point `--compare-to` at the base branch, such as `origin/main`.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Share an unlisted FinOps report link](/blog/minici-share-unlisted-finops-report-links/)
- [Login and the license key](/blog/minici-login-license-key-for-paid-plans/)
