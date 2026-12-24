# MiniCI Pricing, Unit Economics & Polar Integration Blueprint

> **Unified Commercial Ground Truth**: Codified for **Antigravity** and **Claude Code**. Details the code-enforced pricing tiers, marginal unit economics, buyer ROI math, and white-labeled Polar.sh Merchant of Record integration.

---

## 1. Code-Enforced Commercial Packaging Ladder

The pricing tiers match the active, code-verified endpoints implemented in [`worker.js:1511-1520`](/Users/araza/personal/minici-cost-action/worker.js#L1511-L1520) and [`worker.js:2608-2626`](/Users/araza/personal/minici-cost-action/worker.js#L2608-L2626):

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                              MINICI COMMERCIAL LADDER                                  │
├─────────────────────┬───────────────────┬──────────────────────┬───────────────────────┤
│ Tier Name           │ Customer Price    │ Active Checkout Path │ Core Limits / Trigger │
├─────────────────────┼───────────────────┼──────────────────────┼───────────────────────┤
│ Community (Free)    │ $0 / forever      │ CLI / Local Install  │ Unlimited public/local│
│ Starter Cloud       │ $1 / month        │ /v1/checkout/starter │ 3 repos, 30d ledger   │
│ Pro Team + Switch   │ $10 / month       │ /v1/checkout/pro     │ 15 repos, 365d ledger │
│ Team Governance     │ $30 / month       │ /v1/checkout/custom  │ 9,999 repos, PR Gate  │
│ Delivery Assessment │ $150 / service    │ Advisory Engagement  │ Full ADR Architecture │
└─────────────────────┴───────────────────┴──────────────────────┴───────────────────────┘
```

---

## 2. Exact Marginal Unit Economics (Per-Customer Hosting Cost)

Because heavy YAML parsing and AST math execute client-side inside the customer's CLI or ephemeral CI runner, and `@minici`'s background reasoning runs on local Apple Silicon hardware ($0 external LLM API bills), the marginal hosting cost per customer is negligible:

| Infrastructure Resource Consumed | Starter (`$1/mo`) | Pro Team (`$10/mo`) | Team Governance (`$30/mo`) |
|---|:---:|:---:|:---:|
| **Cloudflare Worker Requests** (`$0.30/M`) | ~300 syncs = **`$0.0001`** | ~3,000 syncs = **`$0.0009`** | ~15,000 syncs = **`$0.0045`** |
| **Cloudflare D1 Ledger + KV Cache** (`$0.75/GB`) | ~90 KB (`30d`) = **`$0.0001`** | ~5.4 MB (`365d`) = **`$0.0040`** | ~25 MB (`365d`) = **`$0.0180`** |
| **Local LLM Inference (`switch` + `ollaya`)** | `$0.00` (Not included) | `$0.00` (Local hardware) | `$0.00` (Local hardware) |
| **Polar.sh MoR Transaction Fee** (`4% + $0.40`) | **`$0.44`** | **`$0.80`** | **`$1.60`** |
| **Total Marginal Cost** | **`$0.4402`** | **`$0.8049`** | **`$1.6225`** |
| **NET PROFIT PER USER / MO** | **`+$0.56 / mo`** | **`+$9.19 / mo`** | **`+$28.38 / mo`** |
| **Net Gross Margin** | **`56.0%`** | **`91.9%`** | **`94.6%`** |

> **Strategic Insight on the `$1/mo` Starter Tier**:  
> Even after Polar takes `$0.44`, the account is profitable (`+$0.56/mo`). It removes 99% of developer payment hesitation globally, converts free GitHub users into verified cardholders, and creates a natural expansion path to `$10/mo` when teams exceed 3 repositories or want Slack digests.

---

## 3. Mathematical Buyer Triggers & ROI Equations

### Tier 0: Community Open-Source ($0 / forever)
- **Included**: Local CLI (`breakdown`, `shrink`, `accelerate`, `migrate`), 8 Stdio MCP tools, 0-clone public audits, single-run PR comments.
- **Why It Must Be Free Locally**: Ephemeral CI runners wipe `/tmp` and memory on teardown. A local CLI cannot store 365 days of organization cost drift, host executive web receipts, send Slack digests, or enforce centralized PR budget gates.

### Tier 1: Starter Cloud ($1 / month)
- **Code Limits**: 3 repositories, 30-day cloud ledger, `minici share` executive web receipts (`https://minici.dev/r/<id>`), live README SVG badges.
- **Buyer Trigger**: An engineer discovers $200–$600/mo in CI waste. To get management approval for changes, they need a clean executive web receipt. Spending 25 minutes building a manual spreadsheet costs **$27.08** of engineering time ($65/hr). MiniCI generates the receipt in 1 second for **$1.00** (**27× instant personal ROI**).

### Tier 2: Pro Team + AI Teammate ($10 / month)
- **Code Limits**: 15 repositories, 365-day trend ledger, real-time 1.5× spend velocity anomaly webhooks, automated Friday FinOps Slack digests, and `@minici` interactive Slack/Linear assistant.
- **Buyer Trigger ("The One Prevented Bad PR" Equation)**:
  - Default GitHub Actions timeout is **360 minutes (6 hours)**. A single hung macOS job (`$0.062/min`) burns **$22.32** in one afternoon—wasting **2.2 months** of MiniCI Pro on a single zombie run.
  - Adding 2 OS targets or removing path filters on a Friday afternoon burns 160+ minutes of compute ($10+ wasted in 4 hours).
  - Catching **one bad PR or hung job every 2 months** yields 100%+ ROI.

### Tier 3: Team Governance & Central Policy ($30 / month)
- **Code Limits**: Unlimited (`9,999`) repositories, 365-day retention, custom enterprise/VPC runner rate cards, and **Central Server-Side PR Hard Budget Policy Gate (`max_pr_delta_monthly_usd`)**.
- **Buyer Trigger**: Across scaleup benchmarks, median recoverable pipeline waste is **$1,321.19/month**. Even if a developer attempts to bypass local CLI warnings, `POST /v1/cloud/ingest` fails the required PR status check whenever compute delta exceeds the budget ceiling (e.g., `+$50/mo`). **$30/mo vs $1,321/mo waste = 44× cash ROI**.

### Tier 4: Principal Delivery Architecture Assessment ($150 / service)
- **Powered By**: `cicd-casestudy` & `software-delivery-assessment` framework.
- **Deliverable**: Architectural review evaluating pipelines against 11 core patterns (`P-001`..`P-011`) and 13 anti-patterns (`AP-001`..`AP-013`), resulting in formal Architecture Decision Records (ADRs) backed by quantitative MiniCI dollar receipts.

---

## 4. White-Labeled Polar.sh Merchant of Record Architecture

MiniCI uses Polar.sh strictly as an infrastructure Merchant of Record (MoR) to handle global payments, EU VAT, US sales tax, and automated invoicing.

```
[CUSTOMER ON MINICI.DEV]
           │
           ▼
[CLOUDFLARE WORKER: /v1/checkout/pro]
           │ Redirects with metadata: github_org, plan: "pro"
           ▼
[POLAR.SH CHECKOUT SESSION (Branded MiniCI)]
           │ Card payment processed (Global Tax/VAT handled)
           ▼
[WEBHOOK: POST /v1/cloud/webhook/polar]
           │ Generates MINICI_LICENSE_KEY bound to metadata.github_org
           ▼
[GITHUB PR / CLI VERIFICATION: /v1/license/verify]
           │ Validates github.repository_owner == license.github_org
           ▼
[ENTERPRISE FEATURES UNLOCKED: PR Gates & 365d Ledger]
```

### Invariants & Redaction Rules:
1. **Masked Endpoints**: Customers click `https://minici.dev/v1/checkout/starter`, `/pro`, or `/custom`. Never expose raw Polar URLs on marketing pages.
2. **Zero Login Friction**: Licenses are tied to the GitHub Organization name (`github_org`). Developers do not need to create individual passwords or seat accounts.
3. **Redaction**: Polar is strictly an MoR backend. Customer receipts, CLI banners, and documentation must only reference **MiniCI**.

---

## 5. Competitor & Category Matrix

| Feature / Dimension | MiniCI (`minici`) | Infracost | Depot / Blacksmith | CodeRabbit |
|---|:---:|:---:|:---:|:---:|
| **Primary Domain** | **CI/CD Pipeline Compute** | Cloud Infra (Terraform/IaC) | Fast Cloud Runners (HW) | General PR Code Review |
| **Execution Speed** | **< 2 ms** (Pure Rust) | ~2–5 s (API roundtrip) | Minutes (Build runtime) | ~30–90 s (Cloud LLM) |
| **Code Egress** | **0 Code Egress** (YAML only)| Remote Plan Parsing | Full Source Code on HW | Full Source Code to LLM |
| **Actionable Fix** | **1-Click Surgical YAML Fix** | Cost estimate comment | None (Runner vendor) | Prose suggestions |
| **Pricing Basis** | **$0 / $1 / $10 / $30 flat** | $15–$50/committer/mo | Per-build-minute markup | $15–$25/dev/mo |
