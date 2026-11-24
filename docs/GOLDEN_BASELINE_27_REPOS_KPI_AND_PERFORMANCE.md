# Locked 17-Repository Golden Baseline: KPIs, 24 Unified CI/CD Cost Models & 3-Mode Latency (`v0.9.0`)

**Locked Version:** `minici 0.9.0` (`tag: v0.9.0`)  
**Total Repositories Locked:** `17` (`7` Primary + `10` Fresh World-Scale OSS)  
**Execution Modes Verified on Every Repo:** `Mode 1: CLI` • `Mode 2: GitHub Action Workflow` • `Mode 3: MCP JSON-RPC 2.0 (7 Tools) + Shift-Left Hook`  
**Machine-Readable Companion Lock:** [`tests/golden_baseline_10_repos.json`](../tests/golden_baseline_10_repos.json)

## How to Re-Verify Zero Deviation in Future Sessions

```bash
# Run the 17-repository parallel verification gate (< 3s):
bash scripts/validate_minici_cost_10_repos.sh

# Or invoke the verifier directly:
python3 tools/verify_10_repos_all_modes.py
```

If any commit alters job expansion, 1-minute ceiling rounding, SKU pricing, or any of the 24 unified CI/CD cost models (`6` invoice components + `5` hidden payroll/pipeline models + `5` team-stage & pipeline-shape models + `4` multi-vendor calculator & stack intelligence models + `4` unit economics, anomaly/timeout, container registry & fleet SLA models) on any of the 17 repositories, `verify_10_repos_all_modes.py` exits non-zero and prints the exact field delta.

---

## Part 1: 7 Primary Repositories — Core KPIs & 3-Mode Performance

| Repository | Category | WF / Def / Exp Jobs | Billed Mins/Run | Gross Monthly Compute | Free-Tier Burn % | Monthly Dev Wait (`$65/hr`) | Engine (`ms`) | CLI (`ms`) | Workflow (`ms`) | MCP 4-RPC (`ms`) |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **`astral-sh/uv`** | Fresh OSS (Rust/Python Packaging) | `47` / `220` / `243` | `724.74m` | **`$323.71/mo`** | `2718.0%` | `$2,157.78/mo` (`24.01m`) | `25.57` | `30.54` | `29.71` | `448.34` |
| **`denoland/deno`** | Fresh OSS (JS/TS Runtime) | `11` / `51` / `162` | `1551.00m` | **`$10,109.35/mo`** | `85391.7%` | `$6,606.57/mo` (`35.21m`) | `15.56` | `19.55` | `18.96` | `2656.57` |
| **`ggml-org/llama.cpp`** | Fresh OSS (C++ LLM Inference) | `65` / `127` / `154` | `880.15m` | **`$3,367.06/mo`** | `23929.4%` | `$3,020.90/mo` (`18.3m`) | `19.05` | `23.11` | `21.47` | `1010.38` |
| **`immich-app/immich`** | Fresh OSS (Photo/Video Cloud) | `27` / `74` / `85` | `250.00m` | **`$983.13/mo`** | `6716.9%` | `$2,007.68/mo` (`10.7m`) | `8.44` | `12.88` | `10.89` | `918.03` |
| **`langgenius/dify`** | Fresh OSS (Agentic AI Platform) | `41` / `81` / `112` | `332.96m` | **`$306.13/mo`** | `954.0%` | `$2,523.67/mo` (`13.45m`) | `13.59` | `17.63` | `19.60` | `3033.45` |
| **`open-webui/open-webui`** | Fresh OSS (AI Web Interface) | `6` / `12` / `17` | `71.00m` | **`$179.31/mo`** | `1494.3%` | `$3,489.98/mo` (`18.6m`) | `2.68` | `6.38` | `5.32` | `802.37` |
| **`mendableai/firecrawl`** | Fresh OSS (AI Web Scraper) | `38` / `73` / `84` | `614.85m` | **`$1,916.45/mo`** | `1234.1%` | `$14,868.07/mo` (`79.24m`) | `9.72` | `13.42` | `15.53` | `437.63` |

### Part 1B: 7 Primary Repositories — 6 Core CI/CD Invoice Components (`$/mo`)

| Repository | C1: Rounding Tax | C2: Self-Hosted EC2 (`Spot $/mo`) | C3: Artifact (`90d` -> `S3 14d`) | C4: Parallelism Tax | C5: Log Profile (`External 90d`) | C6: Egress (`NAT Worst` -> `VPC+Cache`) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`astral-sh/uv`** | `$46.47` | `c5.4xlarge (16 vCPU / 32 GB)` (`$89.82`) | `$2.25` -> `$0.03` | `$510.00` | Rust / cargo test (0.6-2.0 MB/build) (`$0.00`) | `$181.22` -> `$8.63` |
| **`denoland/deno`** | `$399.62` | `c5.4xlarge (16 vCPU / 32 GB)` (`$3,128.65`) | `$237.68` -> `$2.66` | `$510.00` | Rust / cargo test (0.6-2.0 MB/build) (`$0.00`) | `$1,813.04` -> `$86.34` |
| **`ggml-org/llama.cpp`** | `$270.40` | `c5.4xlarge (16 vCPU / 32 GB)` (`$905.14`) | `$213.38` -> `$2.39` | `$510.00` | iOS / xcodebuild (2.0-8.0 MB/build) (`$0.00`) | `$970.81` -> `$46.23` |
| **`immich-app/immich`** | `$88.59` | `m6g.xlarge (Arm 4 vCPU / 16 GB)` (`$226.38`) | `$243.56` -> `$2.73` | `$100.00` | iOS / xcodebuild (2.0-8.0 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |
| **`langgenius/dify`** | `$13.35` | `m5.xlarge (4 vCPU / 16 GB)` (`$107.87`) | `$75.38` -> `$0.84` | `$0.00` | Python / pytest (0.3-1.2 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |
| **`open-webui/open-webui`** | `$13.91` | `t3.medium (2 vCPU / 4 GB)` (`$63.00`) | `$162.38` -> `$1.82` | `$0.00` | Python / pytest (0.3-1.2 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |
| **`mendableai/firecrawl`** | `$35.12` | `m6g.xlarge (Arm 4 vCPU / 16 GB)` (`$581.61`) | `$243.56` -> `$2.73` | `$100.00` | Rust / cargo test (0.6-2.0 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |

### Part 1C: 7 Primary Repositories — 5 Hidden Payroll & Pipeline Hygiene Cost Models (`$/mo`)

| Repository | H1: 40% Context-Switch Payroll Loss | H2: Rerun Flake Cost (`12%`) | H3: Cache Coverage (`Unrealized Savings`) | H4: Combined Flake Tax (`+ Triage`) | H5: Missing `cancel-in-progress` Waste | H5: Missing Path-Filter Savings |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`astral-sh/uv`** | `$2,157.78/mo` | `$411.02/mo` | `63/243` (`$128.91/mo`) | `$1,233.06/mo` | `4` wf (`$3.51/mo`) | `4` wf (`$9.35/mo`) |
| **`denoland/deno`** | `$6,606.57/mo` | `$1,498.31/mo` | `130/162` (`$14.71/mo`) | `$4,494.93/mo` | `1` wf (`$0.39/mo`) | `2` wf (`$4,032.96/mo`) |
| **`ggml-org/llama.cpp`** | `$3,020.90/mo` | `$749.17/mo` | `76/154` (`$486.83/mo`) | `$2,247.51/mo` | `10` wf (`$210.89/mo`) | `5` wf (`$4.16/mo`) |
| **`immich-app/immich`** | `$2,007.68/mo` | `$484.29/mo` | `13/85` (`$107.57/mo`) | `$1,452.87/mo` | `10` wf (`$11.30/mo`) | `17` wf (`$222.74/mo`) |
| **`langgenius/dify`** | `$2,523.67/mo` | `$409.06/mo` | `48/112` (`$47.18/mo`) | `$1,227.18/mo` | `9` wf (`$6.14/mo`) | `6` wf (`$63.86/mo`) |
| **`open-webui/open-webui`** | `$3,489.98/mo` | `$197.29/mo` | `1/17` (`$48.13/mo`) | `$591.87/mo` | `2` wf (`$2.34/mo`) | `3` wf (`$57.16/mo`) |
| **`mendableai/firecrawl`** | `$14,868.07/mo` | `$587.99/mo` | `30/84` (`$109.06/mo`) | `$1,763.97/mo` | `30` wf (`$71.47/mo`) | `3` wf (`$563.90/mo`) |

### Part 1D: 7 Primary Repositories — 5 Dynamic Team-Stage & Pipeline-Shape Cost Models

| Repository | S1: Inferred Team Stage (`Devs` • `Mac mini Payback`) | S2: Recoverable Waste (`Platform Eng ROI %`) | S3: Compliance Controls (`Residency` • `1yr SIEM`) | S4: Pipeline Shape (`Units` • `Tool` • `Affected Savings`) | S5: Setup Share (`Shared Base Savings` • `Unpinned`) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`astral-sh/uv`** | `scaleup (25-100 devs)` (`34` devs • `0.00m`) | `$1,140.37/mo` (`6.91%`) | `3` (`1.00x` • `$59.79/mo`) | `monorepo` (`94` • `cargo-workspace` • `$113.30/mo`) | `45.0%` (`$87.40/mo` • `0`) |
| **`denoland/deno`** | `enterprise (250+ devs)` (`396` devs • `0.12m`) | `$6,974.41/mo` (`42.27%`) | `2` (`1.00x` • `$39.86/mo`) | `monorepo` (`26` • `cargo-workspace` • `$7,329.28/mo`) | `13.7%` (`$831.59/mo` • `0`) |
| **`ggml-org/llama.cpp`** | `enterprise (250+ devs)` (`205` devs • `0.79m`) | `$2,186.75/mo` (`13.25%`) | `1` (`1.00x` • `$155.02/mo`) | `multi-service-microservices` (`2` • `path-filters-only` • `$0.00/mo`) | `23.7%` (`$478.60/mo` • `0`) |
| **`immich-app/immich`** | `scaleup (25-100 devs)` (`61` devs • `2.96m`) | `$1,321.19/mo` (`8.01%`) | `3` (`1.00x` • `$85.56/mo`) | `monorepo` (`23` • `pnpm-workspace` • `$344.10/mo`) | `45.0%` (`$265.45/mo` • `2`) |
| **`langgenius/dify`** | `scaleup (25-100 devs)` (`37` devs • `0.00m`) | `$1,220.24/mo` (`7.40%`) | `1` (`1.00x` • `$18.79/mo`) | `monorepo` (`73` • `pnpm-workspace` • `$107.15/mo`) | `43.8%` (`$80.49/mo` • `0`) |
| **`open-webui/open-webui`** | `scaleup (25-100 devs)` (`19` devs • `0.00m`) | `$1,292.14/mo` (`7.83%`) | `3` (`1.00x` • `$2.85/mo`) | `multi-service-microservices` (`0` • `none` • `$0.00/mo`) | `45.0%` (`$48.41/mo` • `0`) |
| **`mendableai/firecrawl`** | `scaleup (25-100 devs)` (`162` devs • `0.00m`) | `$5,610.45/mo` (`34.00%`) | `2` (`1.00x` • `$20.67/mo`) | `monorepo` (`17` • `path-filters-only` • `$670.76/mo`) | `17.5%` (`$200.77/mo` • `0`) |

### Part 1E: 7 Primary Repositories — 4 Calculator & Stack Intelligence Pillars (`P17–P20`)

| Repository | P17: Cheapest Vendor TCO (`2x Migration Rule`) | P18: Best First Phase (`Reducible $/mo`) | P19: Compute Profile (`Larger` • `ARM64 Savings` • `Best Tier`) | P20: Stack Archetype (`Stack Savings $/mo`) |
| :--- | :---: | :---: | :---: | :---: |
| **`astral-sh/uv`** | `aws-codebuild` (`$288.12/mo` • 2x:`False`) | `dependency_install` (`$117.96/mo`) | `compile-heavy` (`10` • `$53.02/mo` • `larger-8-core`) | `rust-cargo` (`$48.56/mo`) |
| **`denoland/deno`** | `azure-pipelines` (`$3,400.00/mo` • 2x:`False`) | `clone_checkout` (`$4,264.33/mo`) | `compile-heavy` (`1` • `$369.13/mo` • `larger-4-core`) | `rust-cargo` (`$4,549.21/mo`) |
| **`ggml-org/llama.cpp`** | `azure-pipelines` (`$1,760.00/mo` • 2x:`False`) | `dependency_install` (`$1,106.55/mo`) | `compile-heavy` (`13` • `$275.52/mo` • `larger-4-core`) | `cpp-cmake-ninja` (`$606.07/mo`) |
| **`immich-app/immich`** | `azure-pipelines` (`$520.00/mo` • 2x:`False`) | `dependency_install` (`$400.18/mo`) | `compile-heavy` (`4` • `$79.35/mo` • `larger-8-core`) | `flutter-dart-mobile` (`$344.10/mo`) |
| **`langgenius/dify`** | `github-actions-team` (`$244.47/mo` • 2x:`False`) | `dependency_install` (`$129.88/mo`) | `io-bound` (`0` • `$18.84/mo` • `larger-4-core`) | `python-uv-pytest` (`$76.53/mo`) |
| **`open-webui/open-webui`** | `aws-codebuild` (`$148.93/mo` • 2x:`False`) | `dependency_install` (`$83.08/mo`) | `test-heavy` (`0` • `$29.89/mo` • `larger-16-core`) | `python-uv-pytest` (`$48.13/mo`) |
| **`mendableai/firecrawl`** | `github-actions-team` (`$778.09/mo` • 2x:`False`) | `dependency_install` (`$738.57/mo`) | `compile-heavy` (`0` • `$24.68/mo` • `larger-8-core`) | `rust-cargo` (`$862.40/mo`) |

### Part 1F: 7 Primary Repositories — 4 FinOps Unit Economics, Anomaly/Timeout, Registry & Fleet SLA Models (`M21–M24`)

| Repository | M21: Cost / Merged PR (`$/Dev/Mo`) | M22: Projected EOM (`Missing Timeouts`) | M23: Container Images (`Registry $/mo`) | M24: Est. P95 Queue (`Idle Warm Pool $/mo`) |
| :--- | :---: | :---: | :---: | :---: |
| **`astral-sh/uv`** | `$2.99` (`$9.52/dev`) | `$323.71/mo` (`79` jobs) | `7` (`$47.64/mo`) | `115.0s` (`$0.00/mo`) |
| **`denoland/deno`** | `$93.39` (`$25.53/dev`) | `$10,109.35/mo` (`10` jobs) | `0` (`$0.00/mo`) | `589.0s` (`$0.00/mo`) |
| **`ggml-org/llama.cpp`** | `$31.10` (`$16.42/dev`) | `$3,367.06/mo` (`124` jobs) | `9` (`$61.28/mo`) | `559.0s` (`$215.60/mo`) |
| **`immich-app/immich`** | `$9.08` (`$16.12/dev`) | `$983.13/mo` (`74` jobs) | `10` (`$68.10/mo`) | `235.0s` (`$0.00/mo`) |
| **`langgenius/dify`** | `$2.83` (`$8.27/dev`) | `$306.13/mo` (`61` jobs) | `9` (`$61.28/mo`) | `0.0s` (`$0.00/mo`) |
| **`open-webui/open-webui`** | `$1.66` (`$9.44/dev`) | `$179.31/mo` (`7` jobs) | `11` (`$74.92/mo`) | `0.0s` (`$0.00/mo`) |
| **`mendableai/firecrawl`** | `$17.70` (`$11.83/dev`) | `$1,916.45/mo` (`71` jobs) | `6` (`$40.82/mo`) | `43.0s` (`$0.00/mo`) |

---

## Part 2: 10 Fresh World-Scale GitHub Repositories — Core KPIs & 3-Mode Performance

| Repository | Category | WF / Def / Exp Jobs | Billed Mins/Run | Gross Monthly Compute | Free-Tier Burn % | Monthly Dev Wait (`$65/hr`) | Engine (`ms`) | CLI (`ms`) | Workflow (`ms`) | MCP 4-RPC (`ms`) |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **`microsoft/vscode`** | World-Scale OSS (VS Code IDE) | `16` / `75` / `78` | `211.66m` | **`$702.09/mo`** | `1277.1%` | `$2,720.68/mo` (`14.5m`) | `11.63` | `16.24` | `15.32` | `4047.31` |
| **`flutter/flutter`** | World-Scale OSS (Flutter SDK) | `26` / `29` / `29` | `63.00m` | **`$168.57/mo`** | `1390.3%` | `$769.30/mo` (`4.1m`) | `5.09` | `8.53` | `10.26` | `3248.17` |
| **`ollama/ollama`** | World-Scale OSS (Local LLM Runner) | `7` / `29` / `74` | `270.00m` | **`$2,182.37/mo`** | `13834.8%` | `$2,510.53/mo` (`13.38m`) | `5.14` | `8.94` | `8.76` | `363.51` |
| **`huggingface/transformers`** | World-Scale OSS (ML Transformers) | `59` / `152` / `193` | `901.15m` | **`$1,794.78/mo`** | `4987.3%` | `$5,047.34/mo` (`26.9m`) | `19.18` | `23.05` | `21.81` | `1480.83` |
| **`vercel/next.js`** | World-Scale OSS (Next.js Framework) | `29` / `52` / `53` | `153.00m` | **`$553.38/mo`** | `2034.0%` | `$2,943.97/mo` (`15.69m`) | `10.15` | `14.37` | `12.30` | `7478.59` |
| **`langchain-ai/langchain`** | World-Scale OSS (Agentic Framework) | `27` / `41` / `43` | `111.00m` | **`$89.27/mo`** | `743.9%` | `$1,238.38/mo` (`17.1m`) | `9.36` | `13.02` | `12.59` | `739.56` |
| **`n8n-io/n8n`** | World-Scale OSS (Workflow Automation) | `113` / `202` / `235` | `736.63m` | **`$956.49/mo`** | `4876.3%` | `$2,401.71/mo` (`22.9m`) | `24.89` | `29.03` | `31.96` | `6680.10` |
| **`supabase/supabase`** | World-Scale OSS (Postgres Cloud) | `60` / `74` / `83` | `173.33m` | **`$482.61/mo`** | `655.2%` | `$2,287.25/mo` (`12.19m`) | `10.64` | `14.66` | `14.75` | `4226.46` |
| **`home-assistant/core`** | World-Scale OSS (Home Automation) | `17` / `64` / `78` | `322.00m` | **`$493.82/mo`** | `4134.2%` | `$6,075.57/mo` (`32.57m`) | `18.43` | `22.22` | `20.94` | `5160.93` |
| **`pydantic/pydantic`** | World-Scale OSS (Python Validation) | `9` / `55` / `155` | `648.10m` | **`$3,209.57/mo`** | `26500.3%` | `$2,533.05/mo` (`13.5m`) | `5.13` | `8.92` | `8.67` | `561.57` |

### Part 2B: 10 Fresh World-Scale Repositories — 6 Core CI/CD Invoice Components (`$/mo`)

| Repository | C1: Rounding Tax | C2: Self-Hosted EC2 (`Spot $/mo`) | C3: Artifact (`90d` -> `S3 14d`) | C4: Parallelism Tax | C5: Log Profile (`External 90d`) | C6: Egress (`NAT Worst` -> `VPC+Cache`) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`microsoft/vscode`** | `$114.62` | `c5.2xlarge (8 vCPU / 16 GB)` (`$152.63`) | `$108.74` -> `$1.22` | `$510.00` | Rust / cargo test (0.6-2.0 MB/build) (`$0.00`) | `$222.84` -> `$10.61` |
| **`flutter/flutter`** | `$42.31` | `m5.xlarge (4 vCPU / 16 GB)` (`$62.03`) | `$243.56` -> `$2.73` | `$0.00` | Node / npm / Vitest (0.2-0.8 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |
| **`ollama/ollama`** | `$168.34` | `c5.4xlarge (16 vCPU / 32 GB)` (`$652.79`) | `$243.56` -> `$2.73` | `$510.00` | iOS / xcodebuild (2.0-8.0 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |
| **`huggingface/transformers`** | `$93.81` | `c5.2xlarge (8 vCPU / 16 GB)` (`$521.48`) | `$143.42` -> `$1.61` | `$510.00` | Python / pytest (0.3-1.2 MB/build) (`$0.00`) | `$841.08` -> `$40.05` |
| **`vercel/next.js`** | `$105.97` | `c5.4xlarge (16 vCPU / 32 GB)` (`$126.54`) | `$171.17` -> `$1.92` | `$0.00` | Rust / cargo test (0.6-2.0 MB/build) (`$130.41`) | `$0.00` -> `$0.00` |
| **`langchain-ai/langchain`** | `$15.41` | `t3.medium (2 vCPU / 4 GB)` (`$44.72`) | `$0.75` -> `$0.01` | `$0.00` | Python / pytest (0.3-1.2 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |
| **`n8n-io/n8n`** | `$74.99` | `c5.4xlarge (16 vCPU / 32 GB)` (`$242.54`) | `$94.00` -> `$1.05` | `$100.00` | Python / pytest (0.3-1.2 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |
| **`supabase/supabase`** | `$14.83` | `c5.2xlarge (8 vCPU / 16 GB)` (`$163.91`) | `$243.56` -> `$2.73` | `$0.00` | Node / npm / Vitest (0.2-0.8 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |
| **`home-assistant/core`** | `$59.51` | `m6g.xlarge (Arm 4 vCPU / 16 GB)` (`$116.82`) | `$127.92` -> `$1.43` | `$100.00` | Python / pytest (0.3-1.2 MB/build) (`$0.00`) | `$0.00` -> `$0.00` |
| **`pydantic/pydantic`** | `$243.37` | `m5.xlarge (4 vCPU / 16 GB)` (`$905.37`) | `$243.56` -> `$2.73` | `$510.00` | Rust / cargo test (0.6-2.0 MB/build) (`$0.00`) | `$1,224.93` -> `$58.33` |

### Part 2C: 10 Fresh World-Scale Repositories — 5 Hidden Payroll & Pipeline Hygiene Cost Models (`$/mo`)

| Repository | H1: 40% Context-Switch Payroll Loss | H2: Rerun Flake Cost (`12%`) | H3: Cache Coverage (`Unrealized Savings`) | H4: Combined Flake Tax (`+ Triage`) | H5: Missing `cancel-in-progress` Waste | H5: Missing Path-Filter Savings |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`microsoft/vscode`** | `$2,720.68/mo` | `$453.06/mo` | `29/78` (`$30.12/mo`) | `$1,359.18/mo` | `5` wf (`$60.48/mo`) | `3` wf (`$137.52/mo`) |
| **`flutter/flutter`** | `$769.30/mo` | `$196.72/mo` | `3/29` (`$6.52/mo`) | `$590.16/mo` | `12` wf (`$19.36/mo`) | `7` wf (`$14.55/mo`) |
| **`ollama/ollama`** | `$2,510.53/mo` | `$302.71/mo` | `50/74` (`$15.24/mo`) | `$908.13/mo` | `4` wf (`$197.84/mo`) | `1` wf (`$226.55/mo`) |
| **`huggingface/transformers`** | `$5,047.34/mo` | `$574.47/mo` | `1/193` (`$325.52/mo`) | `$1,723.41/mo` | `29` wf (`$249.74/mo`) | `31` wf (`$711.70/mo`) |
| **`vercel/next.js`** | `$2,943.97/mo` | `$436.54/mo` | `22/53` (`$9.83/mo`) | `$1,309.62/mo` | `0` wf (`$0.00/mo`) | `2` wf (`$90.41/mo`) |
| **`langchain-ai/langchain`** | `$1,238.38/mo` | `$192.55/mo` | `7/43` (`$13.25/mo`) | `$577.65/mo` | `6` wf (`$3.51/mo`) | `7` wf (`$28.06/mo`) |
| **`n8n-io/n8n`** | `$2,401.71/mo` | `$481.33/mo` | `113/235` (`$64.33/mo`) | `$1,443.99/mo` | `29` wf (`$83.90/mo`) | `18` wf (`$69.47/mo`) |
| **`supabase/supabase`** | `$2,287.25/mo` | `$428.67/mo` | `48/83` (`$13.79/mo`) | `$1,286.01/mo` | `13` wf (`$8.43/mo`) | `13` wf (`$29.53/mo`) |
| **`home-assistant/core`** | `$6,075.57/mo` | `$429.92/mo` | `23/78` (`$50.10/mo`) | `$1,289.76/mo` | `0` wf (`$0.00/mo`) | `0` wf (`$0.00/mo`) |
| **`pydantic/pydantic`** | `$2,533.05/mo` | `$356.77/mo` | `64/155` (`$617.29/mo`) | `$1,070.31/mo` | `3` wf (`$381.27/mo`) | `5` wf (`$1,282.75/mo`) |

### Part 2D: 10 Fresh World-Scale Repositories — 5 Dynamic Team-Stage & Pipeline-Shape Cost Models

| Repository | S1: Inferred Team Stage (`Devs` • `Mac mini Payback`) | S2: Recoverable Waste (`Platform Eng ROI %`) | S3: Compliance Controls (`Residency` • `1yr SIEM`) | S4: Pipeline Shape (`Units` • `Tool` • `Affected Savings`) | S5: Setup Share (`Shared Base Savings` • `Unpinned`) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`microsoft/vscode`** | `scaleup (25-100 devs)` (`29` devs • `0.00m`) | `$1,411.92/mo` (`8.56%`) | `2` (`1.00x` • `$19.19/mo`) | `monorepo` (`6` • `pnpm-workspace` • `$245.73/mo`) | `45.0%` (`$189.56/mo` • `0`) |
| **`flutter/flutter`** | `startup-seed-series-a (6-15 devs)` (`13` devs • `16.16m`) | `$424.15/mo` (`2.57%`) | `0` (`1.00x` • `$0.00/mo`) | `monorepo` (`10` • `path-filters-only` • `$59.00/mo`) | `45.0%` (`$45.52/mo` • `0`) |
| **`ollama/ollama`** | `scaleup (25-100 devs)` (`73` devs • `0.53m`) | `$1,394.82/mo` (`8.45%`) | `3` (`1.00x` • `$74.49/mo`) | `monorepo` (`7` • `path-filters-only` • `$763.83/mo`) | `39.2%` (`$512.77/mo` • `0`) |
| **`huggingface/transformers`** | `scaleup (25-100 devs)` (`189` devs • `0.00m`) | `$2,960.36/mo` (`17.94%`) | `3` (`1.00x` • `$32.38/mo`) | `monorepo` (`3` • `path-filters-only` • `$628.17/mo`) | `45.0%` (`$484.59/mo` • `28`) |
| **`vercel/next.js`** | `scaleup (25-100 devs)` (`31` devs • `0.00m`) | `$1,365.31/mo` (`8.27%`) | `2` (`1.00x` • `$13.04/mo`) | `monorepo` (`35` • `turborepo` • `$0.00/mo`) | `45.0%` (`$149.41/mo` • `0`) |
| **`langchain-ai/langchain`** | `startup-seed-series-a (6-15 devs)` (`10` devs • `0.00m`) | `$563.12/mo` (`3.41%`) | `2` (`1.00x` • `$7.21/mo`) | `monorepo` (`9` • `custom-affected-graph` • `$0.00/mo`) | `45.0%` (`$24.10/mo` • `0`) |
| **`n8n-io/n8n`** | `scaleup (25-100 devs)` (`83` devs • `0.00m`) | `$1,336.00/mo` (`8.10%`) | `5` (`1.00x` • `$39.43/mo`) | `monorepo` (`19` • `turborepo` • `$0.00/mo`) | `44.0%` (`$252.57/mo` • `0`) |
| **`supabase/supabase`** | `scaleup (25-100 devs)` (`37` devs • `0.00m`) | `$1,117.56/mo` (`6.77%`) | `1` (`1.00x` • `$9.28/mo`) | `monorepo` (`27` • `pnpm-workspace` • `$168.91/mo`) | `45.0%` (`$130.30/mo` • `0`) |
| **`home-assistant/core`** | `scaleup (25-100 devs)` (`52` devs • `0.00m`) | `$2,255.14/mo` (`13.67%`) | `5` (`1.00x` • `$13.09/mo`) | `monorepo` (`3` • `path-filters-only` • `$172.84/mo`) | `45.0%` (`$133.33/mo` • `0`) |
| **`pydantic/pydantic`** | `scaleup (25-100 devs)` (`169` devs • `0.46m`) | `$2,806.72/mo` (`17.01%`) | `2` (`1.00x` • `$38.14/mo`) | `single-service` (`1` • `none` • `$0.00/mo`) | `45.0%` (`$866.59/mo` • `0`) |

### Part 2E: 10 Fresh World-Scale Repositories — 4 Calculator & Stack Intelligence Pillars (`P17–P20`)

| Repository | P17: Cheapest Vendor TCO (`2x Migration Rule`) | P18: Best First Phase (`Reducible $/mo`) | P19: Compute Profile (`Larger` • `ARM64 Savings` • `Best Tier`) | P20: Stack Archetype (`Stack Savings $/mo`) |
| :--- | :---: | :---: | :---: | :---: |
| **`microsoft/vscode`** | `azure-pipelines` (`$240.00/mo` • 2x:`False`) | `clone_checkout` (`$301.55/mo`) | `compile-heavy` (`21` • `$151.99/mo` • `larger-8-core`) | `rust-cargo` (`$315.94/mo`) |
| **`flutter/flutter`** | `aws-codebuild` (`$151.52/mo` • 2x:`False`) | `dependency_install` (`$74.56/mo`) | `compile-heavy` (`0` • `$19.15/mo` • `larger-8-core`) | `flutter-dart-mobile` (`$59.00/mo`) |
| **`ollama/ollama`** | `azure-pipelines` (`$640.00/mo` • 2x:`False`) | `clone_checkout` (`$681.40/mo`) | `compile-heavy` (`2` • `$53.27/mo` • `larger-8-core`) | `cpp-cmake-ninja` (`$392.83/mo`) |
| **`huggingface/transformers`** | `github-actions-team` (`$1,358.99/mo` • 2x:`False`) | `dependency_install` (`$843.21/mo`) | `compile-heavy` (`1` • `$95.83/mo` • `larger-8-core`) | `cpp-cmake-ninja` (`$807.65/mo`) |
| **`vercel/next.js`** | `azure-pipelines` (`$280.00/mo` • 2x:`False`) | `clone_checkout` (`$107.80/mo`) | `compile-heavy` (`7` • `$152.03/mo` • `larger-8-core`) | `rust-cargo` (`$83.01/mo`) |
| **`langchain-ai/langchain`** | `aws-codebuild` (`$73.89/mo` • 2x:`False`) | `dependency_install` (`$43.57/mo`) | `test-heavy` (`0` • `$14.88/mo` • `larger-16-core`) | `python-uv-pytest` (`$22.32/mo`) |
| **`n8n-io/n8n`** | `azure-pipelines` (`$720.00/mo` • 2x:`False`) | `dependency_install` (`$265.35/mo`) | `io-bound` (`0` • `$91.46/mo` • `standard-2-core`) | `python-uv-pytest` (`$239.12/mo`) |
| **`supabase/supabase`** | `github-actions-team` (`$208.63/mo` • 2x:`False`) | `dependency_install` (`$184.13/mo`) | `io-bound` (`0` • `$13.10/mo` • `larger-4-core`) | `node-typescript-vitest` (`$144.78/mo`) |
| **`home-assistant/core`** | `aws-codebuild` (`$412.92/mo` • 2x:`False`) | `dependency_install` (`$200.62/mo`) | `io-bound` (`0` • `$82.56/mo` • `larger-4-core`) | `python-uv-pytest` (`$123.46/mo`) |
| **`pydantic/pydantic`** | `azure-pipelines` (`$1,480.00/mo` • 2x:`False`) | `dependency_install` (`$1,207.80/mo`) | `compile-heavy` (`0` • `$211.32/mo` • `larger-4-core`) | `rust-cargo` (`$481.44/mo`) |

### Part 2F: 10 Fresh World-Scale Repositories — 4 FinOps Unit Economics, Anomaly/Timeout, Registry & Fleet SLA Models (`M21–M24`)

| Repository | M21: Cost / Merged PR (`$/Dev/Mo`) | M22: Projected EOM (`Missing Timeouts`) | M23: Container Images (`Registry $/mo`) | M24: Est. P95 Queue (`Idle Warm Pool $/mo`) |
| :--- | :---: | :---: | :---: | :---: |
| **`microsoft/vscode`** | `$6.49` (`$24.21/dev`) | `$702.09/mo` (`59` jobs) | `0` (`$0.00/mo`) | `61.0s` (`$235.69/mo`) |
| **`flutter/flutter`** | `$1.56` (`$12.97/dev`) | `$168.57/mo` (`27` jobs) | `0` (`$0.00/mo`) | `0.0s` (`$0.00/mo`) |
| **`ollama/ollama`** | `$20.16` (`$29.90/dev`) | `$2,182.37/mo` (`28` jobs) | `7` (`$47.64/mo`) | `241.0s` (`$0.00/mo`) |
| **`huggingface/transformers`** | `$16.58` (`$9.50/dev`) | `$1,794.78/mo` (`152` jobs) | `33` (`$224.95/mo`) | `379.0s` (`$1.72/mo`) |
| **`vercel/next.js`** | `$5.11` (`$17.85/dev`) | `$553.38/mo` (`46` jobs) | `3` (`$20.36/mo`) | `0.0s` (`$0.00/mo`) |
| **`langchain-ai/langchain`** | `$0.82` (`$8.93/dev`) | `$89.27/mo` (`30` jobs) | `0` (`$0.00/mo`) | `0.0s` (`$0.00/mo`) |
| **`n8n-io/n8n`** | `$8.84` (`$11.52/dev`) | `$956.49/mo` (`140` jobs) | `49` (`$334.07/mo`) | `187.0s` (`$0.00/mo`) |
| **`supabase/supabase`** | `$4.46` (`$13.04/dev`) | `$482.61/mo` (`63` jobs) | `7` (`$47.64/mo`) | `0.0s` (`$0.00/mo`) |
| **`home-assistant/core`** | `$4.56` (`$9.50/dev`) | `$493.82/mo` (`45` jobs) | `5` (`$34.00/mo`) | `43.0s` (`$0.00/mo`) |
| **`pydantic/pydantic`** | `$29.65` (`$18.99/dev`) | `$3,209.57/mo` (`54` jobs) | `0` (`$0.00/mo`) | `643.0s` (`$102.40/mo`) |
