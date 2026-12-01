# GitHub Action reference

`minici-dev/minici-cost-action` runs the `minici` CLI on your runner. It writes the diff receipt to the job's Step Summary and can post or update one sticky Pull Request comment. The default is non-blocking: the job exits 0 unless the CLI itself fails.

## Minimal workflow

```yaml
name: CI Cost Diff
on:
  pull_request:

permissions:
  contents: read
  pull-requests: write

jobs:
  ci-cost:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0 # the base ref must exist locally for the diff

      - uses: minici-dev/minici-cost-action@v0.9.4
        with:
          compare-to: origin/${{ github.base_ref }}
          post-pr-comment: "true"
```

## Inputs

| Input | Default | Description |
| :--- | :--- | :--- |
| `path` | `.` | Repository root or workflow directory. |
| `compare-to` | `""` | Base Git ref (for example `origin/main`). Enables the PR cost diff. |
| `post-pr-comment` | `false` | Post or update one sticky comment (`<!-- minici-cost-comment -->`) on `pull_request` events. |
| `suggest-fixes` | `true` | Attach committable YAML patches (`shrink` and ARM64 right-sizing) to the comment. |
| `tier` | `auto` | Pricing tier: `auto`, `free`, `pro`, `team`, `enterprise`, or `paid`. `paid` means no free-tier quota. |
| `prs-per-week` | `25` | Weekly PR volume for the monthly projection. |
| `pushes-per-pr` | `4` | Average pushes per PR. |
| `dev-hourly-rate` | `65` | Engineering hourly rate in USD for wait-time cost. `0` disables it. |
| `live-telemetry` | `false` | Read real run and job durations from the GitHub Actions API before calculating. Needs `actions: read`. |
| `billing-csv` | `""` | GitHub, CircleCI, GitLab, or FOCUS v1.1 billing CSV to reconcile against. |
| `slack-webhook-url` | `""` | Slack Incoming Webhook URL. The Action posts a Block Kit summary. See [Slack](#slack). |
| `cloud-key` | `""` | Optional MiniCI Cloud key for shared report links and trend data. Paid feature. |
| `api-url` | `https://minici.dev` | MiniCI Cloud API origin. Used only with `cloud-key`. |

## Outputs

Read outputs as `steps.<id>.outputs.<name>`. Headline outputs:

| Output | Meaning |
| :--- | :--- |
| `gross_monthly_compute_cost_usd` | Gross monthly CI compute cost (USD). |
| `net_billed_monthly_compute_cost_usd` | Monthly cost after the free-tier allowance (USD). |
| `cost_per_merged_pr_usd` | CI compute cost per merged PR (USD). |
| `recoverable_ci_and_wait_monthly_usd` | Recoverable CI and wait-time cost per month (USD). |
| `monthly_productive_payroll_loss_usd` | Developer wait-time cost per month (USD). |
| `arm64_migration_monthly_savings_usd` | Savings from moving eligible Linux jobs to ARM64. |
| `spend_anomaly_alert_active` | `true` when 7-day burn is at least 1.5× the prior 23-day baseline. |
| `jobs_missing_timeout_minutes_count` | Jobs with no `timeout-minutes`. |
| `provenance_mode` | `static_heuristic`, `live_telemetry`, or `invoice_reconciled`. Says how the numbers were produced. |

`action.yml` lists every output. Check there before you rely on an output name in a new workflow.

## Budget gate

The Action never fails a PR by default. To block on spend, add a step that reads an output:

```yaml
      - name: Enforce monthly CI budget
        if: ${{ fromJSON(steps.cost.outputs.net_billed_monthly_compute_cost_usd) > 1000 }}
        run: |
          echo "::error::Projected monthly CI compute exceeds the 1000 USD budget."
          exit 1
```

Replace `1000` with your own limit. Give the step `id: cost` on the Action step.

## Slack

Create a Slack Incoming Webhook and store it as a repository secret. Then pass it to the Action:

```yaml
      - uses: minici-dev/minici-cost-action@v0.9.4
        with:
          compare-to: origin/${{ github.base_ref }}
          slack-webhook-url: ${{ secrets.SLACK_WEBHOOK_URL }}
```

To render the Slack payload locally, write it to a file:

```bash
minici comment slack --path . --compare-to origin/main --out-file slack.json
```

The file holds the Block Kit JSON. Before you run this, check that no webhook is configured on the machine. The CLI looks for one in `--webhook-url`, `MINICI_SLACK_WEBHOOK_URL`, `SLACK_WEBHOOK_URL`, and `~/.minici/slack.env`, and posts when it finds one. See [security.md](security.md#slack-webhooks).

## Endpoints

The Action talks to GitHub's API for live telemetry and PR comments. It talks to `api-url` only when `cloud-key` is set. Self-hosted or staging deployments can override `api-url`. The CLI reads `MINICI_API_URL` for the same origin. See [cli.md](cli.md#endpoints-and-overrides).

## Permissions

| Permission | Why |
| :--- | :--- |
| `contents: read` | Lets `actions/checkout` read the workflow files. |
| `pull-requests: write` | Needed only for `post-pr-comment`. |
| `actions: read` | Needed only for `live-telemetry`. |

Fork PRs and Dependabot PRs get a read-only token, so the comment step cannot write. The receipt still goes to the job's Step Summary. See [security.md](security.md).
