# Platform and OS support

Status key: **Tested** = exercised end to end by a recorded run. **Defined** = a CI job exists in `.github/workflows/matrix.yml` but has not yet run on GitHub. **Not verified** = no evidence either way.

## Operating systems and CPU architectures (the `minici` CLI)

| OS / arch | Install path | Status | Notes |
| :--- | :--- | :--- | :--- |
| macOS arm64 (Apple Silicon) | `scripts/install.sh`, `cargo install` | Tested (local) | Build, `--help`, shrink dry-run, plugin run. |
| macOS x86_64 (Intel) | `scripts/install.sh`, `cargo install` | Defined (`macos-15-intel`) | |
| Linux x86_64 | `scripts/install.sh`, `cargo install` | Defined (`ubuntu-22.04`, `ubuntu-24.04`) | |
| Linux arm64 | `scripts/install.sh`, `cargo install` | Defined (`ubuntu-22.04-arm`, `ubuntu-24.04-arm`) | GitHub's arm64 runners are free only for public repos; private repos need a larger runner. |
| Windows x86_64 | `scripts/install.ps1`, `cargo install` | Defined (`windows-2022`, `windows-2025`) | The matrix job builds and runs the CLI. Its install step is skipped on Windows. |
| Windows arm64 | `scripts/install.ps1`, `cargo install` | Defined (`windows-11-arm`) | |

`scripts/install.sh` supports Linux and macOS on x86_64 and arm64. It refuses Windows shells and points to `install.ps1`. It also falls back to a source build when a prebuilt asset cannot run on the host.

The `macos-15-intel` label and the other GitHub-hosted runner labels were copied from `matrix.yml`. None of the matrix jobs has run on GitHub yet. Confirm them on the first run before you rely on the table.

## Agent plugin and skill scripts

| Surface | Requirement | Status |
| :--- | :--- | :--- |
| Claude Code plugin (`.claude-plugin/`) | Bash for the skill's bootstrap script (`ensure_minici.sh`) | Tested on macOS arm64 |
| Windows | Git Bash or WSL to run the bash scripts | Not verified on native Windows |

The plugin has no hooks and makes no network calls when it loads. The bootstrap script downloads a release or runs `cargo install` only when the skill asks it to.

## CI platforms the CLI parses

The CLI reads workflow files offline for seven platforms. Fixture-based checks cover each one (`tests/fixtures/ci/<platform>/`, `docs/ci/<platform>.md`).

| Platform | Config file | Offline parse | Live run data | Billing CSV |
| :--- | :--- | :---: | :--- | :---: |
| GitHub Actions | `.github/workflows/*.yml` | Tested | `minici sync` / `--live` (`GITHUB_TOKEN` or `GH_TOKEN`) | Yes |
| GitLab CI | `.gitlab-ci.yml` | Tested | `minici telemetry` (`GITLAB_TOKEN`) | Yes |
| CircleCI | `.circleci/config.yml` | Tested | `minici telemetry` (`CIRCLECI_TOKEN` or `CIRCLE_TOKEN`) | Yes |
| Bitbucket Pipelines | `bitbucket-pipelines.yml` | Tested | `minici telemetry` (`BITBUCKET_TOKEN`) | Yes |
| AWS CodeBuild | `buildspec.yml` | Tested | Not available (no token read) | Yes |
| Google Cloud Build | `cloudbuild.yaml` | Tested | Not available (no token read) | Yes |
| Azure Pipelines | `azure-pipelines.yml` | Tested | Not available (no token read) | Yes |

"Live run data" lists the CLI path and the token variable names. Live pulls were not exercised in this release, because no tokens were available to the test run. Token values are never printed or written to files.

## Known caveats per platform

- **GitHub Actions, dynamic matrices:** `strategy.matrix: ${{ fromJSON(...) }}` is counted as one job offline. Use live telemetry to count the real fan-out. See [CAPABILITIES_AND_LIMITATIONS.md](CAPABILITIES_AND_LIMITATIONS.md).
- **Large repositories:** the live sync run cap (`--max-runs`, 1000 in the accuracy test) can undercount busy repositories on a single day. See the [accuracy comparison](ACCURACY_VS_GITHUB_2026-11-22.md).
- **CircleCI:** the largest suggested saving comes from `no_output_timeout` guards. Treat it as a suggestion until you check it against your own runs.
- **Azure Pipelines:** the artifact-retention savings assume the 90-day default. Check your retention setting before you act on the figure.
- **CodeBuild and Cloud Build:** the fixture runs found nothing to edit, so the savings figures are informational.
