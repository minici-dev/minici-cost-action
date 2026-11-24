# Accuracy vs live ground truth: other CI providers (T18)

Ground truth is pulled with curl from each provider's public API (no tokens), using the same
window and metric definitions as the GitHub method (`factory/bin/truth.sh`): UTC days ending
2026-11-22, `1d` = 2026-11-22, `7d` = 2026-11-16..2026-11-22. Raw data and metrics live in
`gh-actions-evidence/live/<provider>/`. Scripts: `factory/bin/truth_<provider>.sh`, shared
helpers in `truth_common.sh` and `truth_metrics.jq`.

## Coverage and status per provider

| Provider | Live ground truth | Repos used | minici live comparison |
|---|---|---|---|
| GitLab.com | yes (no token) | inkscape/inkscape, gitlab-org/gitlab-runner | **not possible**: `minici telemetry pull --gitlab` fell back offline (also with `MINICI_CONSENT=1`, `--max-runs 50`) |
| Bitbucket Cloud | yes (no token, rate-limited) | atlassian/dc-deployments-automation, atlassian/amps | **1d matches** (2026-11-22 and 2026-11-18); 7d pull fell back offline |
| Azure DevOps | yes (no token) | dnceng-public/public | **not possible**: minici telemetry has no Azure source |
| CircleCI | yes (v2, no token, public OSS) | CircleCI-Public/circleci-cli | **not possible**: `--circleci` fell back offline (insights API needs `CIRCLE_TOKEN`) |
| AWS CodeBuild | **no public data** | - | config-level only (`truth_codebuild.sh`) |
| Google Cloud Build | **no public data** | - | config-level only (`truth_cloudbuild.sh`) |

Nothing was BLOCKED by a missing token: CircleCI v2 pipeline/workflow/job/job-detail endpoints
answer without auth. The limit is the anonymous rate limit (Bitbucket and CircleCI both returned
rate-limit text mid-run; the scripts now abort on non-JSON replies instead of writing zeros).

## Live metrics (ground truth)

Billed rule per provider (from `pricing/*.csv`): GitLab `per_second`; CircleCI `per_second`;
Bitbucket `ceil_minute_per_job` (a pipeline, not a step; verified below); Azure has no per-minute
price (MS-hosted parallel slots per month), so `usd` is null.

### GitLab.com (`truth_gitlab.sh`)

| Repo | Window | Runs | Jobs (non-skipped) | Minutes (exact) | SaaS small (2 vCPU) min -> USD @0.01 | Self-managed min (unpriced) | Avg job s | Avg queue s | Fail % |
|---|---|---|---|---|---|---|---|---|---|
| inkscape/inkscape | 1d | 2 | 6 | 161.21 | 161.21 -> $1.61 | 0 | 1612 | 0 | 0 |
| inkscape/inkscape | 7d | 32 | 321 | 1361.66 | 943.88 -> $9.44 | 417.78 | 255 | 29 | 2.5 |
| gitlab-org/gitlab-runner | 1d | 4 | 90 | 955.03 | 9.06 -> $0.09 | 945.97 | 637 | 18 | 0 |
| gitlab-org/gitlab-runner | 7d | 416 | 1648 (60 newest pipelines sampled) | 16171.86 (sample) | 161.22 -> $1.61 (sample) | rest | 589 | 20 | 1 |

- Runner string `k8s.saas-linux-<size>-amd64` maps to `linux_x64_<size>`; other runner names
  (project self-managed runners such as `Rubinette`, `Vela`, `gitlab-runner-l-amd64-b`) are
  self-hosted and unpriced. minici's own `self_hosted_effective_usd_per_min` is 0, so these
  correctly cost nothing on minici's side too; the minute totals above include them.
- gitlab-runner 7d is a **sample**: 60 of 416 pipelines (newest first). Scaled to the window it
  would be ~112,125 min, but the sample is newest-biased, so treat that as an estimate only.
- Live numbers are per-second exact (no rounding), matching GitLab's rule.

### Bitbucket Cloud (`truth_bitbucket.sh`)

| Repo | Window | Pipelines | Steps | Minutes exact | Minutes per pipeline ceil | USD @ linux_1x $0.01/min | Fail % |
|---|---|---|---|---|---|---|---|
| atlassian/dc-deployments-automation | 1d | 1 (2026-11-22) | 42 | 454.87 | **455** | $4.55 | 0 |
| atlassian/dc-deployments-automation | 7d | 4 (3 on 11-18, 1 on 11-22) | 139 | 1476.97 | **1478** (1023 on 11-18 + 455 on 11-22) | $14.77 (exact) / $14.78 (ceil) | 9.4 |
| atlassian/amps | 1d | 0 | 0 | 0 | 0 | $0 | - |
| atlassian/amps | 7d | 1 (2026-11-16) | 1 | 92.22 | 93 | $0.92 | 100 (1 step) |

- Step machine size is **not exposed** by the API (`size` is null), so every step is labelled
  `linux_1x`. Steps configured with `size: 2x`/`4x` would be under-priced by this script.
- The script's field `billed_minutes_ceil_per_record` is per **step**, which is wrong for
  Bitbucket; use the per-pipeline ceiling above (computed by grouping steps by pipeline).

### Azure DevOps (`truth_azure.sh`)

| Project | Window | Builds in window | Builds sampled | Job runs | Minutes exact (sample) | Avg job s | Avg queue s | Fail % |
|---|---|---|---|---|---|---|---|---|
| dnceng-public/public | 1d | 314 (window covered within 5 pages of 200) | 10 newest | 225 | 6870.47 | 1832 | 1401 | 2.7 |
| dnceng-public/public | 7d | >= 1000 (5-page cap, window not covered) | same 10 | 225 | same sample | same | same | same |

- Minutes by agent (the `workerName` prefix, the only machine hint without auth): NetCore-Public
  4928.02, Azure Pipelines 1386.98, AcesShared 529.30, MAUI-DNCENG 26.17 (sample).
- 7d is **not** a valid figure: the window is not covered by the page budget, so the sample
  equals the 1d sample. A full 7d needs more pages (costly without a token).
- `minici` has no Azure telemetry source; the static breakdown does not apply to this public
  project (no pipeline file was fetched).

### CircleCI (`truth_circleci.sh`)

| Repo | Window | Pipelines | Job runs (sample) | Minutes exact (sample) | Priced USD (sample) | Fail % |
|---|---|---|---|---|---|---|
| CircleCI-Public/circleci-cli | 1d | 0 (2026-11-22 is a Sunday; pipelines jump 11-21 -> 11-23) | 0 | 0 | 0 | - |
| CircleCI-Public/circleci-cli | 7d | 131 (10 newest sampled) | 60 | 124.66 | $0.92 | 1.7 |

- 7d by resource class (sample): `linux_x64_large` 52.39 min ($0.63), `linux_x64_medium`
  48.90 min ($0.29), `m4pro-medium` 23.36 min (macOS, no SKU in `circleci.csv` for this class,
  unpriced). Scaled to the window the minutes would be ~1633 (estimate).
- `large-gen3` style classes are mapped by stripping the `-genN` suffix (approximation).
- Queue time is not in the v2 API without a token; `avg_queue_s` is 0 (n/a).

## Static (config-level) minici output

Not window data; minici's breakdown with `--path` assumes **433 runs/month** and reports
`provenance_mode: static_heuristic`.

| Input | billed min/run (minici) | Live reality | Notes |
|---|---|---|---|
| GitLab inkscape `.gitlab-ci.yml` | 57.80 | ~161 min/run on 11-22 (1 run = 2 pipelines, 6 jobs) | also reports `github-actions` (false positive from the GitLab file) |
| Bitbucket dc-deployments `bitbucket-pipelines.yml` | 122.00 | 455 min on 11-22 (1 pipeline), 370 min/pipeline over 7d | 42 steps on both sides; minici's per-run minutes are an estimate and undercount this repo |
| AWS CodeBuild sample `buildspec.yml` | 1.00 | none (no public data) | parser check only |
| Google Cloud Build sample `cloudbuild.yaml` | 4.25 | none (no public data) | parser check only |

## Live minici comparison (1d/7d)

| Provider | minici 1d | ours 1d | minici 7d | ours 7d | Verdict |
|---|---|---|---|---|---|
| Bitbucket dc-deployments | 455 min, $4.55 (2026-11-22) | 455 per-pipeline ceil, $4.55 | offline fallback (no 7d file) | 1478 min | **match on 1d and on 11-18 (1023 min, $10.23)**. |
| GitLab, Azure, CircleCI | offline or unsupported | see tables | offline or unsupported | see tables | **not verified** |

minici's telemetry CSV was not filtered to the requested window: the 1d pull also wrote rows from
2026-11-01..11-18. Only the rows for the matching dates were used.

## Findings

1. Bitbucket billing is per pipeline (`ceil_minute_per_job`), confirmed against minici on two days.
   The script's per-step ceiling overstates the bill; per-pipeline is correct.
2. Public GitLab SaaS minutes are cheap for small repos, but the largest public project here
   (gitlab-runner) runs mostly on self-managed runners that are unpriced, so the price depends on
   the runner mix, not the minute total.
3. GitLab, CircleCI and Azure minici numbers could not be pulled here (offline fallback / no
   Azure source). The minici live path needs `GITLAB_TOKEN` / `CIRCLE_TOKEN` to work against
   these providers; that was not available for T18.
4. Public API volume without tokens is the limit: Bitbucket anonymous calls hit a rate limit
   after ~100 calls; the scripts fail loudly and must be re-run after a cool-down.

## Open questions

- Bitbucket step size (`size: 2x` etc.) is not visible to the API; reading `bitbucket-pipelines.yml`
  per repo would fix the machine-to-price mapping.
- Azure 7d needs more pages (or a token) to cover the window; 1d is complete (314 builds).
- CircleCI 1d = 0 because 2026-11-22 had no pipelines; a weekday window would test the sampler.
- Whether minici's `--days` is meant to filter the output CSV (it does not today).
