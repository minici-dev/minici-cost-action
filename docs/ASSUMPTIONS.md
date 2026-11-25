# Cost assumptions

Every number the cost engine uses to turn usage into dollars is listed here. Rows marked **wired** can be overridden. Rows marked **not wired** are built-in data (vendor price tables, heuristics) that still need a hardcoded default.

## Precedence

Highest first:

1. `--assume key=value` on the CLI (repeatable), the legacy `--prs-per-week`, `--pushes-per-pr`, `--dev-hourly-rate` flags, or the MCP `assumptions` object of one request
2. `MINICI_ASSUME_<KEY>` environment variable (key upper-cased)
3. `minici-usage.yml` in the analysed repo, one `key: value` per line (`#` starts a comment)
4. Built-in default

Each report ends with an `Assumptions used:` line that lists only keys whose value differs from the default, with their origin. If nothing differs it prints `Assumptions used: defaults`. MCP `list_assumptions` returns every key with its value, default, unit, and origin.

Overrides are validated: the key must be known, and the value must be a finite number `>= 0`. Invalid input is reported and ignored.

## Wired assumptions

| name | default | unit | source | CLI flag | env var | config key | MCP param |
|---|---|---|---|---|---|---|---|
| `prs_per_week` | 25 | PRs/week | `engine.rs` `UsageConfig::default` | `--assume prs_per_week=N` or `--prs-per-week N` | `MINICI_ASSUME_PRS_PER_WEEK` | `prs_per_week` | `assumptions.prs_per_week` |
| `pushes_per_pr` | 4 | pushes/PR | `engine.rs` `UsageConfig::default` | `--assume pushes_per_pr=N` or `--pushes-per-pr N` | `MINICI_ASSUME_PUSHES_PER_PR` | `pushes_per_pr` | `assumptions.pushes_per_pr` |
| `dev_hourly_rate_usd` | 65 | USD/hour | `engine.rs` `UsageConfig::default` | `--assume dev_hourly_rate_usd=N` or `--dev-hourly-rate N` | `MINICI_ASSUME_DEV_HOURLY_RATE_USD` | `dev_hourly_rate_usd` | `assumptions.dev_hourly_rate_usd` |
| `artifact_gb_per_run` | 0.25 | GB/run | `engine.rs` `UsageConfig::default` | `--assume artifact_gb_per_run=N` | `MINICI_ASSUME_ARTIFACT_GB_PER_RUN` | `artifact_gb_per_run` | `assumptions.artifact_gb_per_run` |
| `artifact_retention_days` | 30 | days | `engine.rs` `UsageConfig::default` | `--assume artifact_retention_days=N` | `MINICI_ASSUME_ARTIFACT_RETENTION_DAYS` | `artifact_retention_days` | `assumptions.artifact_retention_days` |
| `weeks_per_month` | 4.33 | weeks/month | `engine.rs` PR monthly runs and `prs_per_week` x 4.33 | `--assume weeks_per_month=N` | `MINICI_ASSUME_WEEKS_PER_MONTH` | `weeks_per_month` | `assumptions.weeks_per_month` |
| `hours_per_month` | 730 | hours/month | `catalog.rs` AWS on-demand monthly cost | `--assume hours_per_month=N` | `MINICI_ASSUME_HOURS_PER_MONTH` | `hours_per_month` | `assumptions.hours_per_month` |
| `artifact_storage_usd_per_gb_mo` | 0.25 | USD/GB-month | `catalog.rs` `ARTIFACT_STORAGE_VENDOR_USD_PER_GB_MO` | `--assume artifact_storage_usd_per_gb_mo=N` | `MINICI_ASSUME_ARTIFACT_STORAGE_USD_PER_GB_MO` | `artifact_storage_usd_per_gb_mo` | `assumptions.artifact_storage_usd_per_gb_mo` |
| `days_per_month` | 30 | days/month | engine.rs cron and retention extrapolation | `--assume days_per_month=N` | `MINICI_ASSUME_DAYS_PER_MONTH` | `days_per_month` | `assumptions.days_per_month` |
| `fleet_hours_per_month` | 720 | hours/month | engine.rs self-hosted fleet sizing | `--assume fleet_hours_per_month=N` | `MINICI_ASSUME_FLEET_HOURS_PER_MONTH` | `fleet_hours_per_month` | `assumptions.fleet_hours_per_month` |
| `storage_hours_per_month` | 744 | hours/month | telemetry.rs GB-hours to GB | `--assume storage_hours_per_month=N` | `MINICI_ASSUME_STORAGE_HOURS_PER_MONTH` | `storage_hours_per_month` | `assumptions.storage_hours_per_month` |
| `cron_unparsed_runs_per_month` | 30 | runs/month | engine.rs cron fallback | `--assume cron_unparsed_runs_per_month=N` | `MINICI_ASSUME_CRON_UNPARSED_RUNS_PER_MONTH` | `cron_unparsed_runs_per_month` | `assumptions.cron_unparsed_runs_per_month` |
| `analysis_window_days` | 30 | days | main.rs / telemetry.rs live window | `--assume analysis_window_days=N` | `MINICI_ASSUME_ANALYSIS_WINDOW_DAYS` | `analysis_window_days` | `assumptions.analysis_window_days` |
| `artifact_storage_s3_usd_per_gb_mo` | 0.023 | USD/GB-month | catalog.rs ARTIFACT_STORAGE_S3_USD_PER_GB_MO | `--assume artifact_storage_s3_usd_per_gb_mo=N` | `MINICI_ASSUME_ARTIFACT_STORAGE_S3_USD_PER_GB_MO` | `artifact_storage_s3_usd_per_gb_mo` | `assumptions.artifact_storage_s3_usd_per_gb_mo` |
| `artifact_storage_s3_ia_usd_per_gb_mo` | 0.018 | USD/GB-month | catalog.rs ARTIFACT_STORAGE_S3_INTELLIGENT_USD_PER_GB_MO | `--assume artifact_storage_s3_ia_usd_per_gb_mo=N` | `MINICI_ASSUME_ARTIFACT_STORAGE_S3_IA_USD_PER_GB_MO` | `artifact_storage_s3_ia_usd_per_gb_mo` | `assumptions.artifact_storage_s3_ia_usd_per_gb_mo` |
| `aws_internet_egress_usd_per_gb` | 0.09 | USD/GB | catalog.rs AWS_INTERNET_EGRESS_USD_PER_GB | `--assume aws_internet_egress_usd_per_gb=N` | `MINICI_ASSUME_AWS_INTERNET_EGRESS_USD_PER_GB` | `aws_internet_egress_usd_per_gb` | `assumptions.aws_internet_egress_usd_per_gb` |
| `aws_cross_az_usd_per_gb` | 0.01 | USD/GB | catalog.rs AWS_CROSS_AZ_USD_PER_GB | `--assume aws_cross_az_usd_per_gb=N` | `MINICI_ASSUME_AWS_CROSS_AZ_USD_PER_GB` | `aws_cross_az_usd_per_gb` | `assumptions.aws_cross_az_usd_per_gb` |
| `aws_cross_region_usd_per_gb` | 0.02 | USD/GB | catalog.rs AWS_CROSS_REGION_USD_PER_GB | `--assume aws_cross_region_usd_per_gb=N` | `MINICI_ASSUME_AWS_CROSS_REGION_USD_PER_GB` | `aws_cross_region_usd_per_gb` | `assumptions.aws_cross_region_usd_per_gb` |
| `aws_vpc_endpoint_usd_per_gb` | 0.01 | USD/GB | catalog.rs AWS_VPC_ENDPOINT_USD_PER_GB | `--assume aws_vpc_endpoint_usd_per_gb=N` | `MINICI_ASSUME_AWS_VPC_ENDPOINT_USD_PER_GB` | `aws_vpc_endpoint_usd_per_gb` | `assumptions.aws_vpc_endpoint_usd_per_gb` |
| `self_hosted_vps_base_monthly_usd` | 30 | USD/month | catalog.rs SELF_HOSTED_VPS_BASE_MONTHLY_USD | `--assume self_hosted_vps_base_monthly_usd=N` | `MINICI_ASSUME_SELF_HOSTED_VPS_BASE_MONTHLY_USD` | `self_hosted_vps_base_monthly_usd` | `assumptions.self_hosted_vps_base_monthly_usd` |
| `self_hosted_breakeven_mins` | 5000 | minutes/month | catalog.rs SELF_HOSTED_BREAKEVEN_MINS_PER_MONTH | `--assume self_hosted_breakeven_mins=N` | `MINICI_ASSUME_SELF_HOSTED_BREAKEVEN_MINS` | `self_hosted_breakeven_mins` | `assumptions.self_hosted_breakeven_mins` |
| `self_hosted_spot_breakeven_mins` | 22000 | minutes/month | catalog.rs SELF_HOSTED_C5_4XLARGE_SPOT_BREAKEVEN_MINS | `--assume self_hosted_spot_breakeven_mins=N` | `MINICI_ASSUME_SELF_HOSTED_SPOT_BREAKEVEN_MINS` | `self_hosted_spot_breakeven_mins` | `assumptions.self_hosted_spot_breakeven_mins` |
| `dev_mins_per_dev_month` | 1600 | billed min/dev/month | engine.rs dev count from minutes | `--assume dev_mins_per_dev_month=N` | `MINICI_ASSUME_DEV_MINS_PER_DEV_MONTH` | `dev_mins_per_dev_month` | `assumptions.dev_mins_per_dev_month` |
| `mac_mins_per_lane_month` | 8500 | minutes/month | engine.rs macOS lane sizing | `--assume mac_mins_per_lane_month=N` | `MINICI_ASSUME_MAC_MINS_PER_LANE_MONTH` | `mac_mins_per_lane_month` | `assumptions.mac_mins_per_lane_month` |
| `paid_mins_per_lane_month` | 7500 | minutes/month | engine.rs paid lane sizing | `--assume paid_mins_per_lane_month=N` | `MINICI_ASSUME_PAID_MINS_PER_LANE_MONTH` | `paid_mins_per_lane_month` | `assumptions.paid_mins_per_lane_month` |
| `mac_mins_per_mini_month` | 9000 | minutes/month | engine.rs Mac mini sizing | `--assume mac_mins_per_mini_month=N` | `MINICI_ASSUME_MAC_MINS_PER_MINI_MONTH` | `mac_mins_per_mini_month` | `assumptions.mac_mins_per_mini_month` |
| `mac_lane_usd` | 28 | USD/lane | engine.rs macOS lane price | `--assume mac_lane_usd=N` | `MINICI_ASSUME_MAC_LANE_USD` | `mac_lane_usd` | `assumptions.mac_lane_usd` |
| `runner_vcpu_usd_per_min` | 0.002 | USD/vCPU-min | catalog.rs third-party runner rate | `--assume runner_vcpu_usd_per_min=N` | `MINICI_ASSUME_RUNNER_VCPU_USD_PER_MIN` | `runner_vcpu_usd_per_min` | `assumptions.runner_vcpu_usd_per_min` |
| `runner_arm_vcpu_usd_per_min` | 0.0015 | USD/vCPU-min | catalog.rs third-party Arm runner rate | `--assume runner_arm_vcpu_usd_per_min=N` | `MINICI_ASSUME_RUNNER_ARM_VCPU_USD_PER_MIN` | `runner_arm_vcpu_usd_per_min` | `assumptions.runner_arm_vcpu_usd_per_min` |
| `free_tier_mins_scale` | 1 | x | catalog.rs free_tier_mins_per_month / paid_team_included_mins | `--assume free_tier_mins_scale=N` | `MINICI_ASSUME_FREE_TIER_MINS_SCALE` | `free_tier_mins_scale` | `assumptions.free_tier_mins_scale` |
| `vendor_rate_scale` | 1 | x | catalog.rs resolve_runner_sku per-minute SKU rates | `--assume vendor_rate_scale=N` | `MINICI_ASSUME_VENDOR_RATE_SCALE` | `vendor_rate_scale` | `assumptions.vendor_rate_scale` |
| `gitlab.public_project_cost_factor` | 0.5 | x | telemetry.rs `pull_gitlab_telemetry_csv` with `--public-oss` (billed = list x factor); source `docs/pricing-sources/gitlab-compute-minutes.txt` | `--assume gitlab.public_project_cost_factor=N` | `MINICI_ASSUME_GITLAB.PUBLIC_PROJECT_COST_FACTOR` | `gitlab.public_project_cost_factor` | `assumptions.gitlab.public_project_cost_factor` |

Each MCP cost tool accepts `assumptions` (object of key to number): `minici_breakdown`, `minici_diff`, `minici_permissions`, `minici_anomalies`, `minici_shrink`, `minici_migrate`, `minici_ask`. The MCP response cache is keyed on the footer, so two calls with different overrides never share a cached answer.

## Not wired (remaining)

| name | default | unit | source | why |
|---|---|---|---|---|
| OS multipliers | Linux 1, Windows 2, macOS 10 (GitHub), 6 (GitLab) | x | `catalog.rs` `vendor_os_free_tier_multiplier` | Function currently has no callers; per-SKU rates already carry OS cost. Covered indirectly by `vendor_rate_scale`. |
| SKU rate tables, spot rates | vendor table | USD/min | `catalog.rs` `EMBEDDED_SKU_CATALOG`, `pricing/*.json` | Per-entry values stay data; scale all with `vendor_rate_scale`, or edit `pricing/*.json`. |
| cloud instance prices, region multipliers | snapshot | USD/min, x | `catalog.rs` `InfracostCloudSpec`, `regional_seed_multiplier` | Static price snapshot; live values come from the `providers.rs` cache. |
| cache savings profile | per stack | min, ratio | `catalog.rs` `stack_cache_savings_profile` | Heuristic per-stack table. |
| build and TCO heuristics | 0.35, 0.50, 120, 25, 30, 70 | x or USD | `engine.rs` (Buildkite seats, Codemagic, build factors) | Vendor list prices and unexplained multipliers. |
| `worker.js` per-vCPU rates and rates feed | 0.002, 0.0016 | USD/vCPU-min | `worker.js` `OFFICIAL_RATES_FEED` | Separate JS runtime; not reachable from the Rust registry. |
| default region | `us-east-1` | region | `catalog.rs`, `engine.rs`, `main.rs` | Already overridable with `AWS_REGION` / `--region`. Not numeric. |
| currency | USD | ISO code | `providers.rs` | Not numeric; no FX conversion exists. |
| timezone | none | none | not found | Dates are not localised. |

Notes: the 720 and 744 hour constants are kept as separate keys (`fleet_hours_per_month`, `storage_hours_per_month`) so defaults and outputs are unchanged; `hours_per_month` stays 730. Cron weekday expansion reuses `weeks_per_month`. The `artifact_retention_days` key now also seeds the CLI default when `retention_days` is absent.

## Reporting window and measured totals

Every data command (`breakdown`, `diff`, `telemetry`, `sync_live`) and every MCP tool takes the same window parameters. The default is the rolling `analysis_window_days` (30) ending today, UTC.

| CLI flag | MCP param | meaning |
| :--- | :--- | :--- |
| `--window 1d\|7d\|30d\|90d` (`--days N` and `--window-days N` are aliases) | `window`, `days` / `window_days` | rolling window ending today |
| `--date YYYY-MM-DD` | `date` | one UTC day |
| `--since DATE [--until DATE]` | `since`, `until` | inclusive UTC range; `--until` defaults to today; at most 365 days |
| `--tz UTC` (default) or `--tz +HH:MM` / `-HH:MM` | `tz` | fixed UTC offset; day boundaries and the `--since` default "today" move with it. Named zones such as `America/New_York` are rejected (minici bundles no tzdata) and daylight saving is not applied |

Any explicit window flag implies `--live` (it needs GitHub access). Conflicting flags, reversed ranges, impossible dates, and unsupported zones exit with code 2 and a message. Omitting every window flag keeps the static estimate for `breakdown` and the rolling 30-day window for `telemetry`.

Every output states the window: from, to, timezone, days, `full` or `partial` (with the reason), and the run and job counts behind it. Monthly figures from a window state their basis, e.g. `7d actuals x 30/7`. JSON and compact JSON carry `window`, `monthly_projection_basis`, and `metrics`. CSV carries `window_from`, `window_to`, `window_timezone`, `window_days`, `window_mode`, `window_runs`, and `window_job_runs` on every row. Table, Markdown, HTML, PR comment, and Slack output print the same caption; a partial window is marked `partial` in the Slack header.

`metrics` uses the field names of `gh-actions-evidence/live/*.metrics.json`:

- `runs`: completed, non-skipped workflow runs in the window (`skipped`, `startup_failure`, `action_required`, and `stale` are excluded).
- `job_runs`: jobs that ran (non-skipped). `jobs_all`: every job returned for those runs, including skipped ones.
- `billed_minutes`: each job rounded up to the whole minute (GitHub's per-job rule), minimum 1 minute for a job that ran. Self-hosted labels use the same count, although GitHub does not bill them. Compare with an invoice only for hosted labels.
- `avg_job_s`: mean duration of jobs that ran. `avg_queue_s`: mean time from created to started, over jobs that ran. Both are rounded to whole seconds.
- `failure_rate_pct`: jobs with conclusion `failure` or `timed_out`, as a percentage of `job_runs`, one decimal. `failed_minutes`: billed minutes of those jobs.
- `minutes_by_runner`: billed minutes keyed by the job's runner label (`""` when the job had no labels).
- `workflows_total` / `workflows_active`: from the repository's workflow list.

`mode` is `full` only when every in-window run's jobs were fetched and the run listing reached the window start. Otherwise it is `partial`, with one or more reasons: the API page cap was reached (anonymous requests read one page of runs and are limited to 60 requests an hour), the run cap (`--max-runs`) was reached, job fetches failed (usually rate limiting), or the workflow list was unavailable. Totals from a partial window are lower bounds; do not quote them as complete.

Job data is fetched for every in-window run, not a per-workflow sample. A 30-day window with `--max-runs 300` can cost up to 300 job requests. ETag caching keeps repeat syncs cheap, and fetches run in batches of 16 threads.

The legacy trend fields (`observed_runs_last_7d`, `observed_monthly_runs`) are unchanged and are still measured relative to now, not to the requested window.

Known limits: named IANA time zones are not supported. A breakdown with no jobs produces a CSV with only the header, so the window is not repeated there; use the JSON or table output for that case. The compact JSON includes the full `metrics` object, including `minutes_by_runner`, so it is larger than the old digest.

Monthly projections are actuals scaled by 30 / window days. A 1-day window multiplies by 30, so treat it as a smoke test rather than a forecast.

## Not located

- Per-job minute rounding: the SKU spec has a `ceil_to_whole_minute` flag per SKU (`catalog.rs`), set in the catalog data rather than a constant.
- Discount or allowance percentage: comes from the invoice (`discount_allowance_monthly_usd`), not from a constant.
