# Changelog

## 0.9.11

- Declare MCP tool annotations for all eight tools. `minici_sync_live`, `minici_shrink` and `minici_migrate` are marked as writers; the rest are read-only.
- Report the package version in the MCP `initialize` response instead of a fixed `0.9.0`.

## 0.9.7

- Resolve public GitHub repository targets for optimizer previews and reject remote write requests.
- Add deterministic optimization-engine acceptance fixtures, report, and per-unit recordings; identify live/local comparisons as inconclusive when source revisions or usage inputs differ.
- Add remote optimizer preview and write-refusal regression coverage.

## 0.9.6

- Added source-matched validation fixtures and Asciinema recordings for `migrate`, `accelerate`, and `shrink`.
- Added bounded Infracost CLI execution and redacted `cloud-price --verbose` diagnostics.
- Integrated cloud VM SKUs, provider-specific regions, and cached live quotes across catalog sync, catalog listing, and migration estimates.
- Expanded offline/mocked unit and CLI regressions for parser boundaries, scanner fallback, cache reads, GraphQL failures, and no-key Infracost CLI sync.
- Added locked Ubuntu/macOS test gates and release-binary cloud-price/catalog smoke checks.

## 0.9.3

- Linux release binaries are now static musl builds (`minici-linux-x86_64`, `minici-linux-aarch64`). They have no glibc floor, so they run on Alpine, Ubuntu 20.04 and Amazon Linux 2023. The v0.9.2 aarch64 asset needed GLIBC_2.39, and x86_64 failed on glibc 2.31.
- Added a `minici-windows-arm64.exe` release asset; the Action uses it on Windows ARM64 runners.
- Added `scripts/install.ps1` for Windows: downloads the asset, verifies SHA-256, installs under `%LOCALAPPDATA%\minici\bin`, and adds it to the user PATH without admin rights.
- `scripts/install.sh` points MSYS/MINGW/CYGWIN shells to `install.ps1`. It also verifies a prebuilt binary runs before installing it, and falls back to a source build if it cannot.
- Fixed: the generated rust-everywhere helper no longer reports a pass without running the original check; it always runs the script and returns its exit code.
- Fixed: `migrate --to macos-arm64` now rewrites Intel macOS runners to `macos-14` (it previously made no edits), and prints why when there is nothing to change.
- Fixed: ARM64 migration savings are computed once and match across breakdown, migrate table and JSON (`arm64_migration_monthly_savings_usd`).
- Runner matrix: removed the `macos-14` leg, which GitHub rejects as unsupported.
