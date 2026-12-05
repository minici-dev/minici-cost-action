# MiniCI Optimization Engine Validation

Fixtures and per-unit assertions are committed under `crates/minici/tests/fixtures/opt_engines/`.

| Unit | Scenario | Status |
|---|---|---|
| M1 | ARM64-compatible runner migration | PASS |
| M2 | x86-pinned ARM64 safety rejection | PASS |
| M3 | OpenClaw local clone versus live repository | INCONCLUSIVE |
| A1 | Python uv and Ruff transformation | PASS |
| A2 | Biome and cargo-nextest transformation | PASS |
| A3 | Already-accelerated workflow idempotence | PASS |
| A4 | Rust-everywhere conversion and compilation | PASS |
| S1 | Shrink preview and shadow diff | PASS |
| S2 | Shrink apply, preservation, and cost comparison | PASS |

## Assertions and observations

### M1: ARM64-compatible runner migration

- Status: **PASS**
- Command: `minici migrate --path crates/minici/tests/fixtures/opt_engines/M1 --to github-arm64 --format json`
- ARM64 monthly savings $1.73; shadow compute delta $-1.73
- Cross-provider 5-layer TCO receipt present: MORE EXPENSIVE; payback 0.0 months.
- Runner-only ARM64 migration does not emit provider-switching TCO; separate cross-provider migration does.

### M2: x86-pinned ARM64 safety rejection

- Status: **PASS**
- Command: `minici migrate --path crates/minici/tests/fixtures/opt_engines/M2 --to github-arm64 --format json`
- No migration edit; linux/amd64 pin remains untouched.
- CLI receipt has no structured blocker/rejection reason; rejection is inferred from no edit.

### M3: OpenClaw local clone versus live repository

- Status: **INCONCLUSIVE**
- Command: `minici migrate --repo openclaw/openclaw --to github-arm64 --format json`
- Live workflow fetch: 134 YAML files.
- The fetched live workflow snapshot replay matches its remote migration receipt.
- local clone cd3ff91a4f02 differs from GitHub HEAD 73e195a4cf82; local clone uses live_telemetry telemetry (16.0 observed monthly runs), while the remote preview uses default workload assumptions; exact comparison is INCONCLUSIVE.
- Base compute local=3.56, live=4847.38; verdicts identical=False.

### A1: Python uv and Ruff transformation

- Status: **PASS**
- Command: `minici accelerate --path <isolated A1 copy> --apply --format json`
- uv/Ruff replacements applied; pytest preserved; output YAML parses.
- Ruff is not version-pinned by the current transformer or a MiniCI version catalog.

### A2: Biome and cargo-nextest transformation

- Status: **PASS**
- Command: `minici accelerate --path <isolated A2 copy> --apply --format json`
- Separate Biome lint/format and cargo-nextest replacements applied; doctest and install steps preserved.
- Biome uses an unpinned npm package; nextest installer action is not pinned to a release tag.

### A3: Already-accelerated workflow idempotence

- Status: **PASS**
- Command: `minici accelerate --path crates/minici/tests/fixtures/opt_engines/A3 --format json`
- No Rust-tool replacement rules were emitted; existing workflow was not modified.
- Non-Rust guardrail edits may still be proposed: [].

### A4: Rust-everywhere conversion and compilation

- Status: **PASS**
- Command: `minici accelerate --path <isolated A4 copy> --apply --rust-everywhere --format json`
- Rust crate emitted, workflow rewritten, YAML parsed, and generated crate cargo check passed.

### S1: Shrink preview and shadow diff

- Status: **PASS**
- Command: `minici shrink --path crates/minici/tests/fixtures/opt_engines/S1 --format json`
- Preview emitted 5 edits and a shadow DiffReport; source fixture stayed unchanged.
- Duplicate npm test steps remain (2); no dedup rule is implemented.
- The current shrink engine does not add docs-only path filters.

### S2: Shrink apply, preservation, and cost comparison

- Status: **PASS**
- Command: `minici shrink --path <isolated S2 copy> --apply --format json`
- Applied changes are isolated, Git diff is nonempty, YAML parses, and required test commands remain.
- Shadow monthly compute base/head/delta: 18.19/15.59/-2.6.
- Breakdown per-run compute before/after: 0.042/0.036.
- Post-apply compute decreased from $0.042 to $0.036 per run.

## Validation scope limits

- GitHub Actions schema validation: available: /opt/homebrew/bin/actionlint
- `act` execution: not run (act is not installed)
- Tool-version pinning: current Rust tool replacements do not define a curated Ruff/Biome/nextest version catalog.
- Shrink does not currently remove duplicate steps or add docs-only path filters.
- Provider-switching TCO is not emitted for same-provider ARM64 runner migrations.

- Total units: 9
- Passed: 8
- Failed: 0
- Inconclusive: 1
- Blocked: 0
