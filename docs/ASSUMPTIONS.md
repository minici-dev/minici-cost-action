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

Each MCP cost tool accepts `assumptions` (object of key to number): `minici_breakdown`, `minici_diff`, `minici_permissions`, `minici_anomalies`, `minici_shrink`, `minici_migrate`, `minici_ask`. The MCP response cache is keyed on the footer, so two calls with different overrides never share a cached answer.

## Not wired (built-in data, not yet overridable)

These are hardcoded in the sources listed. Each still needs a registry entry before it can be overridden.

| name | default | unit | source | notes |
|---|---|---|---|---|
| hours/month (other) | 720, 744 | hours/month | `engine.rs:5711` (720), `telemetry.rs:2657` (744) | Conflicts with `hours_per_month` = 730. See open question. |
| days/month | 30 | days | `engine.rs:4133`, `engine.rs:6318`, `engine.rs:7513` | Extrapolation of monthly runs. |
| monthly runs, fixed workflow | 4 | runs/month | `engine.rs:4143` | `workflow_dispatch`-only workflows. |
| monthly runs, cron default | 30 | runs/month | `engine.rs:4133` | When a cron can't be parsed. |
| cron weekly factor | 4.33 | runs/month per weekday | `engine.rs:3795`, `engine.rs:3799` | Cron expansion. |
| analysis window | 30 | days | `main.rs:254`, `main.rs:2434`, `telemetry.rs:238` | Clamped to 1..365. |
| retention for artifacts | 30 | days | `main.rs:4248` | Default when `retention-days` is absent. |
| free-tier minutes per plan | 2000, 1500, 3000 | minutes/month | `catalog.rs:193`, `:405`, `:391` | Per vendor plan. |
| OS multipliers | per-vendor | x | `catalog.rs:778-780`, `:912-914` | Linux, Windows, macOS minute multipliers. |
| per-vCPU runner rates | 0.0020 (0.0015 Arm) | USD/vCPU-min | `catalog.rs:1297`, `:1306`, `:1734`, `:1741` | Third-party runner pricing. |
| per-minute SKU rates | vendor table | USD/min | `catalog.rs:223` onward (e.g. 0.008, 0.016, 0.032) | GitHub hosted and third-party tables. |
| self-hosted spot rates | vendor table | USD/min | `catalog.rs:224` onward (`self_hosted_spot_rate_usd`) | Spot percentage is implicit in these values. |
| cloud instance prices | snapshot | USD/min | `catalog.rs:1162-1243` (`InfracostCloudSpec`) | Static snapshot; live values come from `providers.rs` cache. |
| region price multiplier | 0.045 (us-east-1) and others | x | `catalog.rs:70`, `catalog.rs:1107` (`regional_seed_multiplier`) | Region table. |
| default region | `us-east-1` | region | `catalog.rs:108`, `:1328`, `:1362`, `engine.rs:5937`, `main.rs:3678` | Env `AWS_REGION` or `--region`. Already overridable through the env var. |
| artifact storage (S3) | 0.023 | USD/GB-month | `catalog.rs:55` | Comparison baseline. |
| S3 Intelligent-Tiering | 0.018 | USD/GB-month | `catalog.rs:56` | Comparison baseline. |
| NAT gateway egress | 0.045 | USD/GB | `catalog.rs:57` | |
| AWS internet egress | 0.090 | USD/GB | `catalog.rs:58` | |
| AWS cross-AZ / cross-region | 0.010 / 0.020 | USD/GB | `catalog.rs:59`, `:60` | |
| self-hosted break-even | 5000 (per month), 22000 (c5.4xlarge spot) | minutes/month | `catalog.rs:64` | Threshold for recommending self-hosted. |
| cache savings profile | per stack | min (cold/cached), ratio | `catalog.rs:147-167` | e.g. Rust 40/70 cold, 0.55 ratio. |
| dev wait and lane heuristics | 1600, 7500, 8500, 9000, 28 | hours or USD | `engine.rs:6350`, `:6736`, `:6782`, `:7198` | Dev-hours and macOS lane sizing. |
| build factor heuristics | 0.35, 0.50, 120, 25, 28 | x or USD | `engine.rs:7403`, `:7567`, `:7617`, `:7198` | Heuristic multipliers, unexplained in code. |
| worker per-vCPU rate | 0.0016 (warp Arm), 0.002 | USD/vCPU-min | `worker.js:143` | Cloudflare worker rate feed. Pinned by `RATES_ETAG` at `worker.js:1`. |
| rates feed | `OFFICIAL_RATES_FEED` | USD/min | `worker.js:9`, `worker.js:123-143` | Label to SKU mapping in the worker. Default vCPUs 2. |
| currency | USD | ISO code | `providers.rs:1686`, `providers.rs:1757` | No FX conversion anywhere. |
| timezone | none | — | not found | Dates are not localised. |

## Not located

- Per-job minute rounding (ceil to whole minutes): not found in the grep. Only lane-count `.ceil()` calls exist. The GitHub billing rule referenced in `catalog.rs` header was not verified against code.
- Discount or allowance percentage: comes from the invoice (`discount_allowance_monthly_usd`, `engine.rs:5509-5519`), not from a constant.

## Open questions

1. Hours per month disagree: 730 (wired), 720 (`engine.rs:5711`), 744 (`telemetry.rs:2657`). Pick one or document why each is correct.
2. Should `hours_per_month` cover the 720 and 744 sites too?
3. Should the not-wired price tables move to the registry, or stay in `pricing/*.json` with a file override?
4. No timezone or currency handling exists. Confirm that is intended.
