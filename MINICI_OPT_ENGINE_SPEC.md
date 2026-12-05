# MiniCI Optimization Engines Validation Spec: `migrate`, `accelerate`, and `shrink`

## 1. Objective

Validate the intelligence, safety guards, version verification, and functional correctness of MiniCI's three workflow transformation engines—**`migrate`**, **`accelerate`**, and **`shrink`**—across both **Local Clones** and **Live GitHub Repositories**, recording each test unit with **Asciinema**.

Before generating test fixtures, **read the source code** for `migrate`, `accelerate`, and `shrink` in this repository to extract:

- The exact compatibility rules, blockers, and scoring heuristics used by `migrate` (especially x86_64 -> ARM64 detection and 7x7 cross-provider runner mapping).
- The exact curated catalog of Rust replacement tools, version checks, and language mappings used by `accelerate`.
- The exact optimization rules, best-practice transforms, and shadow `DiffReport` validation logic used by `shrink`.

---

## 2. Test Fixture Design (Controlled Edge Cases + Real Open-Source Repos)

Create a dedicated fixture suite inside `./test_artifacts/opt_fixtures/` alongside the real `openclaw/openclaw` clone so we test **both positive matches and safety-guard rejections**:

### A. `migrate` Test Fixtures (ARM64 Compatibility & Cross-Runner TCO)

1. **Fixture M1 (`arm64_compatible.yml`):** Standard interpreted/portable workflow (Python/Node/Go with multi-arch Docker actions) running on `ubuntu-latest` (x86_64).
   - **Expected:** `migrate` detects zero x86-only blockers, marks **ARM64 compatible**, recommends ARM64 or lower-cost same-arch Ubuntu runner, and computes positive 5-Layer Switching TCO savings.
2. **Fixture M2 (`x86_locked_incompatible.yml`):** Workflow containing explicit x86_64-only constraints (e.g., hardcoded `linux/amd64` binary download URLs, x86-only apt packages, or Windows/macOS-specific steps).
   - **Expected:** `migrate` intelligence flags the x86/OS incompatibility instead of blindly recommending ARM64, proving it protects customer builds from breaking.
3. **Real Repo Check (`openclaw/openclaw` local vs. live):** Run `minici migrate` on both local path and `--repo openclaw/openclaw` and verify identical TCO and compatibility verdicts.

### B. `accelerate` Test Fixtures (Multi-Language Rust Tool Replacements & Version Checks)

1. **Fixture A1 (`legacy_python.yml`):** Uses `pip install`, `flake8`/`black`, and `pytest` without `uv` or `ruff`.
   - **Expected:** `accelerate` detects missing Rust tools, proposes exact swaps to **`uv`** and **`ruff`** with verified pinned versions from MiniCI's catalog, and preserves test/lint semantics.
2. **Fixture A2 (`legacy_js_rust.yml`):** Uses `npm install`, `eslint`, `prettier`, and `cargo test`.
   - **Expected:** `accelerate` proposes **`biome`** and **`cargo-nextest`** (plus any configured Rust accelerators in source code) with verified versions.
3. **Fixture A3 (`already_accelerated.yml`):** Workflow already using `uv`, `ruff`, `biome`, and `nextest`.
   - **Expected:** `accelerate` recognizes tools are already present (no redundant/broken duplicate steps injected).
4. **Functional Dry-Run / Act / YAML Validation:** Parse every generated workflow with YAML syntax + GitHub Actions schema checks (and `act` if installed locally) to confirm the accelerated YAML is 100% valid and executable.

### C. `shrink` Test Fixtures (Best-Practice Compression & Shadow `DiffReport`)

1. **Fixture S1 (`bloated_workflow.yml`):** Intentionally unoptimized workflow missing:
   - `concurrency:` cancel-in-progress group
   - Dependency caching (`actions/cache` or setup-node/python cache)
   - `actions/checkout` shallow fetch (`fetch-depth: 1`)
   - `paths` / `paths-ignore` filters on docs-only changes
   - Redundant/duplicate build steps
   - **Expected:** `shrink` applies all best-practice rules, emits a verified shadow `DiffReport` showing exact minute/cost reduction, and produces valid YAML that passes structural and functional checks without dropping required test steps.
2. **Apply & Revert Isolation Test:** Copy `./test_artifacts/repos/openclaw` to `./test_artifacts/sandbox_shrink/`, run `minici shrink --apply` (using the exact apply flag defined in source code), verify `git diff` shows clean, valid workflow edits, and confirm `minici breakdown` reports lower CI cost post-shrink.

---

## 3. Execution & Asciinema Recording Standard

For every unit (`M1..M3`, `A1..A4`, `S1..S2`), generate `./test_artifacts/run_opt_<ID>.sh`:

```bash
asciinema rec --overwrite --cols 115 --rows 34 \
  -t "MiniCI Opt <ID>: <Engine & Scenario>" \
  -c "./test_artifacts/exec_opt_<ID>.sh" \
  ./test_artifacts/casts/opt_<ID>.cast
```

Inside `exec_opt_<ID>.sh`:

- Display the input workflow snippet and the `minici` command being run.
- Execute `minici migrate` / `accelerate` / `shrink` (testing both `--format table` and `--format json` where supported).
- Run automated assertions verifying:
  - **Intelligence check:** `migrate` blocks x86-locked workflows from ARM64; `accelerate` verifies tool versions and skips already-accelerated steps; `shrink` preserves required job steps while applying best practices.
  - **Validity check:** Generated YAML parses cleanly with zero syntax errors.
- Print `[PASS]` or `[FAIL]` with extracted savings/compatibility metrics.

Log all results in `./test_artifacts/OPT_ENGINE_REPORT.md`.

---

## 4. Phased Execution for Copilot

- **Phase 1:** Inspect the source code of `migrate`, `accelerate`, and `shrink` in this repo, list the exact rules, Rust tool versions, and flags implemented in code, and confirm the test matrix.
- **Phase 2:** Generate `./test_artifacts/opt_fixtures/*.yml` and all `./test_artifacts/run_opt_*.sh` scripts.
- **Phase 3:** Execute all `migrate`, `accelerate`, and `shrink` units sequentially, record the `.cast` videos, verify YAML validity and TCO/savings math, and output `./test_artifacts/OPT_ENGINE_REPORT.md`.

---

### How to Run This Next

1. Save this file as **`MINICI_OPT_ENGINE_SPEC.md`** in your project root folder.
2. In VS Code Copilot Chat (`Cmd + Option + I`), run:
   > `@workspace Read #file:MINICI_OPT_ENGINE_SPEC.md and execute Phase 1. Inspect the source code for migrate, accelerate, and shrink so our test fixtures match the exact ARM64 checks, Rust tool version rules, and shrink best-practice transforms implemented in my code.`
3. Once Copilot confirms the rules from your source code, tell it to run **Phase 2** and **Phase 3** so you get dedicated Asciinema videos proving `migrate`, `accelerate`, and `shrink` work safely on both controlled edge cases and live repos.
