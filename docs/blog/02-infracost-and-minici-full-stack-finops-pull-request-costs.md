# Infracost + MiniCI: Cloud Infrastructure and CI/CD Cost Visibility in Every Pull Request

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/infracost-and-minici-full-stack-finops-pull-request-costs`
> - **Meta Title:** `Infracost + MiniCI: Cloud IaC & CI/CD Cost in Every Pull Request`
> - **Meta Description:** `What Infracost (Terraform and IaC cloud costs) and MiniCI (CI/CD workflow and matrix costs) each measure, and how to run both on one Pull Request.`
> - **Target Keywords:** `Infracost GitHub Actions`, `shift-left FinOps`, `Terraform and CI/CD cost calculator`, `Pull Request cost estimation`, `Infracost vs CI/CD cost`, `GitHub Actions PR cost comment`, `MiniCI`

> **Updated 2026-11-25**
> - Version: `minici v0.9.0` → `v0.9.3`.
> - Every dollar figure now says whether it is a list price (with its source file), a measured value, or an estimate (`est.`) with its assumption.
> - Removed timing claims (`1.11 ms`, `230 µs`, `< 5 ms`), memory claims, the 40% developer-wait model, and the statement about Infracost's `$0.00/mo` output. We did not measure any of them in this pass.
> - Infracost is described only by its input types. We did not test its CI/CD coverage.

---

## Two Bills, Two Tools

A Pull Request that changes infrastructure and deployment code can affect two separate monthly bills:

1. **The cloud infrastructure bill (AWS, GCP, Azure):** what the databases, instances, clusters, storage buckets, and load balancers defined in Terraform, OpenTofu, Terragrunt, or CloudFormation cost to run.
2. **The CI/CD bill (GitHub Actions, GitLab CI, CircleCI):** what the runners, test matrices, and container builds defined in `.github/workflows/*.yml` (or the equivalent file on other providers) cost each time someone pushes a commit.

**[Infracost](https://www.infracost.io/)** prices the first bill from IaC files. **[MiniCI](https://github.com/minici-dev/minici-cost-action)** estimates the second from workflow files. The two tools read different inputs, so running both on one repository covers both bills.

---

## What Each Tool Reads

| | Infracost | MiniCI (`minici breakdown` / `diff`) |
| :--- | :--- | :--- |
| **Inputs** | Terraform, OpenTofu, Terragrunt, and CloudFormation files | `.github/workflows/*.yml`, `.gitlab-ci.yml`, `.circleci/config.yml`, and the other CI files listed in the MiniCI README |
| **Cost basis** | Cloud resource prices from Infracost's pricing data | Runner list prices from `pricing/*.csv`, each row with its source URL and check date |
| **Needs an API key** | Yes, for its pricing service (see Infracost's docs) | No for static analysis. `--live` mode reads GitHub job data and needs a GitHub token |
| **Network calls** | Yes, to fetch prices | Static analysis makes none |

We have not tested Infracost's output in this post, so we make no claim about what it reports for a repository without IaC files.

---

## Example: One Repository, Both Files

The example below is a fixture, not a measured repository. It shows how a single PR can change both bills.

```text
fullstack-finops-repo/
├── infra/
│   └── main.tf                    # AWS RDS Postgres + EC2 API worker (read by Infracost)
└── .github/
    └── workflows/
        └── deploy.yml             # Unit test matrix + E2E + Terraform plan (read by MiniCI)
```

### Step 1: Baseline on `main`

`deploy.yml` runs `unit-tests` on one `ubuntu-4core` runner (4.0 billed minutes per run) and `terraform-plan` on one `ubuntu-latest` runner (2.0 billed minutes per run). At 433 runs per month (an assumption MiniCI uses by default), the CI cost is est. **$25.98/mo**:

- `ubuntu-4core`: 4 min × $0.012/min × 433 runs ≈ $20.78/mo (rate from `pricing/github.csv`, GitHub's list price, checked 2026-11-01)
- `ubuntu-latest`: 2 min × $0.006/min × 433 runs ≈ $5.20/mo (same source)

Each job's billed minutes round up to a whole minute per job, the GitHub billing rule in `pricing/github.csv`.

The `terraform-plan` job uploads `tfplan` with `actions/upload-artifact@v4` and no `retention-days`. The artifact then keeps for 90 days. At GitHub's artifact storage rate of $0.000336 per GB-hour (`pricing/github.csv`), est. **$81.19/mo** assumes a 324.75 GB steady-state store, which is an assumption, not a measurement. Setting `retention-days: 14` would cut the storage line to est. $12.63/mo under the same assumption.

### Step 2: A Pull Request Changes Both Files

The PR makes two changes:

1. **In `infra/main.tf`:** `aws_instance.api_worker` moves from `m6i.large` to `m6i.xlarge`. Infracost is the tool for pricing this change. We did not run it for this post.
2. **In `.github/workflows/deploy.yml`:** `unit-tests` expands to a `[ubuntu-4core, ubuntu-8core] × [1, 2, 3]` matrix, and an `ios-safari-e2e` job runs on `macos-latest`. MiniCI's diff compares the two branches:

```text
$ minici diff --path . --compare-to main

Comparing            : `git-ref:main` (Base) -> `./fullstack-finops-repo` (PR Head)
1. Matrix Jobs       : 2 jobs -> 8 jobs (+6 jobs)
2. Billed Mins / Run : 6.0m -> 30.0m (+24.0m / run)
3. Monthly CI Cost   : $25.98/mo -> $289.24/mo (+$263.26/mo, +1013.3%)  [est., 433 runs/mo]
```

The `terraform-plan` artifact can be shrunk with `minici shrink --path .`, which proposes comment-preserving YAML edits. Its dry-run receipt estimates the artifact line dropping from $81.19/mo to $6.32/mo (est., assuming `retention-days: 7`). The receipt is a dry run and changes no files.

---

## Drop-In GitHub Actions Setup: Run Both Tools

Add `.github/workflows/finops-visibility.yml` so each PR gets an Infracost comment for IaC and a MiniCI comment for CI workflows:

```yaml
name: Full-Stack FinOps (Cloud IaC + CI/CD)
on:
  pull_request:

permissions:
  contents: read
  pull-requests: write

jobs:
  cloud-and-ci-costs:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0 # Needed for branch diffing against base branch

      # 1. Cloud infrastructure cost (Terraform / OpenTofu / Terragrunt)
      - name: Setup Infracost
        uses: infracost/actions/setup@v3
        with:
          api-key: ${{ secrets.INFRACOST_API_KEY }}

      - name: Infracost breakdown and PR comment
        run: |
          infracost breakdown --path . --format json --out-file infracost.json
          infracost comment github --path infracost.json \
            --repo "$GITHUB_REPOSITORY" \
            --pull-request "${{ github.event.pull_request.number }}" \
            --github-token "${{ secrets.GITHUB_TOKEN }}" \
            --behavior update

      # 2. CI/CD workflow and matrix cost (MiniCI)
      - name: MiniCI workflow cost breakdown and PR diff
        uses: minici-dev/minici-cost-action@v1
        with:
          compare-to: "origin/${{ github.base_ref }}"
          post-pr-comment: "true"
          suggest-fixes: "true"
```

Check the `infracost/actions/setup` and `infracost comment` steps against Infracost's current docs before you copy this file. We have not run it in this pass.

---

## Frequently Asked Questions (FAQ)

### Does Infracost calculate GitHub Actions or GitLab CI costs?
We did not test this, so we make no claim. Infracost's inputs are IaC files (Terraform, OpenTofu, Terragrunt, CloudFormation). For CI/CD runner cost, use a tool built for workflow files, such as MiniCI.

### Does MiniCI replace Infracost for Terraform projects?
No. MiniCI reads CI workflow files. It does not price the cloud resources that Terraform provisions. Use Infracost for those.

### Do Infracost and MiniCI conflict when posting Pull Request comments?
Not by design. Each tool writes its own sticky comment with its own marker (`<!-- minici-cost-comment -->` for MiniCI), so the two comments do not overwrite each other.
