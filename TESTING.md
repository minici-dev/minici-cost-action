# MiniCI Testing and Regression Guide

This guide explains how to rerun MiniCI's automated tests locally, what runs in GitHub Actions, and which exploratory scenarios are not part of the regular test suite.

## Run the full automated test suite locally

From the repository root, with Rust and Cargo installed:

```bash
cargo test --manifest-path crates/minici/Cargo.toml
```

Cargo builds the CLI and runs both the Rust unit tests and the CLI integration tests. You do not need to install `minici`, provide API keys, or clone the OpenClaw sample repository.

After these changes are merged, a fresh checkout can run the same suite with:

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
- MCP initialize/tools-list/Content-Length requests and hook setup.
- Vendor sync JSON results for success and offline fallback, while retaining the existing table messages.

These are regression checks: if a later change breaks one of these expected behaviors, the local command or CI run fails.

At this revision, the suite has 65 Rust unit tests and 4 CLI integration test functions. The broad regression test function runs the 112 CLI cases listed above.

## What is not in the regular test run

The earlier 144-case matrix was an exploratory test-artifact set, not 144 permanent tests. Its generated scripts and recordings under `test_artifacts/` are ignored by Git and are not required to run the automated suite.

The automated tests intentionally avoid credentialed or network-dependent paths. Live provider telemetry pulls, successful authenticated syncs, external pricing feeds, and video/terminal recordings are not verified by `cargo test`. Run those separately in an appropriately configured environment when you need to validate a live integration.

## What runs in GitHub Actions

The [`ci.yml`](.github/workflows/ci.yml) workflow runs on pull requests, pushes to `main`, and manual `workflow_dispatch`. It runs the same Cargo test command above, then invokes the MiniCI Action on this repository as a self-test. Because the integration tests are part of Cargo's test targets, no separate command is needed to include them.

The [`minici-pr-bot.yml`](.github/workflows/minici-pr-bot.yml) workflow is different: it builds MiniCI and posts or updates a PR cost comment, or routes an authorized `@minici` comment. It is not the workflow that runs the regression suite.

GitHub Actions will run these tests after the changes are committed and pushed or opened as a pull request. Until then, run the Cargo command locally to check the current working tree.
