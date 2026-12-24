# MiniCI Master Environment Registry & Multi-Agent Production Protocol

> **CRITICAL**: This document is the unified source of truth for **all AI agents** (Antigravity, Claude Code, Cursor, and CLI bots) operating on MiniCI. Never guess repository state, remote targets, or deployment methods. Always adhere to this protocol.

---

## 1. Multi-Surface System Inventory

| Component | Location / Namespace | Remote / Process Target | Status & Protocol |
|---|---|---|---|
| **Core Rust CLI & Action** | `/Users/araza/personal/minici-cost-action` | `https://github.com/minici-dev/minici-cost-action.git` (`main`) | Public, Version `0.9.8`, Protected `main` branch. |
| **Landing Page & Web Assets** | `minici-cost-action/web/` | Cloudflare Static Assets (`./web`) | Live at `https://minici.dev/`. Single source for landing page. |
| **Cloudflare Edge Worker API** | `minici-cost-action/worker.js` | Cloudflare Workers (`wrangler.jsonc`) | Custom domains: `minici.dev`, `www.minici.dev`. |
| **Cloudflare Deploy Tool** | `npx wrangler` (v4.177.0) | Account ID: `2900b0b6b1472784f80453b496311011` | Logged in (`raza.aamir01@gmail.com`). |
| **Local LLM Classifier (Ollama)** | `127.0.0.1:11434` | System PID `3170` | Local triage reasoning. |
| **Local Shim Service (Ollaya)** | `127.0.0.1:11435` | System PID `68784` (`/usr/local/bin/ollaya serve`) | Wire fixture and shim port. |
| **Jev-Ollaya Bridge** | `~/.local/bin/jev-ollaya-bridge.py` | System PID `85238` | Local routing bridge. |
| **Switch Core & Console** | `switch_core.main` + Desktop | PIDs `1928`, `96067`, `99057` + Postgres `16.14` | Local dev orchestrator. Redacted as `@minici` bot to users. |
| **Companion: yaml-fixer** | `/Users/araza/personal/minici-yaml-fixer` | `https://github.com/Aamir-raza-1/minici-yaml-fixer.git` | Private, clean on `main`. |
| **Companion: triage** | `/Users/araza/personal/minici-triage` | `https://github.com/Aamir-raza-1/minici-triage.git` | Private, clean on `main`. |
| **Companion: tia** | `/Users/araza/personal/minici-tia` | `https://github.com/Aamir-raza-1/minici-tia.git` | Private, clean on `main`. |
| **Companion: assertion-guard** | `/Users/araza/personal/minici-assertion-guard` | `https://github.com/Aamir-raza-1/minici-assertion-guard.git` | Private, clean on `main`. |
| **Companion: bisector** | `/Users/araza/personal/minici-bisector` | `https://github.com/Aamir-raza-1/minici-bisector.git` | Private, clean on `main`. |
| **Companion: flaky** | `/Users/araza/personal/minici-flaky` | `https://github.com/Aamir-raza-1/minici-flaky.git` | Private, clean on `main`. |
| **Companion: hermit** | `/Users/araza/personal/minici-hermit` | `https://github.com/Aamir-raza-1/minici-hermit.git` | Private, clean on `main`. |
| **Companion: suite** | `/Users/araza/personal/minici-suite` | `https://github.com/Aamir-raza-1/minici-suite.git` | Private, clean on `main`. |

---

## 2. Production Change Protocol

Whenever an agent touches any part of the stack, follow these steps in strict order:

### Phase A: Website Changes (`web/`)
1. Edit files inside `web/` (e.g., `web/index.html`).
2. Validate links, checkout routes (`/v1/checkout/*`), and mobile responsiveness.
3. Commit to `main`: `git commit -m "fix(web): <description>"`.
4. Deploy to production via Cloudflare:
   ```bash
   npx wrangler deploy
   ```
   *(Wrangler atomically uploads `./web` and updates `minici.dev` in < 2 seconds).*

### Phase B: Cloudflare Worker API Changes (`worker.js` & `wrangler.jsonc`)
1. Edit `worker.js` or `wrangler.jsonc`.
2. Test locally using `npx wrangler dev` if validating route handlers or KV/D1 shims.
3. Deploy to production:
   ```bash
   npx wrangler deploy
   ```

### Phase C: Core Rust CLI Changes (`crates/minici/`)
1. Edit source files in `crates/minici/src/`.
2. Verify formatting and unit tests:
   ```bash
   rtk cargo test --manifest-path crates/minici/Cargo.toml
   ```
3. **Mandatory 27-Repo Golden Baseline Gate**:
   ```bash
   bash scripts/validate_minici_cost_10_repos.sh
   python3 tools/verify_10_repos_all_modes.py
   ```
   *Requirement*: **0.00% KPI deviation** against `docs/GOLDEN_BASELINE_27_REPOS_KPI_AND_PERFORMANCE.md`.

### Phase D: Releases & Version Tagging
1. Bump version in `crates/minici/Cargo.toml` and update `CHANGELOG.md`.
2. Create and push annotated git tag:
   ```bash
   git tag -a v0.9.9 -m "release: v0.9.9"
   git push origin main --tags
   ```

---

## 3. Strict Operating Rules (Zero Exceptions)

1. **Strict English Only**: All commit messages, code comments, pull requests, docs, and agent responses must be strictly in English.
2. **Never Expose Internal Vendor / Backend Engines**:
   - Never mention `Polar` in customer-facing copy, receipts, or CLI outputs. Polar is strictly an anonymous background Merchant of Record accessed via `/v1/checkout/*`.
   - Never expose `switch`, `ollaya`, or `jev` to users. To the customer, the product is solely the `@minici` AI CI Teammate.
   - Never print competitor names or external delegation URLs (e.g., `cicdcost.com`, `Infracost Cloud Delegated`, `[IC]`, `Datadog`, `Splunk`) in CLI, markdown, or PR outputs.
3. **Branch Protection Enforcement**:
   - `main` branch has branch protection enabled: force-pushes (`allow_force_pushes: false`) and branch deletions (`allow_deletions: false`) are permanently disabled.
4. **Token-Saving, Headroom & Output Compression Policy (Strict)**:
   - **RTK (Rust Token Killer) Proxy**: Always prefix supported shell commands with `rtk` (e.g., `rtk git status`, `rtk git diff`, `rtk git log`, `rtk cargo test`, `rtk gh`, `rtk grep`, `rtk ls`, `rtk find`, `rtk test`, `rtk err`). RTK filters and deduplicates stdout/stderr to retain 100% signal while dropping costly noise. Re-run as `rtk bypass <cmd>` only when an elided output is strictly required.
   - **Context Headroom Awareness**: Leverage the 1M token headroom (`[1m]`) for deep architectural reasoning, but treat context as a finite, high-value workspace. Do not pollute the context window with raw dumps.
   - **Log Tailing & Output Truncation (No Raw Dumps)**: Never run raw `cat`, raw `find`, or unfiltered test/build commands. Always pipe or filter (`rtk test`, `rtk err`, or targeted line ranges) so only actionable errors and outcomes enter context.
   - **Targeted File Reads**: Read files using targeted line ranges (maximum 150 lines per read). Never read lockfiles (`package-lock.json`, `Cargo.lock`, `yarn.lock`), `node_modules`, `target/`, or `.wrangler/`.
   - **Batch Execution**: Chain dependent commands with `&&` and independent checks with `;` to execute multi-step operations in a single turn.
   - **Zero Quality Compromise**: Token optimization means high density and maximum signal-to-noise ratio—never skipping verification, omitting root causes, or skimping on safety gates.

