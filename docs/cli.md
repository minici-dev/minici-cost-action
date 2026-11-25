# `minici` CLI reference

## Install

From a clone of this repository:

```bash
# Option A: build and install with Cargo (no third-party crates)
cargo install --locked --path crates/minici

# Option B: download a release binary with checksum verification (Linux, macOS)
bash scripts/install.sh            # installs to ~/.local/bin; set MINICI_INSTALL_DIR to change
MINICI_VERSION=<tag> bash scripts/install.sh   # pin a release

# Windows (PowerShell)
irm https://raw.githubusercontent.com/minici-dev/minici-cost-action/main/scripts/install.ps1 | iex
```

`install.sh` downloads `SHA256SUMS.txt` and refuses any asset whose checksum does not match. If a prebuilt binary cannot run on the host, it falls back to building from source.

Check the install with `minici --version`.

## Quickstart

```bash
cd your-repo
minici breakdown --path .                          # cost, quota, and wait-time breakdown
minici diff --path . --compare-to origin/main      # cost change for this branch vs. main
minici shrink --path .                             # preview YAML fixes (writes nothing)
minici shrink --path . --apply                     # write the verified fixes to disk
```

Public repositories can be audited without cloning:

```bash
minici breakdown --repo owner/repo
```

## Subcommands

| Command | Purpose |
| :--- | :--- |
| `breakdown` | Cost, quota burn, phase breakdown, and $/PR for a repo or public GitHub URL. Formats: `table`, `markdown`, `json`, `html`, `csv`. |
| `diff` | Cost and job-count change between a base and head ref or directory. |
| `comment` | Render or post the sticky PR or MR comment, or the Slack message. Also handles `@minici` bot replies. |
| `shrink` | Preview or apply comment-preserving workflow edits, checked by a before/after diff. |
| `accelerate` | Swap CI steps to faster tools (uv, ruff, biome, nextest). Can also convert CI scripts. |
| `migrate` | Evaluate or apply a runner or platform migration, with a payback verdict. |
| `ask` | Answer a plain-language cost question. See [Network use](security.md#network-use). |
| `permissions` | Check that token scopes are read-only, and show telemetry coverage. |
| `sync` | Pull GitHub Actions run data (ETag-cached) or import a billing CSV into `.minici/telemetry.lock.json`. |
| `telemetry` | Pull run data from GitLab CI, CircleCI, or Bitbucket Pipelines into CSV. |
| `catalog` | Show, sync, or override the pricing catalog. Overrides live in `~/.minici/pricing_overrides.json`. |
| `cloud-price` | Look up AWS EC2, GCP Compute Engine, and Azure VM prices. |
| `mcp` | Run the MCP server over stdio. See [mcp-and-plugins.md](mcp-and-plugins.md). |
| `init-hooks` | Scaffold `.github/workflows/minici-cost.yml`, `.mcp.json`, and editor or agent hook files. |
| `self-update` | Refresh the pricing catalog and check for drift. |
| `login` | Save, verify, or remove an optional license key for paid features. |
| `share`, `cloud-sync` | Paid features that send a report or KPIs to MiniCI Cloud. |
| `launch-pack` | Generate Markdown summaries for a repository. |

Run `minici <command> --help` for every option.

## Endpoints and overrides

| Variable | Used by | Default |
| :--- | :--- | :--- |
| `MINICI_API_URL` | `share`, `comment`, `cloud-sync`, and the Action's `api-url` | `https://minici.dev`. `MINICI_CLOUD_URL` is read as a legacy alias. |
| `MINICI_JEV_URL` or `JEV_SYSTEMONE_URL` | `ask`. Without either, `ask` answers offline. | Unset |
| `MINICI_CHECKOUT_URL` | Paid-plan checkout link | Built-in default |
| `SLACK_WEBHOOK_URL` or `MINICI_SLACK_WEBHOOK_URL` | `comment slack`. The command posts when it finds a webhook. | Unset |

## Tokens

The CLI reads tokens from environment variables. Set them in your CI secrets or shell rather than on the command line, where shell history can keep them.

| Platform | Variables tried, in order |
| :--- | :--- |
| GitHub | `MINICI_GITHUB_TOKEN`, `GITHUB_TOKEN`, `GH_TOKEN` |
| GitLab | `GITLAB_TOKEN`, `CI_JOB_TOKEN` |
| CircleCI | `CIRCLECI_TOKEN`, `CIRCLE_TOKEN` |
| Bitbucket | `BITBUCKET_TOKEN` |

CodeBuild, Cloud Build, and Azure Pipelines have no token path. Export a billing CSV and pass it with `--billing-csv`.

`login --token <KEY>` puts the key in the command line.

## Pricing data

The rate catalog is compiled into the binary. Override a runner rate with `minici catalog set <runner_label> <usd_per_min>`, which writes to `~/.minici/pricing_overrides.json`. Check the catalog against upstream with `minici self-update`.
