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

## Workflow edit commands: `shrink`, `migrate`, `accelerate`

All three run one shared implementation (`run_surgical_command` in `crates/minici/src/main.rs`) and produce the same receipt. Each runs on a shadow copy first, then checks the result against the baseline with the same breakdown engine used by `diff`. Nothing is written unless `--apply` or `--out` is given. Each command's savings claim is the verified before/after delta, so a claim can't exceed what the diff proves.

Shared inputs and flags:

| Flag | Meaning |
| :--- | :--- |
| `--path`, `--repo` | Repository root, or a single workflow file. Default `.`. |
| `--target`, `--to`, or a positional word | Target. Accepts a runner or platform name (for example `github-arm64`, `gitlab-ci`, `circleci`). |
| `--from`, `--source` | Source platform for a cross-platform `migrate`. Defaults to the detected provider. |
| `--apply`, `--write` | Write the verified edits to the working tree. The file is written to a temp name, then renamed. |
| `--out`, `--out-file` | Write the converted file here instead of in place. Implies a write. |
| `--format` | `table` (default), `json`, or `markdown`. `--suggest-pr` is `--format markdown`. |
| `--security`, `--with-fixer` | Run the security audit. `--with-fixer` also enables the security fixer. |

Shared output (`--format json`): `operation`, `source_platform`, `target_platform`, `applied_to_disk`, `files_modified`, `edits` (each with `workflow_file`, `rule_id`, `description`, `line_number`), `artifact_storage_before_usd`, `artifact_storage_after_usd`, `missing_timeouts_before`, `missing_timeouts_after`, `in_place_shrink_monthly_savings_usd`, `arm64_migration_monthly_savings_usd`, `verified_diff` (base and head job counts, `delta_monthly_compute_usd`, `delta_monthly_dev_wait_usd`, and similar), and `converted_workflow_preview` for cross-platform output.

Two savings fields, with different meanings:

- `in_place_shrink_monthly_savings_usd` is the verified saving: the gross monthly compute drop plus the artifact-storage drop, both from the head-versus-base comparison and clamped at zero. It is zero when no edit changes cost.
- `arm64_migration_monthly_savings_usd` is the pre-edit ARM64 potential from the baseline. It is not a verified saving and is reported even when no migrate edit is applied.

### `shrink`

- **What it does.** Makes comment-preserving YAML edits that cut waste without changing what runs. Rules are `MINICI-SHRINK-*`. Examples: shallow blobless `actions/checkout` on history-independent jobs (`-003`), a `no_output_timeout` cap on stalled CircleCI steps (`-CCI1`), artifact `retention-days` capped at 14, and GitLab `interruptible: true` with a `timeout` (`-GL1`). Each rule has a per-platform variant (`-GL1`, `-CCI1`, `-AZ1`, `-BB1`, `-CB1`, `-GCP1`).
- **Inputs.** A repository or workflow path. The default target is `arm64`, which only affects the ARM64 potential field.
- **Output.** The receipt above. The verified compute delta is often zero, because most shrink edits target timeouts, clone depth, and retention. Dev-wait time changes appear in `verified_diff.delta_monthly_dev_wait_usd`, not in the dollar figure.
- **Limits.** Shrink never changes runner labels or job graph. It does not claim dollar savings it cannot verify. The retention saving only applies when retention was above 14 days.

### `migrate`

- **What it does.** Moves jobs to a different runner class or CI platform. Same-platform runs rewrite runner labels, for example GitHub-hosted x64 to `github-arm64`, or macOS Intel to `macos-arm64`. A cross-platform run (`--from` and `--to`, or a detected source that differs from the target) translates the pipeline through an internal IR and emits a new config. Rules are `MINICI-MIGRATE-*`.
- **Inputs.** A repository path, a target, and optionally `--from`. A cross-platform run needs a detectable source.
- **Output.** The receipt above, plus `switching_tco` for cross-platform runs (the source platform's TCO and payback verdict). The `in_place` field is the compute and storage delta after the rewrite.
- **Limits.** Gate 6 reverts all edits if the rewrite increases gross monthly compute (or net-billed compute on native ARM64 targets), so a migrate can return zero edits by design. The ARM64 potential field is not a verified saving (see above). With no edits, `--apply` writes nothing.

### `accelerate`

- **What it does.** Swaps steps for faster tools, with the same receipt as the other two. The default target is `rust-everywhere`, which enables the tool rewrites. Current rewrites are `pip install` to `uv pip install --system`, `cargo test` to `cargo nextest run` plus `cargo test --doc`, `eslint`/`prettier` to `@biomejs/biome`, `pre-commit` to `prek`, and `flake8`/`black`/`isort` to `ruff`. It also adds `Swatinem/rust-cache@v2` after the Rust toolchain step.
- **Inputs.** A repository path. `--rust-tools` turns on the tool swaps without the Rust-everywhere defaults. `--rust-everywhere` enables both.
- **Output.** The receipt above. Speedups are reported as time (`verified_diff.delta_monthly_dev_wait_usd`), not as a dollar saving unless the compute delta moves.
- **Limits.** Tool swaps change the commands that run, so review the diff before `--apply`. Only the rewrites listed above are implemented; other tools are not touched.

### `apply` (and `apply --trial`)

- **What it does.** `minici apply --op shrink|accelerate|migrate` writes the optimizer edits to disk, like `--apply` on the commands above. With `--trial` it runs the edits on a throwaway branch `minici/try-<short-sha>`, commits only the edited files, pushes that branch, and opens a **draft** PR/MR titled `minici trial: <summary>` (GitHub via `gh`, GitLab via `glab`). It then waits for the CI run on that branch and prints PASS or FAIL, plus billed minutes for the last `--runs` default-branch runs against the trial run.
- **Safety.** The default branch is never written. A dirty default branch is refused. Without the CLI or a write token (`GITHUB_TOKEN`, `GH_TOKEN` or `MINICI_GITHUB_TOKEN`; `GITLAB_TOKEN` or `MINICI_GITLAB_TOKEN`) it prints the commands and `trial not started`, exit 0.
- **Exit codes (`--trial`).** 0 PASS, 1 FAIL or refused, 2 timeout (`--trial-timeout`, default `45m`).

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
