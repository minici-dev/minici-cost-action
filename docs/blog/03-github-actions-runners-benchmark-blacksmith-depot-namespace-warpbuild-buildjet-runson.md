# GitHub Actions Alternative Runners Compared: Blacksmith, Depot, Namespace, WarpBuild, BuildJet, and RunsOn

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/github-actions-runners-benchmark-blacksmith-depot-namespace-warpbuild-buildjet-runson`
> - **Meta Title:** `Blacksmith vs Depot vs Namespace vs WarpBuild vs GitHub Runners`
> - **Meta Description:** `Per-minute GitHub Actions runner rates compared by vCPU and RAM across Blacksmith, Depot, Namespace, WarpBuild, BuildJet and RunsOn, with each figure labelled as list price, measured, or estimate.`
> - **Target Keywords:** `GitHub Actions alternative runners`, `Blacksmith vs Depot vs Namespace`, `WarpBuild vs BuildJet pricing`, `RunsOn GitHub Actions cost`, `GitHub Larger Runners pricing per minute`, `reduce GitHub Actions runner cost`, `MiniCI`

> **Updated 2026-11-25**
> - Version: `minici v0.9.0` → `v0.9.3`.
> - GitHub rates now cite `pricing/github.csv` (list prices, checked 2026-11-01).
> - Vendor rates are labelled as MiniCI catalog rates (`crates/minici/src/catalog.rs`). We have not yet checked them against each vendor's pricing page, so they are open items, not sourced figures.
> - Case-study dollars are model estimates at MiniCI's default 433 runs per month, not measured spend. We relabelled them as `est.`, and removed "verified" from their headings.
> - Removed: timing claims (`< 1 ms`, `2.51 ms`, `364 µs`), memory claims, the hardware used for timings, the `ubuntu-slim` rate (not in `pricing/github.csv`), the NAT gateway fee, and the vendor claims about NVMe caches and container build acceleration.

---

## Why Runner Comparisons Need Matched Hardware and Billing Rules

Two things can make a runner comparison misleading:

1. **Hardware parity.** A 2 vCPU runner and an 8 vCPU runner are not comparable, and neither are runners with different RAM.
2. **Billing granularity.** GitHub's hosted runners bill each job rounded up to a whole minute (`pricing/github.csv`, rule `ceil_minute_per_job`). MiniCI's catalog models the third-party runners as fractional-minute billing. That is a catalog rule we have not checked against each vendor's billing page.

**[MiniCI](https://github.com/minici-dev/minici-cost-action)** (`minici v0.9.3`) keeps these rates and rules in its catalog. The tables below show what the catalog says. They do not show what any runner costs in your account.

---

## Hardware-Matched Rate Table

The GitHub rows come from `pricing/github.csv`. The other rows are MiniCI catalog rates (`crates/minici/src/catalog.rs`). Rate-based percentages are computed from the rates in this table.

| Hardware (`OS • Arch`) | Provider and `runs-on` label | vCPU | RAM | Billing rule in catalog | Rate per min (USD) | vs. matched GitHub hosted rate |
| :--- | :--- | :---: | :---: | :--- | :---: | :--- |
| Linux 2-core (`x86_64`) | GitHub hosted (`ubuntu-latest`) | 2 | 7 GB | per-job ceiling | $0.0060 (list) | Baseline |
| Linux 2-core (`arm64`) | GitHub hosted ARM (`ubuntu-24.04-arm`) | 2 | 7 GB | per-job ceiling | $0.0050 (list) | −16.7% |
| Linux 2-core (`x86_64`) | Blacksmith, Depot, WarpBuild, BuildJet (2 vCPU labels) | 2 | 8 GB | fractional (catalog) | $0.0040 (catalog) | −33.3% |
| Linux 2-core (`x86_64`) | RunsOn on your AWS EC2 (`runs-on-2vcpu-linux-x64`) | 2 | 8 GB | fractional (catalog) | $0.0012 (catalog, AWS compute only) | −80.0% |
| Linux 4-core (`x86_64`) | GitHub larger runner (`ubuntu-4core`) | 4 | 16 GB | per-job ceiling | $0.0120 (list) | Baseline |
| Linux 4-core (`x86_64`) | Blacksmith, Depot, Namespace, WarpBuild, BuildJet (4 vCPU labels) | 4 | 16 GB | fractional (catalog) | $0.0080 (catalog) | −33.3% |
| Linux 4-core (`x86_64`) | RunsOn on your AWS EC2 (`runs-on-4vcpu-linux-x64`) | 4 | 16 GB | fractional (catalog) | $0.0024 (catalog, AWS compute only) | −80.0% |
| Linux 8-core (`x86_64`) | GitHub larger runner (`ubuntu-8core`) | 8 | 32 GB | per-job ceiling | $0.0220 (list) | Baseline |
| Linux 8-core (`x86_64`) | Blacksmith, Depot, Namespace, WarpBuild, BuildJet (8 vCPU labels) | 8 | 32 GB | fractional (catalog) | $0.0160 (catalog) | −27.3% |
| Linux 8-core (`x86_64`) | RunsOn on your AWS EC2 (`runs-on-8vcpu-linux-x64`) | 8 | 32 GB | fractional (catalog) | $0.0048 (catalog, AWS compute only) | −78.2% |
| Linux 16-core (`x86_64`) | GitHub larger runner (`ubuntu-16core`) | 16 | 64 GB | per-job ceiling | $0.0420 (list) | Baseline |
| Linux 16-core (`x86_64`) | Blacksmith, Depot, WarpBuild, BuildJet (16 vCPU labels) | 16 | 64 GB | fractional (catalog) | $0.0320 (catalog) | −23.8% |
| Linux 16-core (`x86_64`) | RunsOn on your AWS EC2 (`runs-on-16vcpu-linux-x64`) | 16 | 64 GB | fractional (catalog) | $0.0096 (catalog, AWS compute only) | −77.1% |
| macOS (`arm64`) | GitHub hosted (`macos-latest`) | 3 | 7 GB | per-job ceiling | $0.0620 (list) | Baseline |
| macOS (`arm64`) | Namespace, Blacksmith, WarpBuild (macOS labels) | 4 | 14 GB | fractional (catalog) | $0.0320 (catalog) | −48.4% |

**What we have not checked:** vendor rates, vendor vCPU and RAM values, and vendor billing rules. Each one needs its vendor's pricing page and an entry in `pricing/` with a URL and date before we can call it sourced. RunsOn rates are AWS EC2 compute only. They do not include your AWS account's other charges.

Enterprise contracts can differ from list. MiniCI can take your contracted rate with `minici catalog set <runner_label> <usd_per_min>`, which stores it locally in `~/.minici/pricing_overrides.json`.

---

## Example: The Same 3.4-Minute Job on Each Runner

This is a worked example, not a measured run. One job takes 3.35 minutes on each runner. The cost per run is the rate times the billed minutes. Monthly cost assumes 433 runs per month.

| Runner | Billed min per run | Rate (USD/min) | Cost per run | Est. $/mo (433 runs) |
| :--- | ---: | ---: | ---: | ---: |
| GitHub `ubuntu-4core` (per-job ceiling, so 3.35 → 4.0 min) | 4.0 | $0.0120 (list) | $0.048 | $20.78 |
| Fractional 4-vCPU labels (3.35 min) | 3.35 | $0.0080 (catalog) | $0.027 | $11.60 |
| RunsOn 4-vCPU on your AWS EC2 (3.35 min) | 3.35 | $0.0024 (catalog) | $0.008 | $3.46 |

The GitHub row uses the per-job ceiling from `pricing/github.csv`. The fractional rows use the catalog billing rule, which we have not checked against the vendors.

---

## Case Studies: Est. Savings on Six Public Repositories

These figures are MiniCI model outputs. They take each repository's current workflow files, match each job to its `runs-on` label, and multiply by the rates above at 433 runs per month. They are estimates, not measured spend. Table columns show the model's output.

| Repository | Runner provider(s) in workflow files | Jobs on custom runners (of total) | `runs-on` labels found | Est. $/mo on custom runners | Est. $/mo at same spec on GitHub hosted | Est. difference |
| :--- | :--- | :---: | :--- | ---: | ---: | ---: |
| `astral-sh/uv` | Depot, Namespace | 30 / 243 | `depot-ubuntu-24.04-{4,8,16}`, `namespace-profile-macos-15`, `namespace-profile-windows-2022-x86-64-{4,16x32}` | $1,273.02 | $2,776.40 | −$1,503.38 (−54.1%) |
| `mendableai/firecrawl` | Blacksmith | 50 / 82 | `blacksmith-{2,4}vcpu-ubuntu-2404`, `blacksmith-4vcpu-ubuntu-2404-arm` | $1,955.60 | $3,005.89 | −$1,050.28 (−34.9%) |
| `langgenius/dify` | Depot | 79 / 117 | `depot-ubuntu-24.04`, `depot-ubuntu-24.04-4` | $719.65 | $1,208.07 | −$488.42 (−40.4%) |
| `n8n-io/n8n` | Blacksmith | 21 / 44 | `blacksmith-{2,4,8}vcpu-ubuntu-2204` | $757.49 | $1,144.85 | −$387.36 (−33.8%) |
| `supabase/supabase` | Blacksmith | 19 / 25 | `blacksmith-{4,8}vcpu-ubuntu-2404` | $255.47 | $405.29 | −$149.82 (−37.0%) |
| `pydantic/pydantic` | RunsOn (AWS EC2) | 9 / 175 | `aws-ec2-runs-on` (4 vCPU) | $26.67 | $150.68 | −$124.01 (−82.3%) |

**How these differ from the measured numbers in blog 01:** blog 01 measures every job in one UTC day and multiplies by 30. These six rows model the workflow files at 433 runs per month, so they do not reconcile with blog 01. For pydantic, blog 01 measured $257.82/mo on GitHub hosted runners for its benchmark day. This table's $150.68/mo for the same workload at the same spec is a model output, not a measurement.

**Shared runners:** supabase and firecrawl already run most jobs on custom runners. MiniCI reads the custom labels, excludes them from the 20-job GitHub concurrency model, and points to the remaining hosted jobs, which is the bottleneck in these two cases.

---

## Verifying a Runner Migration in a Pull Request

Take a move from GitHub larger and macOS runners (`4x ubuntu-4core`, `1x ubuntu-8core`, `1x macos-latest`) to third-party labels (`4x blacksmith-4vcpu-ubuntu-2404`, `1x depot-ubuntu-24.04-8`, `1x namespace-profile-macos-15`). `minici diff` reports the change:

```text
$ minici diff --path . --compare-to main

Comparing            : `git-ref:main` (Base) -> `./runner-migration-demo` (PR Head)
1. Matrix Jobs       : 6 jobs -> 6 jobs (+0 jobs)
2. Billed Mins / Run : 27.0m -> 23.6m (-3.4m / run)
3. Monthly CI Cost   : $257.20/mo -> $140.29/mo (-$116.91/mo, -45.5%)  [est., 433 runs/mo, catalog rates]
4. Key Change        : Modified `api-tests` (`.github/workflows/ci.yml`): `4x ubuntu-4core` (16.0m, $0.192/run) -> `4x blacksmith-4vcpu-ubuntu-2404` (13.4m, $0.107/run)
```

The output is a model with the same catalog caveat as above. Confirm the vendor rate and billing rule before you move production jobs.

---

## Choosing a Runner Type

1. **Managed runners (Blacksmith, Depot, Namespace, WarpBuild, BuildJet):** Use these if you want no AWS setup and a one-line `runs-on:` change. The catalog lists 33% to 48% lower per-minute rates than matched GitHub larger or macOS runners. Confirm the vendor's own rate before you rely on it.
2. **BYO AWS EC2 (RunsOn):** Use this if you already run an AWS organization and want the lowest compute rate. The catalog rate is AWS compute only, so add your NAT, storage, and data-transfer costs from AWS's pricing page.
3. **GitHub hosted:** Use this for short lint and governance jobs. The catalog rates above apply.

---

## Verify on Your Own Repository

```bash
# Install MiniCI (zero-dependency Rust CLI)
cargo install --locked --git https://github.com/minici-dev/minici-cost-action.git --rev 5c2152f912efcfaf89f82d6cbee3b0dd455a2bba minici

# Static breakdown of a local checkout (no API key)
minici breakdown --path .

# Live job data for a public repo (needs a GitHub token)
minici breakdown --repo supabase/supabase --live --refresh --date 2026-11-22 --max-runs 1000 --format json

# List the compiled runner rates and their sources
minici catalog
```

---

## Frequently Asked Questions (FAQ)

### Why do the third-party runners bill fewer minutes than GitHub for the same runtime?
GitHub rounds each job up to the next whole minute (`pricing/github.csv`, `ceil_minute_per_job`). MiniCI's catalog models Blacksmith, Depot, Namespace, WarpBuild, BuildJet, and RunsOn with fractional-minute billing. For example, ten jobs of 2.1 minutes each bill 30.0 minutes on GitHub's rule and 21.0 minutes under the fractional rule. That is arithmetic on the catalog rule, not a vendor measurement.

### How do I choose between managed runners and RunsOn?
Managed runners need no cloud setup. RunsOn runs ephemeral VMs in your own AWS account, so its catalog rate covers EC2 compute only. Add your AWS networking and storage charges from AWS's pricing page before you compare totals.

### Does MiniCI work with custom enterprise runner labels?
Yes. MiniCI detects `blacksmith-*`, `depot-*`, `namespace-profile-*`, `warpbuild-*`, `buildjet-*`, `runs-on-*`, and `self-hosted*` labels. Per-label rates can be overridden with `minici catalog set <label> <usd_per_min>`.
