# MiniCI Source-Driven Exhaustive CLI & Parameter Verification Specification

## 1. Agent Role & Core Directive
You are an autonomous QA Architect and Systems Engineer. **Do NOT use hardcoded assumptions or fixed test sets.**
Your mandate is to:
1. **Read the MiniCI source code in this workspace first** (CLI parser, command definitions, flag handlers, telemetry/live-sync modules, and existing sample `.cast`/video recordings) to build an exact, code-verified map of **every subcommand, flag, parameter type, allowed enum value, and default behavior**.
2. **Use a single primary benchmark repository (`openclaw/openclaw`)** in two paired modes—**Local Clone** (`./test_artifacts/repos/openclaw`) and **Live Remote** (`openclaw/openclaw` / `https://github.com/openclaw/openclaw`)—to execute an exhaustive **unit-by-unit test suite** across **ALL 19 commands** and **every flag + parameter value combination**.
3. **Verify actual behavior against source-code expectations** (exit codes, stdout/stderr structure, file artifacts, JSON schemas, live API/cache behavior, and default vs. overridden parameter math) and record an **Asciinema `.cast` video** for every test unit.

---

## 2. Phase 1: Source Code & Sample Audit (Mandatory Before Writing Tests)
Before generating any test script, inspect the codebase and extract:
1. **Sample Recording Style:** Locate any existing `.cast` or video files in the workspace. Extract terminal dimensions (`cols`, `rows`), prompt style, and pacing so new recordings match seamlessly.
2. **Complete Command & Flag AST/Schema:** Scan all CLI definitions in the source code for:
   - `breakdown`, `diff`, `comment`, `permissions`, `sync`, `shrink`, `accelerate`, `migrate`, `ask`, `catalog`, `cloud-price`, `telemetry`, `mcp`, `self-update`, `init-hooks`, `login`, `share`, `cloud-sync`, `launch-pack`
   - For **every command**, list:
     - All positional arguments and flags (`--flag`, `-short`).
     - Parameter types (`string`, `integer`, `float`, `path`, `url`, `enum`, `boolean`).
     - Default values defined in code vs. explicit override values.
     - Network/Auth requirements (offline/local, unauthenticated GitHub API, `GITHUB_TOKEN`, Polar.sh license key, cloud endpoints).
3. Output a **Code-Verified Command & Parameter Matrix** detailing every unit to be tested.

---

## 3. Target Setup (Single Primary Target: Local vs. Live)
Initialize `./test_artifacts/` (add to `.gitignore`):
- `./test_artifacts/repos/openclaw` — Full or shallow clone of `https://github.com/openclaw/openclaw.git` (plus a test branch `test-pr-branch` with a modified `.github/workflows/*.yml` file so `diff`, `comment`, `shrink`, `accelerate`, and `migrate` can be tested against real workflow deltas).
- `./test_artifacts/casts/` — Individual `.cast` files (`unit_<cmd>_<case>.cast`).
- `./test_artifacts/out/` — Generated files (`--report`, `--out-file`, `.minici/telemetry.lock.json`, CSV exports, hook files).

---

## 4. Universal Parameter & Flag Verification Rules
For **every command** discovered in Phase 1, generate unit tests covering these 4 dimensions:

### Dimension 1: Default Execution (Zero-Flag Baseline)
- Run `<cmd>` with minimal/default arguments against `./test_artifacts/repos/openclaw`.
- **Verify:** Default parameter values from source code are applied (e.g., default tier `auto`, default PRs/week `25`, default dev hourly rate `65`, default format `table`).

### Dimension 2: Local vs. Live Sync & Cache Verification
- Compare local path execution (`--path ./test_artifacts/repos/openclaw`) against live remote execution (`--repo openclaw/openclaw`, `--live`, `--refresh`).
- **Verify:**
  - `--refresh` bypasses/updates cached workflow files.
  - `--live` fetches real GitHub Actions run/job telemetry (gracefully handles rate limits or uses `GITHUB_TOKEN` if present in env).
  - `sync` writes/updates `.minici/telemetry.lock.json` and respects ETag/CSV inputs.

### Dimension 3: Explicit Parameter & Enum Value Sweeps
For every flag that takes a value, test **explicit valid values** and confirm the output reflects the exact parameter change:
- **Enum flags:** Test *every* valid option defined in source code (e.g., `--format table|markdown|json|html|csv`, `--tier auto|free|pro|team|enterprise|paid`, cloud providers `aws|gcp|azure`, CI vendors).
- **Numeric flags:** Test boundary and custom values (e.g., `--prs-per-week 100`, `--pushes-per-pr 10`, `--dev-hourly-rate 0` vs `--dev-hourly-rate 150`) and mathematically confirm the output cost/wait-time scales accordingly.
- **File/Output flags:** Test `--report` with every supported extension (`.html`, `.json`, `.md`, `.csv`), `--out-file`, and `--billing-csv` (generate a small valid sample CSV fixture based on the parser's expected columns in source code).
- **Boolean/Modifier flags:** Test `--compact` (verify JSON output is valid JSON and `< 2048` bytes), `--all`, `--ascii` (verify zero non-ASCII bytes), `--quiet`/`-q`, `--benchmark`.

### Dimension 4: Full Subcommand Coverage (Beyond `breakdown`)
Generate dedicated unit tests for all remaining commands based on their exact source-code flags:
- **`diff`:** Compare `main` vs `test-pr-branch` in `./test_artifacts/repos/openclaw` (local) and compare two remote branches/repos (live), verifying cost & time deltas.
- **`comment`:** Render PR/MR/Slack comment output locally (`--dry-run` or stdout mode as defined in code) without posting externally unless configured.
- **`permissions`:** Run token & 108-attribute telemetry audit; verify output schema.
- **`sync`:** Test live GitHub Actions telemetry sync into `.minici/telemetry.lock.json` and billing CSV reconciliation.
- **`shrink`:** Generate workflow optimization suggestions + shadow `DiffReport` (test dry-run/preview mode first so source repo stays clean, or run on a sandbox copy for `--apply`).
- **`accelerate`:** Test Rust tool swap analysis (`uv`/`ruff`/`biome`/`nextest`) and scoped converter flags.
- **`migrate`:** Test cross-platform runner & 7x7 platform migration TCO evaluation across target platforms defined in code.
- **`ask`:** Test natural-language FinOps query routing with a concrete CI cost question against the target repo.
- **`catalog` & `cloud-price`:** Test catalog inspection/sync and live/region pricing resolution for AWS EC2, GCP GCE, and Azure VM flags (`--region`, `--live`, etc.).
- **`telemetry`:** Test normalized CSV export flags for GitLab CI / CircleCI / Bitbucket (verify auth/URL flag handling).
- **`mcp`:** Start the JSON-RPC 2.0 stdio MCP server in a subshell, send an `initialize` and `tools/list` JSON-RPC request via stdin, and verify all 8 tools are returned cleanly before terminating.
- **`init-hooks`:** Run inside an isolated temp git repo (`./test_artifacts/sandbox_hooks`) to verify installation of `PreToolUse`/`PostToolUse` hooks, `.mcp.json`, and GitHub Action files without polluting the main repo.
- **`self-update`, `login`, `share`, `cloud-sync`, `launch-pack`:** Inspect source code for safe/dry-run/verification flags (`--check`, `--verify`, local output generation for `launch-pack`) and test safely without mutating global binaries or leaking secrets.

---

## 5. Asciinema Recording & Self-Verification Script Standard
Every generated unit script `./test_artifacts/run_unit_<ID>.sh` must:
1. Record via `asciinema rec --overwrite --cols <SAMPLE_COLS> --rows <SAMPLE_ROWS> -t "<Unit ID>: <Command & Flags>" -c "./test_artifacts/exec_unit_<ID>.sh" ./test_artifacts/casts/unit_<ID>.cast`.
2. Inside `exec_unit_<ID>.sh`:
   - Display the exact `minici` command and the specific source-code behavior being verified.
   - Execute the command, capture stdout/stderr and exit code.
   - Run programmatic assertions (e.g., `jq` validation for JSON, byte-size check for `--compact`, ASCII check for `--ascii`, diff delta verification, file existence check).
   - Print `[PASS]` (with key verified metrics) or `[FAIL]` (with exact mismatch details).
3. Append results to `./test_artifacts/TEST_REPORT.md` including: `Unit ID`, `Command`, `Flags/Params Tested`, `Local vs Live Mode`, `Assertion Result`, and `.cast` file path.

---

## 6. Phased Execution Workflow
Execute strictly in 3 phases and ask for my approval after each phase:
- **Phase 1 (Code & Sample Discovery):** Read the entire MiniCI source code and existing sample recordings. Output the complete, code-accurate list of every subcommand, flag, parameter type, and default value, plus the proposed Unit Test Matrix.
- **Phase 2 (Fixture & Script Generation):** Create `./test_artifacts/setup_env.sh` (cloning `openclaw/openclaw`, creating `test-pr-branch`, generating valid sample billing CSV fixtures from the parser's schema) and generate all `./test_artifacts/run_unit_*.sh` scripts.
- **Phase 3 (Execution, Verification & Video Generation):** Run the scripts unit-by-unit, verify every parameter assertion, fix any test-harness issues, and produce `./test_artifacts/TEST_REPORT.md` alongside all `.cast` recordings.