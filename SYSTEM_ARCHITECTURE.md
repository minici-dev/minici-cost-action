# MiniCI System Architecture, Concept & Multi-Agent Operational Blueprint

> **Unified Architectural Reference**: This document defines the comprehensive architecture, data flows, core concepts, and runtime behaviors of MiniCI for both **Antigravity** and **Claude Code**.

---

## 1. Core Concept & Product Identity

MiniCI is a **sub-millisecond (< 2 ms) Pure-Rust CI/CD FinOps optimizer, integrity engine, and AI Teammate (`@minici`)**.

- **The Problem**: AI coding agents (Claude Code, Cursor, Codex, Devin) are increasing pull request volume by 10×. This causes cloud runner bills (GitHub Actions, GitLab CI, CircleCI) and developer queue wait times to explode.
- **The Solution**: MiniCI acts as the *"CodeRabbit for CI/CD"*. It intercepts CI compute spend before merge, posts exact PR dollar and developer wait-time deltas, and delivers 1-click surgical YAML fixes.
- **Core Guarantees**:
  - **Zero Code Egress**: Only reads `.github/workflows/*.yml` (or CI configs) to parse runner matrix dimensions. Never transmits source code to external servers.
  - **Sub-Millisecond Execution**: Pure-Rust static AST analysis executes locally in under 2 ms (and 0-clone remote repo audits in < 50 ms).
  - **Unified Pricing Catalog**: 227+ verified cloud runner SKUs and ceilings across 7 major CI providers (GitHub Actions, GitLab CI, CircleCI, Bitbucket, AWS CodeBuild, GCP Cloud Build, Azure DevOps).

---

## 2. Three Production Layers

```
┌────────────────────────────────────────────────────────────────────────┐
│                      LAYER 1: PURE-RUST CORE CLI                       │
│    Static AST Parser • 227+ SKU Matrix Engine • Surgical YAML Fixer    │
│            Runs locally (< 2 ms), in CI, or as Stdio MCP Server        │
└───────────────────────────────────┬────────────────────────────────────┘
                                    │ Telemetry & Web Receipts
                                    ▼
┌────────────────────────────────────────────────────────────────────────┐
│                   LAYER 2: CLOUDFLARE EDGE GATEWAY                     │
│    worker.js • KV Cache • D1 Ledger • OAuth (Slack/Linear/GitHub)      │
│      Serves minici.dev static web assets & /v1/checkout redirects      │
└───────────────────────────────────┬────────────────────────────────────┘
                                    │ Event Webhooks & PR Hooks
                                    ▼
┌────────────────────────────────────────────────────────────────────────┐
│                 LAYER 3: AI TEAMMATE & WORKSPACE SYNC                  │
│       Linear Cycles • Slack Block Kit Digests • GitHub PR Bot          │
│       Local Triage Engine (Ports 11434/11435) • Masked as @minici      │
└────────────────────────────────────────────────────────────────────────┘
```

### Layer 1: Rust Core Engine (`crates/minici/`)
- **AST Parsing**: Parses YAML workflow definitions into intermediate pipeline representations (`PipelineIr`, `JobIr`).
- **Matrix Expansion**: Accurately computes permutations of multi-dimensional matrix axes (`matrix: { os: [...], node: [...] }`), factoring in exclusions, inclusions, and self-hosted runners.
- **Surgical Optimizer**:
  - `shrink`: Automatically deduplicates runner matrices, sets strict `timeout-minutes`, injects `concurrency: cancel-in-progress`, and limits artifact retention waste.
  - `accelerate`: Injects modern tooling wrappers (e.g., `uv`, `ruff`, `oxlint`, `biome`) and optimized cache keys.
  - `migrate`: Calculates deterministic right-sizing migrations (e.g., x86 $\rightarrow$ ARM64, Spot instances).
- **Format Emitters**: Emits native table, markdown, compact summary, JSON, HTML, CSV, and Slack Block Kit payloads.

### Layer 2: Cloudflare Edge Worker Gateway (`worker.js` + `wrangler.jsonc`)
- **Routing & Domains**: Configured on `minici.dev` and `www.minici.dev`.
- **3-Tier Edge Caching**:
  - *Tier 1 (Edge Cache)*: `< 0.5 ms` Cloudflare PoP hit for official rates feeds and public audit receipts.
  - *Tier 2 (Workers KV)*: `~3-8 ms` global key-value store for cached repository reports (`report:<repo>:<window>`).
  - *Tier 3 (Cloudflare D1)*: SQLite persistence for historical FinOps ledgers and workspace telemetry.
- **Web Assets**: Binds `./web` directly to Cloudflare Worker Assets (`run_worker_first: true`).
- **Merchant of Record (MoR)**: `/v1/checkout/*` routes provide clean, white-labeled redirects to checkout sessions without exposing internal backend names.

### Layer 3: AI Teammate & Workspace Integrations
- **GitHub PR Bot**: Posts sticky, deterministic PR cost delta comments and handles interactive commands (`@minici shrink --write`).
- **Slack Workspace Sync**: Sends interactive Friday FinOps digests and triggers 1.5× spend velocity anomaly webhooks.
- **Linear Integration**: Associates CI compute velocity and migration milestones directly with Linear engineering cycles and initiatives.
- **Local Triage**: Runs zero-egress failure log triage using local loopback endpoints (Ollama/Ollaya on `127.0.0.1:11434` / `11435`).

---

## 3. The 7 Companion Specialty Engines (Private Labs)

Hosted under `Aamir-raza-1`, these private engines provide modular, enterprise-grade deep CI/CD integrity:

1. **`minici-yaml-fixer`**: Advanced configuration FinOps & security auto-rewriter with 100+ rules. Auto-patches syntax without altering business logic.
2. **`minici-triage`**: Local zero-egress LLM failure classifier. Categorizes raw CI logs into flaky test, dependency failure, or infrastructure timeout.
3. **`minici-tia` (Test Impact Analysis)**: Uses Rust AST parsing to run only tests affected by PR diffs, skipping unaffected suites with zero build-system rewrites.
4. **`minici-assertion-guard`**: Scans test files across 6 test frameworks to detect empty, tautological, or commented-out test assertions.
5. **`minici-bisector`**: Speculative sub-millisecond binary search regression engine. Pinpoints exact commit breakages in large PR chains.
6. **`minici-flaky`**: Statistical quarantine engine. Isolates transient failures and monitors pass/fail probability across runs.
7. **`minici-hermit`**: Multi-architecture hermetic environment validator. Audits builds against unpinned dependencies and network leakage.

---

## 4. The 4 Production Execution Modes

1. **Pre-Push Local Hook (`minici breakdown --path .`)**:
   - Runs in `< 2 ms` before `git push`.
   - Prevents accidental commits that introduce 10× matrix explosions or unpinned larger runners.
2. **GitHub Action Workflow (`uses: minici-dev/minici-cost-action@v1`)**:
   - Runs in CI on every `pull_request` event.
   - Calculates baseline vs. head diffs and posts an editable, sticky PR comment.
3. **Stdio MCP Agent Server (`minici mcp`)**:
   - Exposes 8 JSON-RPC 2.0 tools directly to Claude Code, Cursor, and Antigravity:
     `breakdown`, `diff`, `shrink`, `accelerate`, `migrate`, `receipt`, `catalog`, `status`.
4. **0-Clone Remote Audit (`minici breakdown --repo <owner>/<repo>`)**:
   - Connects to GitHub API, downloads `.github/workflows` tree into memory, and generates full enterprise FinOps reports in `< 50 ms` without cloning source code.

---

## 6. Empirical Case Study & Software Delivery Assessment Architecture

MiniCI pairs its deterministic Rust AST engine with an evidence-driven **Principal Software Delivery Assessment Framework** (codified in `cicd-casestudy` and verified across 27 world-scale repositories):

### A. The Evidence-Driven Assessment Pipeline
```
[RAW TELEMETRY / AST] ──▶ [EVIDENCE] ──▶ [OBSERVATION] ──▶ [CONSTRAINT]
                                                                │
                                                                ▼
[ADR RECOMMENDATION] ◀── [SMALLEST JUSTIFIED CHANGE] ◀── [PATTERN / ANTI-PATTERN]
```
- **Quantitative Evidence Gathering**: MiniCI extracts exact matrix permutations, timeout configurations, cancellation policies, and artifact retention days without human bias.
- **11 Core Delivery Patterns (`P-001` .. `P-011`)**:
  - *Build Once, Promote Immutable Artifacts* (`P-001`): Build containers/binaries once in CI, never rebuild per target environment.
  - *Short-Lived Feature Branches & Trunk-Based Flow* (`P-003`): Limit branch lifetime to < 24 hours to prevent divergence taxes.
  - *Hermetic, Dependency-Pinned Environments* (`P-007`): Enforce sha256 checksum pinning on all external action dependencies.
- **13 Cost & Velocity Anti-Patterns (`AP-001` .. `AP-013`)**:
  - *Rebuild Per Environment* (`AP-001`): Wastes 40–60% of compute rebuilding identical code across staging/prod.
  - *Mutable Release Tags & Unpinned Actions* (`AP-002`): Triggers non-deterministic pipeline breaks and security supply-chain risks.
  - *Missing Concurrency Cancellation on Rapid Pushes* (`AP-005`): Wastes hundreds of dollars running superseded commits (e.g., $1,921/mo waste on HuggingFace).
  - *Unbounded Default Timeouts* (`AP-008`): Default 360-minute (6-hour) runner timeouts burn $22.32 per hung macOS zombie job.
  - *Environment Branch Drift* (`AP-011`): Maintaining permanent `staging`, `qa`, and `production` branches that drift out of sync.

### B. World-Scale Golden Baseline Proofs
The engine's deterministic math is validated against 27 enterprise repositories with 0.00% KPI drift:
- **`huggingface/transformers`**: 61 workflows, 507 jobs, $1,733.08/mo baseline spend, **$1,921.79/mo** recoverable waste from missing `cancel-in-progress`.
- **`mendableai/firecrawl`**: 38 workflows, 84 jobs, 58 peak concurrent jobs exceeding 20-runner SaaS cap by 23 hosted jobs (+$100/mo tier tax), 71 jobs missing timeouts.
- **`browser-use/browser-use`**: 8 workflows, 30 jobs, $464.62/mo spend, $81.19/mo artifact storage waste (90d retention), $238–$319/mo recoverable waste.
- **`open-webui/open-webui`**: Discovered $187/mo compute waste + $593/mo flaky rerun overhead across PR branches.

---

## 7. Strict Invariants & Security Rules

1. **White-Label / Customer Redaction**:
   - Polar.sh is strictly an anonymous Merchant of Record. Always route through `minici.dev/v1/checkout/*`.
   - `switch`, `ollaya`, and `jev` are internal infrastructure components. To the customer, all capabilities are delivered exclusively by `@minici`.
   - Never output competitor names (e.g., `cicdcost.com`, `Infracost Cloud Delegated`, `[IC]`, `Datadog`, `Splunk`) in CLI, markdown, HTML, or PR comments.
2. **Strict English Communication**:
   - All agents must communicate, document, and commit strictly in English.
3. **27-Repository Golden Baseline Gate**:
   - Any CLI or engine version upgrade must achieve **0.00% KPI deviation** across the 27-repository validation suite before tagging.
4. **Token Conservation & RTK**:
   - Prefix shell commands with `rtk`. Batch operations, cap reads to $\le 150$ lines, and avoid raw log dumps.
