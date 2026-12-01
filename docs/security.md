# Security notes

Report vulnerabilities through the process in [SECURITY.md](../SECURITY.md). Do not open a public issue for them.

## What runs where

- The CLI reads workflow files, Git history, and billing CSVs from disk.
- Network calls happen only in the features listed in [Network use](#network-use).
- The GitHub Action runs the CLI on your runner. It does not use an external service unless you set `cloud-key`.

## Network use

| Feature | Destination | When |
| :--- | :--- | :--- |
| Live telemetry (`sync --live`, `live-telemetry: "true"`) | GitHub Actions API | Only when you ask for it. Read-only access to run and job metadata. |
| Public repo audit (`breakdown --repo`) | GitHub API | When you pass a repo slug or URL. |
| PR comment (`post-pr-comment: "true"`) | GitHub API | On `pull_request` events, with `pull-requests: write`. |
| Slack message (`comment slack`, `slack-webhook-url`) | Your Slack webhook | When a webhook is set. See [Slack webhooks](#slack-webhooks). |
| `ask` | `MINICI_JEV_URL` or `JEV_SYSTEMONE_URL`, if set | Only when one of those variables is set. The question text is sent there. |
| `share`, `cloud-sync`, `login`, `cloud-key` | MiniCI Cloud (`MINICI_API_URL`, default `https://minici.dev`) | Paid features. `share` and `cloud-sync` send a report or run KPIs. Check each command's `--help` for the exact payload. |
| `self-update`, `catalog` | Pricing catalog source | When you run them. |
| Install scripts | GitHub Releases | When you run `scripts/install.sh` or `install.ps1`. |

To keep a run offline, leave the variables in the table unset and skip the commands that call the network.

## Action permissions

| Permission | Needed for | Scope |
| :--- | :--- | :--- |
| `contents: read` | Reading workflow files | Your runner's checkout |
| `pull-requests: write` | Posting the sticky comment | PR comments only |
| `actions: read` | `live-telemetry` | Run and job metadata |

Use the minimum. A workflow that only prints the receipt needs `contents: read` alone.

## Workflow hardening

- Use `pull_request`, not `pull_request_target`, for the cost job. `pull_request_target` runs with secrets and a write token on untrusted code.
- Fork PRs and Dependabot PRs get a read-only token. The comment step cannot write, and the receipt goes to the Step Summary instead.
- Pin third-party actions to a full commit SHA in production. `minici-dev/minici-cost-action@v0.9.4` is a moving tag, so it changes when a new release is cut.
- Pass untrusted values such as `inputs.*` to scripts through `env:`, not by interpolating `${{ }}` into `run:`. The release workflow in this repository follows that rule.

## Installers

`scripts/install.sh` downloads `SHA256SUMS.txt` and checks the binary against it. It stops if the asset is missing from the file or the checksum does not match. If a verified binary cannot run on the host, it falls back to a source build.

## Tokens

- The CLI reads provider tokens from environment variables. The variable names are listed in [cli.md](cli.md#tokens).
- Avoid passing a token as a command-line argument, including `login --token`. Shell history and process listings can show it.

## Slack webhooks

The CLI looks for a webhook in this order: `--webhook-url`, `MINICI_SLACK_WEBHOOK_URL`, `SLACK_WEBHOOK_URL`, then `~/.minici/test-secrets.env` and `~/.minici/slack.env`. On a shared machine, a webhook left in those files can be used by any `comment slack` run. Remove the files you do not need, and store webhook URLs as CI secrets.

## Pricing overrides

Overrides are stored in `~/.minici/pricing_overrides.json`. Treat that file as local configuration. Do not commit it.
