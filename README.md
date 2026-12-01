# MiniCI

`minici` estimates what each CI/CD workflow costs per run, per pull request, and in developer wait time, across seven CI platforms. It is one Rust binary with no third-party crates, and it reads your workflow files locally.

Use it as a CLI, a GitHub Action that posts a PR cost diff, an MCP server for AI agents, a Claude Code plugin, or a Slack message renderer.

Website: [minici.dev](https://minici.dev), with pricing, the blog and install docs. It runs on a Cloudflare Worker (`wrangler.jsonc`).

[![CI](https://github.com/minici-dev/minici-cost-action/actions/workflows/ci.yml/badge.svg)](https://github.com/minici-dev/minici-cost-action/actions/workflows/ci.yml)

- [Quickstart](#quickstart)
- [Platform and OS support](#platform-and-os-support)
- [Accuracy](#accuracy)
- [Security](#security)
- [Troubleshooting](#troubleshooting)
- [Documentation](#documentation)

## Quickstart

Each section takes about a minute. They are independent: pick the surface you need.

### CLI

```bash
# From a clone of this repository
cargo install --locked --path crates/minici      # or: bash scripts/install.sh

cd your-repo
minici breakdown --path .                        # cost, quota, and wait-time breakdown
minici diff --path . --compare-to origin/main    # cost change for this branch
minici shrink --path .                           # preview YAML fixes (writes nothing)
```

Audit a public repository without cloning it: `minici breakdown --repo owner/repo`.

Full reference: [docs/cli.md](docs/cli.md).

### GitHub Action

Usage (4 lines; the workflow below is the full version):

```yaml
- uses: actions/checkout@v4
  with: { fetch-depth: 0 }
- uses: minici-dev/minici-cost-action@v1
  with: { compare-to: "origin/${{ github.base_ref }}", post-pr-comment: "true" }
```

Save as `.github/workflows/minici-cost.yml`:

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
          fetch-depth: 0

      - uses: minici-dev/minici-cost-action@v0.9.4
        with:
          compare-to: origin/${{ github.base_ref }}
          post-pr-comment: "true"
```

Open a pull request. The job posts one sticky comment with the cost change and suggested YAML fixes. The job exits 0 by default, so it never blocks a merge.

Full reference: [docs/action.md](docs/action.md).

### MCP server

The MCP server gives an agent eight tools: breakdown, diff, shrink, migrate, anomalies, live sync, permissions, and ask. Add it to a project with `.mcp.json`:

```json
{
  "mcpServers": {
    "minici": {
      "command": "minici",
      "args": ["mcp"]
    }
  }
}
```

Or with Claude Code: `claude mcp add --transport stdio --scope project minici -- minici mcp --path .`

Full reference: [docs/mcp-and-plugins.md](docs/mcp-and-plugins.md).

### Claude Code plugin

The plugin bundles the `minici-cost` skill and the MCP server.

```bash
claude plugin marketplace add minici-dev/minici-cost-action
claude plugin install minici-cost@minici
```

Then ask Claude Code something like "what does this repo's CI cost per month?". The skill runs `minici` for you. You need `minici` on your `PATH` first; the skill can install it.

Full reference: [docs/mcp-and-plugins.md](docs/mcp-and-plugins.md#claude-code-plugin).

### Slack

Store a Slack Incoming Webhook URL as a repository secret (`SLACK_WEBHOOK_URL`), then add it to the Action:

```yaml
      - uses: minici-dev/minici-cost-action@v0.9.4
        with:
          compare-to: origin/${{ github.base_ref }}
          slack-webhook-url: ${{ secrets.SLACK_WEBHOOK_URL }}
```

The message is Slack Block Kit. To render one locally without the Action: `minici comment slack --path . --compare-to origin/main --out-file slack.json`.

Full reference: [docs/action.md#slack](docs/action.md#slack).

## Platform and OS support

| Surface | Platforms | Status |
| :--- | :--- | :--- |
| `minici` CLI | macOS (arm64, x86_64), Linux (x86_64, arm64), Windows (x86_64, arm64) | macOS arm64 tested locally. Other platforms have CI jobs defined in `.github/workflows/matrix.yml`, not yet run on GitHub. |
| Install scripts | `scripts/install.sh` (Linux, macOS); `scripts/install.ps1` (Windows) | Checksum-verified. `install.sh` refuses Windows shells. |
| GitHub Action | Any runner with `bash` (the examples use `ubuntu-latest`) | Windows runners not verified. |
| Claude Code plugin | Any platform with Bash | Tested on macOS arm64. On Windows, run the bash scripts in Git Bash or WSL. |
| CI platforms parsed | GitHub Actions, GitLab CI, CircleCI, Bitbucket Pipelines, AWS CodeBuild, Google Cloud Build, Azure Pipelines | Offline parsing is tested against fixtures. Live run data is available for the first four, not verified in this release. |

Details, token variables, and per-platform caveats: [docs/platform-support.md](docs/platform-support.md).

## Accuracy

Each estimate is compared to GitHub's own usage page. See [docs/ACCURACY_VS_GITHUB_2026-11-22.md](docs/ACCURACY_VS_GITHUB_2026-11-22.md) for the table, method, and open gaps.

Known gap: a busy repository can hit the live sync run cap in a single day, which lowers the counted total. The table shows which repositories are affected.

## Security

- **Least privilege.** The Action needs `contents: read`. It adds `pull-requests: write` only to post the comment, and `actions: read` only for live telemetry.
- **Fork PRs.** GitHub gives fork and Dependabot PRs a read-only token. The comment step cannot write there, and the receipt goes to the job's Step Summary.
- **No `pull_request_target`.** Use `pull_request` for the cost job.
- **Verified downloads.** `install.sh` and `install.ps1` check release binaries against `SHA256SUMS.txt` before running them.
- **Network use is explicit.** The CLI calls the network only for live telemetry, public-repo audits, PR comments, Slack, and the paid cloud features. Each is listed in [docs/security.md](docs/security.md#network-use).
- **Tokens stay in the environment.** Use `GITHUB_TOKEN` and the other variables listed in [docs/cli.md](docs/cli.md#tokens). Avoid passing tokens on the command line.
- **Pin actions.** Pin `minici-dev/minici-cost-action` to a release tag such as `@v0.9.4`, or to a commit SHA in production.

Full notes and the Slack webhook lookup order: [docs/security.md](docs/security.md). Vulnerability reports: [SECURITY.md](SECURITY.md).

## Troubleshooting

**No comment appears on the PR.**
Check that `post-pr-comment: "true"` and `compare-to` are set, and that the job has `pull-requests: write`. On a fork PR, the token is read-only, so view the receipt in the job's Step Summary instead.

**The diff shows every workflow as new.**
Set `fetch-depth: 0` on `actions/checkout`. The base ref must exist locally.

**`minici: command not found`.**
`install.sh` installs to `~/.local/bin` by default. Add that directory to `PATH`, or set `MINICI_INSTALL_DIR`. `cargo install` installs to `~/.cargo/bin`.

**`install.sh` says "Windows shell detected".**
Run `scripts/install.ps1` in PowerShell. The plugin's bash scripts need Git Bash or WSL.

**The installer says "Checksum mismatch" or "missing from SHA256SUMS.txt".**
The installer stopped on purpose. Re-run with `MINICI_VERSION` set to a release tag. If it fails again, open an issue. Do not copy the binary in by hand.

**The estimate differs from my invoice.**
Pass a billing export with `--billing-csv` (or `billing-csv:` in the Action) to reconcile against it. You can also turn on `live-telemetry` for real run durations, or set the job's duration yourself with a `# est-minutes: 30` comment.

**A matrix job count looks too low.**
Offline, a dynamic matrix (`fromJSON(...)`) and a cross-repo reusable workflow count as one job. Use live telemetry to count the real fan-out. See [docs/CAPABILITIES_AND_LIMITATIONS.md](docs/CAPABILITIES_AND_LIMITATIONS.md).

**Slack got a message I did not expect.**
The CLI posts when it finds a webhook in `--webhook-url`, the environment, or `~/.minici/slack.env`. Remove any file you do not need. See [docs/security.md](docs/security.md#slack-webhooks).

**An MCP tool returned an empty result.**
Tool arguments are checked loosely. Check the `path` and base ref you passed. See [docs/mcp-and-plugins.md](docs/mcp-and-plugins.md#known-limits).

**`breakdown --repo` is slow or fails with a rate-limit error.**
Set `GITHUB_TOKEN` (or `GH_TOKEN`) so the GitHub API calls are authenticated.

## Documentation

- [docs/cli.md](docs/cli.md): install, subcommands, endpoints, tokens
- [docs/action.md](docs/action.md): inputs, outputs, budget gate, Slack
- [docs/mcp-and-plugins.md](docs/mcp-and-plugins.md): MCP tools, Claude Code plugin
- [docs/platform-support.md](docs/platform-support.md): OS and CI platform status
- [docs/security.md](docs/security.md): network use, permissions, hardening
- [docs/ACCURACY_VS_GITHUB_2026-11-22.md](docs/ACCURACY_VS_GITHUB_2026-11-22.md): comparison with GitHub usage
- [docs/CAPABILITIES_AND_LIMITATIONS.md](docs/CAPABILITIES_AND_LIMITATIONS.md): what the static analysis can and cannot see
- [docs/ci/](docs/ci/): one page per CI platform
- [CHANGELOG.md](CHANGELOG.md), [SUPPORT.md](SUPPORT.md)

## License

Apache License 2.0. See [LICENSE](LICENSE).
