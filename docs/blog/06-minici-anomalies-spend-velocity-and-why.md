# minici anomalies: Spend Velocity, Timeouts and Quota Signals

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-anomalies-spend-velocity-and-why/`
> - **Meta Title:** `minici anomalies: Spend Velocity and Quota Signals`
> - **Meta Description:** `Read CI spend velocity, quota exhaustion and timeout exposure with minici anomalies (alias: why). Thresholds from the source, real local output.`
> - **Target Keywords:** `CI spend anomaly alert`, `GitHub Actions spend velocity`, `timeout-minutes cost`, `GitHub Actions free minutes quota`

---

**Quick answer:** `minici anomalies`, also available as `minici why`, reports whether recent CI runs are coming faster than the runs before them, what the month will cost at that pace, when the free minutes pool runs out, and what a job without `timeout-minutes` could cost if it hangs. The velocity alert fires at a ratio of 1.50 or more, with at least 5 runs in the window. Without run history the ratio is fixed at 1.00, so the alert cannot fire.

## The line item that moved while nobody was looking

Picture a Monday when the CI line on the finance dashboard is up, and nothing in last sprint's pull requests looked expensive. One cause is a schedule, trigger, or matrix change that started running far more often than anyone expected. Another is a job without `timeout-minutes` that hangs over a weekend.

Neither shows up in a code review. Both show up in the run history, if something reads it.

## What `anomalies` does

The verb has one job: turn the run history and the workflow files into five signals, including savings. The help text says it inspects "spend velocity, projected month-end cost, quota exhaustion, timeout exposure, and savings." The thresholds are in `crates/minici/src/engine.rs`:

- **Velocity.** The last 7 days of runs, averaged per day, divided by the prior 23 days, averaged per day. If that 23-day count is missing, the code uses the 30-day count instead (around line 7606). The alert is active at 1.50 or more, with at least 5 runs (around line 7633).
- **Projected month-end cost.** Monthly gross cost multiplied by `(30v) / (7v + 23)`, where `v` is the velocity ratio (around line 7638).
- **Quota exhaustion day.** The day the included pool runs out, computed as `ceil(30 × included minutes ÷ projected pool minutes)`, The code returns 0 when the projected pool does not exceed the included minutes. Otherwise it clamps the fraction to between 0.03 and 1.0 before `ceil`, so the day falls between 1 and 30 (around line 7644).
- **Timeout exposure.** Jobs without `timeout-minutes` are counted. The worst case prices each one as if it hung to the platform maximum: 360 minutes for GitHub Actions, 300 for CircleCI, 120 for Bitbucket, 60 for GitLab and Azure Pipelines, and 10 for Cloud Build (around line 7664).
- **Savings.** The best first optimization, the monthly amount it reclaims, and its payback in months. In the run below it is the dependency install phase, at about $142.26 a month.

`why` is an alias handled by the same dispatch branch as `anomalies`.

## Run it

Run it from the repository root. The verb accepts `--path` and `--format`:

```
minici anomalies --path .
minici why --path .
minici anomalies --path . --format json > anomalies.json
```

Real table output from the minici-chatbot repository, with no run history:

```
• Provenance Mode     : static_heuristic
• Unit Economics      : $8.76 / merged PR • $32.70 / active dev / mo (43.6% top-workflow share • Owner: unassigned)
• 7d vs Baseline      : 1.00x (Alert active: false • Projected EOM: $948.27/mo)
• Primary Cost Driver : dependency_install (~6h effort reclaims ~$142.26/mo, 2.7 mo payback)
• Hung-Job Timeout    : 6 job(s) missing timeout-minutes ($73.44 6h worst-case exposure)
• Recommendation      : Run `minici shrink` for committable workflow optimizations.
```

The JSON output for the same run has the fields the table leaves out. They sit inside a `spend_anomaly_and_forecast` object, trimmed here:

```
"spend_anomaly_and_forecast": {
  "burn_velocity_7d_vs_30d_ratio": 1.0,
  "spend_anomaly_alert_active": false,
  "projected_eom_compute_usd": 948.27,
  "projected_quota_exhaustion_day": 1,
  "jobs_missing_timeout_minutes_count": 6,
  "hung_job_360m_worst_case_exposure_usd": 73.44
}
```

## How to read the output

- **7d vs Baseline** is the velocity ratio. Here it is 1.00 because there is no run history to compare, not because the pace is flat. Read it as "not measured."
- **Projected EOM** is the month-end compute estimate. It equals the breakdown figure when the ratio is 1.00.
- **projected_quota_exhaustion_day** is the day the free pool runs out at the projected pace. This value is `1`, because the monthly weighted minutes are far above the 2000-minute pool. The table receipt does not print it, so check the JSON.
- **Hung-Job Timeout** is the sum of the worst-case exposure across the jobs that lack a timeout. It means that if each of them hung once to the platform maximum, the cost would be $73.44. It is not an expected cost.

## When not to use it

- **Velocity needs run history.** The source sets the ratio to 1.00 whenever no 7-day run count is available. The alert can never fire from the YAML alone. The [sync post](/blog/minici-sync-telemetry-and-billing-csv/) covers how run history is gathered.
- **The sample floor is 5 runs.** A ratio from a handful of runs is reported but does not raise the alert.
- **The timeout figure is a ceiling.** Setting `timeout-minutes` on each job lowers the exposure. The breakdown JSON lists `fixes_missing_timeouts: 6` as a `minici shrink` action, so that verb is the next step.
- **The quota day is a projection.** It assumes the current pace continues through the month.

## Questions people ask

### What does the 1.50x alert compare?

It compares run counts: the average runs per day over the last 7 days, against the average runs per day over the 23 days before that. A ratio of 1.50 or more, with at least 5 runs, raises the alert. The same ratio then scales the month-end projection.

### Why does my quota show exhaustion on day 1?

Because the projected pool minutes are far larger than the included pool. In this repository, the weighted monthly minutes come to about 160,000 against a 2,000-minute pool, and the formula's 3 percent floor on the month fraction puts the day at 1. The macOS weighting drives most of that number, so check the job rows in the breakdown before you act on it.

### Is the timeout figure a cost I will pay?

No. It is what a job without `timeout-minutes` costs if it runs to the platform maximum once. Setting a timeout per job caps the exposure, and `minici shrink` can suggest the change.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Breakdown: the monthly bill and the wait it hides](/blog/minici-breakdown-ci-cost-and-wait-time/)
- [Cut GitHub Actions compute waste with surgical shrink](/blog/cut-github-actions-compute-waste-with-surgical-shrink/)
