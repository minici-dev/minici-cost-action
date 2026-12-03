# Changelog

## 0.9.5

- Add `cloud-price --verbose` / `--debug` / `-v` diagnostics without exposing credential values, and bound Infracost version and scan processes with timeouts.
- If an Infracost API request fails, continue to the consented local Infracost CLI before falling back to embedded estimates.
- Use AWS, GCP, and Azure-specific regions for cloud catalog listing, batch sync, and cached quote lookup; preserve the quote's region in the cache.
- Include cloud VM SKUs in filtered and unfiltered catalog output, and apply cached cloud prices to runner/migration estimates.
- Add hermetic cloud CLI, provider-region sync, API-to-CLI fallback, cache-to-migration, invalid-flag, and timeout regression tests.
- Keep the cloud pricing tests offline and synthetic; no customer credentials or live pricing API calls are required.

## 0.9.4

This release is not the full 1.0. Known open items are listed at the end.

- Pure Rust CLI with one binary and no third-party crates; static release builds for Linux, macOS, Windows and Windows ARM64.
- Cost estimates separate measured numbers (billed minutes from GitHub Actions telemetry) from modelled ones, show their assumptions, and label partial windows.
- Time window on every report: `--window`, `--date`, `--live`.
- Assumptions registry: every hardcoded value is listed and overridable.
- Telemetry for GitHub Actions, GitLab CI, CircleCI, Bitbucket and Azure Pipelines, with per-provider accuracy harnesses.
- Commands: `breakdown`, `diff`, `comment`, `permissions`, `sync`, `migrate`, `accelerate`, `ask` (any OpenAI-compatible URL, including Ollama), `cloud-price`, `apply`.
- MCP server (tools with window and assumptions), Claude Code plugin and skill.
- GitHub App and Slack app: multi-tenant install, with local verification.
- Known open: finishing the Bitbucket and Azure accuracy table (T28, T49), the 18-repo accuracy run (T11), and the OS/arch matrix beyond the current CI targets (T29).

## 0.9.3

- Linux release binaries are now static musl builds (`minici-linux-x86_64`, `minici-linux-aarch64`). They have no glibc floor, so they run on Alpine, Ubuntu 20.04 and Amazon Linux 2023. The v0.9.2 aarch64 asset needed GLIBC_2.39, and x86_64 failed on glibc 2.31.
- Added a `minici-windows-arm64.exe` release asset; the Action uses it on Windows ARM64 runners.
- Added `scripts/install.ps1` for Windows: downloads the asset, verifies SHA-256, installs under `%LOCALAPPDATA%\minici\bin`, and adds it to the user PATH without admin rights.
- `scripts/install.sh` points MSYS/MINGW/CYGWIN shells to `install.ps1`. It also verifies a prebuilt binary runs before installing it, and falls back to a source build if it cannot.
- Fixed: the generated rust-everywhere helper no longer reports a pass without running the original check; it always runs the script and returns its exit code.
- Fixed: `migrate --to macos-arm64` now rewrites Intel macOS runners to `macos-14` (it previously made no edits), and prints why when there is nothing to change.
- Fixed: ARM64 migration savings are computed once and match across breakdown, migrate table and JSON (`arm64_migration_monthly_savings_usd`).
- Runner matrix: removed the `macos-14` leg, which GitHub rejects as unsupported.
