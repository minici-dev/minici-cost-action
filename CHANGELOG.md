# Changelog

All notable changes to MiniCI are documented here. Format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [0.9.3] - 2026-11-24

### Breaking

- **GitHub Action input renamed:** `cloud-api-url` is now `api-url`. Update
  any workflow that set `cloud-api-url`. The default now points at the
  canonical host `https://minici.dev`.
- **Single canonical host:** all public endpoints (site, API, report cache,
  sitemap, plugin manifests) use `https://minici.dev`. Set `MINICI_API_URL`
  (or the action's `api-url` input) to override. `MINICI_CLOUD_URL` is still
  honored.
- **Removed internal-only tooling:** `scripts/qa_closed_loop.sh` (and its
  workflow step) and `tools/founder_jev_ab_benchmark.py` are gone.

### Changed

- **Pricing verified against official vendor docs** (`pricing/*.json`,
  `verified_at` 2026-11-24). Source snapshots live in `docs/pricing-sources/`.
  - GitHub Actions: Windows minute multiplier 2x → 1.67x; macOS 10x → 10.33x.
    Cost estimates for Windows and macOS runners change accordingly.
  - GitHub Actions: added standard Windows arm64 2-core SKU ($0.010/min)
    and expressed included compute as official dollar amounts.
  - Bitbucket Pipelines: Standard $3.65 and Premium $8 per user/month
    (previously $3.30 and $6.60).
  - GitLab: `source_url` points at the current compute-minutes page.
- **Help text:** top-level and per-command descriptions rewritten in plain
  language. Per-command options documented for `login`, `share`,
  `cloud-sync`, `mcp`, `self-update`, and `launch-pack`. `migrate --to`
  lists its targets. No flags or commands were renamed.
- **Workflow hardening:** `actions/checkout`, `upload-artifact`, and
  `download-artifact` are pinned to verified v4 SHAs. The `workflow_dispatch`
  tag is passed via `env` instead of being interpolated into the script.
- **Configurable endpoints:** `REPORT_CACHE_BASE_URL` and `MINICI_CHECKOUT_URL`
  override the report-cache base URL and Polar checkout link. Defaults are
  unchanged.
- **Identifier scrub:** personal and internal names removed from code strings,
  footers, JSON-LD, and SECURITY/SUPPORT contacts. Contacts now point at GitHub
  Issues and private vulnerability reporting. Wire identifiers
  (`/v1/systemone`, `MINICI_SYSTEMONE_URL`, `jev_*` keys) are unchanged.
- **Security:** `web/.well-known/security.txt` added, pointing at GitHub
  Security Advisories.

### Added

- Per-platform CI fixtures under `tests/fixtures/ci/` for all seven supported
  platforms, plus `docs/ci/<platform>.md` snippets for offline breakdown and
  shrink.
- Regression test for Bitbucket anchored `definitions:` pipelines.

### Fixed

- **Bitbucket job count:** steps declared under top-level `definitions:`
  (often YAML anchors) were counted as pipeline steps, inflating job count
  and cost estimates. Only `pipelines:` entries are counted now.
- **Free-tier pool test:** aligned with the official macOS multiplier (10.33x).
