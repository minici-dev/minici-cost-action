# MiniCI Testing and Regression Guide

This guide explains how to rerun MiniCI's automated tests locally, what runs in GitHub Actions, and which exploratory scenarios are not part of the regular test suite.

## Run the full automated test suite locally

From the repository root, with Rust and Cargo installed:

```bash
cargo test --manifest-path crates/minici/Cargo.toml
```

Cargo builds the CLI and runs both the Rust unit tests and the CLI integration tests. You do not need to install `minici`, provide API keys, or clone the OpenClaw sample repository.

Any checkout can run the same suite with:

```bash
git clone https://github.com/minici-dev/minici-cost-action.git
cd minici-cost-action
cargo test --manifest-path crates/minici/Cargo.toml
```

To run only the CLI integration tests:

```bash
cargo test --manifest-path crates/minici/Cargo.toml --test customer_cli
```

To rerun the broad offline CLI regression matrix only:

```bash
cargo test --manifest-path crates/minici/Cargo.toml --test customer_cli deterministic_cli_regression_matrix_covers_offline_commands_and_flags
```

To rerun the compact-output test only:

```bash
cargo test --manifest-path crates/minici/Cargo.toml --test customer_cli customer_compact_breakdown_and_diff_stay_below_two_kibibytes
```

To test live cloud pricing without network access or real credentials:

```bash
cargo test --manifest-path crates/minici/Cargo.toml --test customer_cli cloud_price_live_
cargo test --manifest-path crates/minici/Cargo.toml providers::tests::infracost_credentials_parser_reads_quoted_api_key
```

The cloud-price tests cover both API-key environment variables, Linux and macOS credentials-file discovery, consent required for local credentials, the no-credential fallback, and a mocked GraphQL response. The mock checks the returned on-demand and Spot rates and confirms the synthetic API key is sent via curl stdin, not command-line arguments or the child process environment. No real API key or external request is used. These shell-based API mocks run on Unix (macOS/Linux).

The tagged Bitbucket guide's fixture can also be regression-tested offline:

```bash
cargo test --manifest-path crates/minici/Cargo.toml --test customer_cli bitbucket_ci_doc_fixture_supports_offline_breakdown_and_shrink_preview
```

This checks that the fixture is detected as Bitbucket CI, has one workflow and eight defined jobs, and supports a non-mutating `shrink` preview.

## What the tests check and guarantee

| Test | What it exercises | What a pass demonstrates | What it does not demonstrate |
|---|---|---|---|
| Rust unit tests | Engine calculations, provider parsing (including Infracost credentials YAML), cost models, optimizer rules, telemetry handling, and MCP protocol behavior | The covered functions return the expected results for deterministic fixtures and edge cases | Correctness for every third-party workflow or actual vendor invoices |
| Customer CLI integration tests | The compiled CLI against temporary repositories; known costs, Infracost environment/file credentials, consent, live-price parsing via mock, setup fallback, and 112 deterministic command/flag cases | The tested CLI paths work with controlled inputs and preserve documented output shapes | Live provider API access, real Infracost account quotas, or actual market rates |
| Bitbucket doc fixture integration test | Offline `breakdown` and `shrink` preview on `tests/fixtures/ci/bitbucket-pipelines/bitbucket-pipelines.yml` | The documented fixture parses as one Bitbucket workflow/eight defined jobs, and preview does not edit it | A live Bitbucket Cloud pipeline run |
| MCP offline integration test | `tools/list` and calls to all eight tools with local workflow and billing CSV fixtures | The stdio server advertises exactly eight MiniCI tools and each accepts its tested input and returns a non-error JSON result | Discovery or invocation inside a desktop client's UI |
| Vendor sync tests | Supported billing CSV schemas and success/offline-fallback JSON responses | The tested CSV inputs parse and sync results preserve the documented output shape | Reconciliation against a vendor invoice unless real invoice data is supplied |
| Compact-output test | Compact `breakdown` and `diff` output, including a large workflow set | The tested outputs remain under 2 KiB and truncation is represented as expected | That every possible workflow can fit in the compact output |

The customer CLI tests also exercise MCP initialize/tools-list/Content-Length handling and hook setup. These are regression checks: a later change that breaks an asserted behavior fails the local command or CI run.

At this revision, the suite has 66 Rust unit tests and 10 CLI integration test functions. The broad regression test function runs the 112 CLI cases listed above.

### Infracost credentials, free plan, and cost boundaries

For live `cloud-price` data, MiniCI first checks `MINICI_CLOUD_PRICING_API_KEY`, then `INFRACOST_API_KEY`. If no API-key environment variable is supplied, it checks `~/.config/infracost/credentials.yml` (Linux/XDG) and `~/Library/Application Support/infracost/credentials.yml` (macOS); reading a local credentials file requires `cloud-iac` consent. It can also use an Infracost executable found on `PATH` (with consent) or explicitly named by `MINICI_IAC_SCANNER_BIN`. No key is required for the embedded catalog: `--live` prints a fallback notice and reports its source when live pricing is unavailable.

To install/authenticate Infracost and obtain its free API key, follow the vendor's [`infracost setup` instructions](https://www.infracost.io/docs/). MiniCI does not install it or extract a key from an arbitrary repository file. The vendor's [pricing page](https://www.infracost.io/pricing/) currently lists 1,000 free runs/month for its CI/CD plan. The public docs do not specify whether MiniCI's direct GraphQL price requests count against those runs, and MiniCI does not query usage quotas or include any Infracost subscription charge in the VM-rate estimate. Validate plan usage with Infracost; do not treat the VM hourly rate as an Infracost service fee or a CI invoice.

### Test file map

| File | Purpose |
|---|---|
| `crates/minici/src/providers.rs` | Infracost API-key discovery/parsing, API request, cloud-price resolution, and mock scanner unit tests |
| `crates/minici/src/permissions.rs` | Consent ledger behavior and provider-consent checks |
| `crates/minici/tests/customer_cli.rs` | Offline CLI integration tests, synthetic API keys, fake curl, credential-path/consent checks, fallback output, and Bitbucket fixture smoke test |
| `tests/fixtures/ci/bitbucket-pipelines/bitbucket-pipelines.yml` | Sample input referenced by `docs/ci/bitbucket-pipelines.md` |
| `docs/ci/bitbucket-pipelines.md` | User-facing offline Bitbucket example; its fixture's analysis and non-mutating optimizer preview are tested, not a live vendor pipeline |

## What is not in the regular test run

The earlier 144-case matrix was an exploratory test-artifact set, not 144 permanent tests. Its generated scripts and recordings under `test_artifacts/` are ignored by Git and are not required to run the automated suite.

The automated tests intentionally avoid real credentialed or network-dependent paths. Live provider telemetry pulls, authenticated pricing feeds, desktop-client GUI interaction, and video/terminal recordings are not verified by `cargo test`. The live cloud-price integration tests use a synthetic key and a local mock executable, so they verify MiniCI's request and fallback behavior but not Infracost service availability or actual market rates.

## Optional public-repository validation

The public-repository validator shallow-clones workflow files from five public repositories, analyzes each checkout locally and via `breakdown --repo`, and compares workflow, defined-job, and matrix-expanded-job counts. It also runs JSON previews for `shrink`, `accelerate`, and ARM64 migration, verifies those outputs are JSON objects, and checks that previews did not modify the public clone:

```bash
cargo build --locked --release --manifest-path crates/minici/Cargo.toml
MINICI_BIN="$PWD/crates/minici/target/release/minici" bash scripts/validate_public_workflows.sh
```

By default, results are written under ignored `test_artifacts/`. The parity comparison checks that MiniCI parses the same counts from the local checkout and its remote-repository mode; it is not an independent GitHub YAML parser or a billing verification.

To also sync up to 30 days of GitHub run/job metadata twice, record ETag cache behavior, and emit a provenance-tagged breakdown, provide a read-only GitHub token:

```bash
MINICI_PUBLIC_VALIDATION_LIVE_TELEMETRY=1 \
MINICI_GITHUB_TOKEN="$(gh auth token)" \
MINICI_BIN="$PWD/crates/minici/target/release/minici" \
bash scripts/validate_public_workflows.sh
```

The second telemetry pull checks conditional-request caching (ETag/304 behavior). The live report uses observed run/job durations to classify step-duration phase shares. These shares are not CPU/RAM measurements. If a repository's telemetry API is unavailable or rate-limited, the output records a fallback provenance; do not describe that report as live.

Static and live monthly totals may use different run volumes: static analysis uses the configured/default workload assumptions, while live telemetry is based on observed runs in its lookback window. Compare per-run values and provenance separately, and do not treat either result as an invoice. GitHub's exact Actions usage/billing endpoint can be unavailable to non-admin clients. `cloud-price --live` uses Infracost pricing when an API key is configured or a consented Infracost CLI is available; otherwise it emits setup guidance and marks its embedded/cache fallback. It estimates cloud VM rates, not GitHub Actions invoice totals.

### Render a PR cost-comment preview

To see the Markdown that MiniCI would render for a branch diff without posting it:

```bash
minici comment github --path . --compare-to origin/main --behavior update
```

For a local commit compared with its parent, use `--compare-to HEAD^`. Do not add `--post` for a preview. Rendering verifies the comment payload; it does not verify GitHub's sticky-comment update behavior or prove a comment was posted. The optional `public-validation.yml` posting job is disabled by default and only accepts a PR from this repository's dedicated `test/public-validation` branch.

The `public-validation.yml` workflow runs the deterministic suite and public-repository checks on Ubuntu and macOS when manually dispatched, or on a PR whose source branch is `test/public-validation`. Live telemetry is opt-in and requires the `PUBLIC_REPO_READ_TOKEN` repository secret. PR comments are disabled by default; the separate comment job requires a manual `post_test_comment` input and `pr_number`, and verifies that the PR is from this repository's dedicated test branch.

The latest recorded cross-platform run (run `46941255635`) passed on Ubuntu and macOS with live telemetry and comment posting disabled. The latest local public-telemetry run matched workflow/job/matrix counts for all five repositories; live telemetry was available for Deno, Ruff, Pydantic, and Next.js, while OpenClaw used the API fallback. A PR comment was rendered as a preview but not posted. Evidence is under the ignored `test_artifacts/` directory and is not committed.

## Manual MCP client smoke checklist

The headless test exercises all eight tools over local fixtures, but does not verify each desktop client's discovery UI. For each installed client (for example Claude Desktop, Cursor, or VS Code):

1. Register the MiniCI MCP server using the client's documented stdio configuration.
2. Confirm `tools/list` shows all eight `minici_*` tools.
3. Call `minici_breakdown` on a local workflow fixture and confirm JSON output.
4. Confirm preview tools do not write files unless both apply and confirmation are explicitly enabled.
5. Remove the server configuration and verify the client no longer lists it.

## What runs in GitHub Actions

The [`ci.yml`](.github/workflows/ci.yml) workflow runs on pull requests, pushes to `main`, and manual `workflow_dispatch`. It runs the same Cargo test command above, then invokes the MiniCI Action on this repository as a self-test. Because the integration tests are part of Cargo's test targets, no separate command is needed to include them. The optional [`public-validation.yml`](.github/workflows/public-validation.yml) workflow adds the two-OS public-repository checks without doubling every required PR run.

The [`minici-pr-bot.yml`](.github/workflows/minici-pr-bot.yml) workflow is different: it builds MiniCI and posts or updates a PR cost comment, or routes an authorized `@minici` comment. It is not the workflow that runs the regression suite.

Run the Cargo command locally for the regular deterministic suite; use the optional workflow only when cross-OS or live-public validation is needed.
