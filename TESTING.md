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

## What the tests check

The existing Rust unit tests cover engine calculations and internal behavior. The customer CLI integration tests run the compiled executable against temporary repositories and cover:

- A known workflow's job count, billed minutes, cost output, and `--report` file.
- Compact `breakdown` and `diff` output staying below 2 KiB, including truncation for a large workflow set.
- 112 deterministic CLI invocations across breakdown, diff, comments, permissions, shrink, accelerate, migrate, ask, catalog, cloud pricing, sync from a billing CSV, login, share, cloud sync, and launch-pack options.
- MCP initialize/tools-list/Content-Length requests, all eight tool calls with offline fixtures, and hook setup.
- Vendor sync JSON results for success and offline fallback, while retaining the existing table messages.

These are regression checks: if a later change breaks one of these expected behaviors, the local command or CI run fails.

At this revision, the suite has 65 Rust unit tests and 5 CLI integration test functions. The broad regression test function runs the 112 CLI cases listed above.

## What is not in the regular test run

The earlier 144-case matrix was an exploratory test-artifact set, not 144 permanent tests. Its generated scripts and recordings under `test_artifacts/` are ignored by Git and are not required to run the automated suite.

The automated tests intentionally avoid credentialed or network-dependent paths. Live provider telemetry pulls, authenticated pricing feeds, and video/terminal recordings are not verified by `cargo test`.

## Optional public-repository validation

The public-repository validator shallow-clones only workflow files from five public repositories, compares local and `--repo` workflow/job counts, and previews `shrink`, `accelerate`, and ARM64 migration without applying changes:

```bash
cargo build --locked --release --manifest-path crates/minici/Cargo.toml
MINICI_BIN="$PWD/crates/minici/target/release/minici" bash scripts/validate_public_workflows.sh
```

By default, results are written under ignored `test_artifacts/`. To also sync 30-day run/job telemetry twice, record ETag cache behavior, and emit a provenance-tagged live breakdown with step-duration phase shares, provide a read-only GitHub token:

```bash
MINICI_PUBLIC_VALIDATION_LIVE_TELEMETRY=1 \
MINICI_GITHUB_TOKEN="$(gh auth token)" \
MINICI_BIN="$PWD/crates/minici/target/release/minici" \
bash scripts/validate_public_workflows.sh
```

The validator does not change public repositories or post comments. GitHub's exact Actions usage/billing endpoint can be unavailable to non-admin clients; live run/job timing is not an invoice reconciliation. Live cloud pricing also requires `INFRACOST_API_KEY` or `MINICI_CLOUD_PRICING_API_KEY`; without one, `cloud-price --live` can only use its embedded/cache fallback.

The `public-validation.yml` workflow runs the deterministic suite and public-repository checks on Ubuntu and macOS when manually dispatched, or on a PR whose source branch is `test/public-validation`. Live telemetry is opt-in and requires the `PUBLIC_REPO_READ_TOKEN` repository secret. PR comments are disabled by default; the separate comment job requires a manual `post_test_comment` input and `pr_number`, and verifies that the PR is from this repository's dedicated test branch.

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
