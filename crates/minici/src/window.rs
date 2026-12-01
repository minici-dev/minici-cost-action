//! One reporting window for every data command and MCP tool.
//!
//! A window is either an absolute UTC date range (`--date`, `--since`/`--until`) or a rolling
//! `--window 1d|7d|30d|90d` (alias `--days N`). Every output prints the window it covers
//! (see [`ReportWindow::caption`]) so a number never shows up without its period.
//! Zero external dependencies: date math is the standard days-from-civil algorithm.

use std::collections::{BTreeMap, BTreeSet};

pub const SECS_PER_DAY: u64 = 86_400;
pub const MAX_WINDOW_DAYS: u32 = 365;
/// Monthly projections are always `actuals x 30 / days`.
pub const PROJECTION_MONTH_DAYS: u32 = 30;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportWindow {
    /// Inclusive first UTC day, `YYYY-MM-DD`.
    pub from: String,
    /// Inclusive last UTC day, `YYYY-MM-DD` (today for rolling windows).
    pub to: String,
    pub days: u32,
    /// Always `UTC`; other zones are rejected in [`WindowArgs::resolve`].
    pub timezone: String,
    /// `full` when every in-window run and job was fetched, otherwise `partial`.
    pub mode: String,
    /// Human-readable reason when `mode` is `partial`, empty otherwise.
    pub partial_reason: String,
    /// Inclusive lower bound, UTC epoch seconds.
    pub from_epoch: u64,
    /// Exclusive upper bound, UTC epoch seconds (`u64::MAX` for rolling windows).
    pub to_epoch: u64,
}

/// Raw window flags as typed on the CLI or sent as MCP arguments; resolved by [`WindowArgs::resolve`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowArgs {
    pub date: Option<String>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub window: Option<String>,
    pub tz: Option<String>,
}

impl WindowArgs {
    /// Stores the value for a recognised window flag (`--date`, `--since`, `--until`, `--window`,
    /// `--days`, `--window-days`, `--tz`). Returns `false` for any other flag.
    pub fn set(&mut self, flag: &str, value: &str) -> bool {
        let v = Some(value.to_string());
        match flag {
            "--date" => self.date = v,
            "--since" => self.since = v,
            "--until" => self.until = v,
            "--window" => self.window = v,
            "--days" | "--window-days" => self.window = Some(format!("{}d", value.trim_end_matches('d'))),
            "--tz" => self.tz = v,
            _ => return false,
        }
        true
    }

    /// Resolves the flags against `now_epoch`. Default (nothing given): rolling 30 days, UTC.
    pub fn resolve(&self, now_epoch: u64) -> Result<ReportWindow, String> {
        let (offset, label) = match &self.tz {
            Some(tz) => parse_tz(tz)?,
            None => (0, "UTC".to_string()),
        };
        let absolute = self.date.is_some() || self.since.is_some() || self.until.is_some();
        if absolute && self.window.is_some() {
            return Err("pick one window style: --window/--days OR --date/--since/--until".to_string());
        }
        if let Some(d) = &self.date {
            if self.since.is_some() || self.until.is_some() {
                return Err("pick one absolute style: --date OR --since/--until".to_string());
            }
            return ReportWindow::absolute_tz(d, d, offset, &label);
        }
        if self.until.is_some() && self.since.is_none() {
            return Err("--until needs --since (or use --date YYYY-MM-DD for one day)".to_string());
        }
        if let Some(since) = &self.since {
            let today = local_date(now_epoch, offset);
            let until = self.until.clone().unwrap_or(today);
            return ReportWindow::absolute_tz(since, &until, offset, &label);
        }
        let days = match &self.window {
            None => crate::assumptions::get("analysis_window_days") as u32,
            Some(w) => parse_window_days(w)?,
        };
        Ok(ReportWindow::rolling_tz(days, now_epoch, offset, &label))
    }
}

/// Parses `--tz`: `UTC` (also `Z`, `GMT`) or a fixed offset `+HH:MM` / `+HHMM` / `+HH` (and `-`).
/// Returns the offset in seconds and the label stored in [`ReportWindow::timezone`].
/// Named zones (`America/New_York`) need tzdata, which minici does not bundle, so they are rejected.
pub fn parse_tz(raw: &str) -> Result<(i64, String), String> {
    let s = raw.trim();
    if matches!(s.to_ascii_uppercase().as_str(), "UTC" | "Z" | "GMT") {
        return Ok((0, "UTC".to_string()));
    }
    let bad = || {
        format!(
            "--tz {} is not supported: use UTC or a fixed offset such as +05:30 (named zones need tzdata, which minici does not bundle)",
            raw
        )
    };
    let sign = match s.chars().next() {
        Some('+') => 1_i64,
        Some('-') => -1_i64,
        _ => return Err(bad()),
    };
    let body = &s[1..];
    let (hh, mm) = match body.split_once(':') {
        Some((h, m)) => (h, m),
        None if body.len() == 4 => body.split_at(2),
        None => (body, "0"),
    };
    let (h, m) = match (hh.parse::<u32>(), mm.parse::<u32>()) {
        (Ok(h), Ok(m)) if h <= 14 && m <= 59 && hh.len() == 2 && (mm.len() == 2 || mm == "0") => (h, m),
        _ => return Err(bad()),
    };
    let secs = sign * (h as i64 * 3600 + m as i64 * 60);
    if secs == 0 {
        return Ok((0, "UTC".to_string()));
    }
    Ok((secs, format!("{}{:02}:{:02}", if sign < 0 { '-' } else { '+' }, h, m)))
}

/// Calendar date `YYYY-MM-DD` of `epoch` shifted by a fixed UTC offset.
fn local_date(epoch: u64, offset: i64) -> String {
    civil_from_epoch((epoch as i64 + offset).max(0) as u64)
}

/// Parses `1d`, `7d`, `30d`, `90d` (any `Nd` with `1 <= N <= 365`).
pub fn parse_window_days(s: &str) -> Result<u32, String> {
    let trimmed = s.trim();
    let digits = trimmed.strip_suffix('d').or_else(|| trimmed.strip_suffix('D')).unwrap_or(trimmed);
    match digits.parse::<u32>() {
        Ok(n) if (1..=MAX_WINDOW_DAYS).contains(&n) => Ok(n),
        _ => Err(format!("invalid --window '{}': use 1d..{}d (e.g. 1d, 7d, 30d, 90d)", s, MAX_WINDOW_DAYS)),
    }
}

impl ReportWindow {
    /// Rolling UTC window ending now: `[now - days, now]`.
    pub fn rolling(days: u32, now_epoch: u64) -> Self {
        Self::rolling_tz(days, now_epoch, 0, "UTC")
    }

    /// Rolling window ending now, with calendar dates shown in the fixed offset `offset` (seconds).
    pub fn rolling_tz(days: u32, now_epoch: u64, offset: i64, label: &str) -> Self {
        let days = days.clamp(1, MAX_WINDOW_DAYS);
        let from_epoch = now_epoch.saturating_sub(days as u64 * SECS_PER_DAY);
        Self {
            from: local_date(from_epoch, offset),
            to: local_date(now_epoch, offset),
            days,
            timezone: label.to_string(),
            mode: "full".to_string(),
            partial_reason: String::new(),
            from_epoch,
            to_epoch: u64::MAX,
        }
    }

    /// Absolute inclusive UTC date range `from..=to`.
    pub fn absolute(from: &str, to: &str) -> Result<Self, String> {
        Self::absolute_tz(from, to, 0, "UTC")
    }

    /// Absolute inclusive date range `from..=to`; day boundaries are midnight in the fixed offset `offset` (seconds).
    pub fn absolute_tz(from: &str, to: &str, offset: i64, label: &str) -> Result<Self, String> {
        let (fy, fm, fd) = parse_ymd(from)?;
        let (ty, tm, td) = parse_ymd(to)?;
        let from_day = days_from_civil(fy, fm, fd);
        let to_day = days_from_civil(ty, tm, td);
        if to_day < from_day {
            return Err(format!("window ends before it starts: --since {} --until {}", from, to));
        }
        let days = (to_day - from_day + 1) as u64;
        if days > MAX_WINDOW_DAYS as u64 {
            return Err(format!("window is {} days; the maximum is {}", days, MAX_WINDOW_DAYS));
        }
        let day_secs = SECS_PER_DAY as i64;
        Ok(Self {
            from: from.to_string(),
            to: to.to_string(),
            days: days as u32,
            timezone: label.to_string(),
            mode: "full".to_string(),
            partial_reason: String::new(),
            from_epoch: (from_day * day_secs - offset) as u64,
            to_epoch: ((to_day + 1) * day_secs - offset) as u64,
        })
    }

    /// One-line label printed by every output, e.g. `2026-11-01 → 2026-11-07 · UTC · 7d · full`.
    pub fn caption(&self) -> String {
        let mut s = format!("{} → {} · {} · {}d · {}", self.from, self.to, self.timezone, self.days, self.mode);
        if !self.partial_reason.is_empty() {
            s.push_str(&format!(" ({})", self.partial_reason));
        }
        s
    }

    /// Compact label for headers, e.g. `2026-11-01→2026-11-07 7d UTC`.
    pub fn short_label(&self) -> String {
        format!("{}→{} {}d {}", self.from, self.to, self.days, self.timezone)
    }

    /// Basis stated next to every monthly projection, e.g. `7d actuals x 30/7`.
    pub fn projection_basis(&self) -> String {
        format!("{}d actuals x {}/{}", self.days, PROJECTION_MONTH_DAYS, self.days)
    }

    /// Scale factor that turns window totals into a 30-day month.
    pub fn monthly_factor(&self) -> f64 {
        PROJECTION_MONTH_DAYS as f64 / self.days.max(1) as f64
    }

    /// The `window` object shared by every JSON output (same keys as `gh-actions-evidence/live/*.metrics.json`).
    pub fn to_json(&self) -> String {
        let reason = if self.partial_reason.is_empty() {
            String::new()
        } else {
            format!(",\"partial_reason\":\"{}\"", json_str(&self.partial_reason))
        };
        format!(
            "{{\"from\":\"{}\",\"to\":\"{}\",\"days\":{},\"timezone\":\"{}\",\"mode\":\"{}\"{}}}",
            self.from, self.to, self.days, self.timezone, self.mode, reason
        )
    }
}

/// Window totals measured over the in-window runs and jobs. Field names match
/// `gh-actions-evidence/live/*.metrics.json` exactly.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowMetrics {
    pub repo: String,
    pub window: ReportWindow,
    /// Completed, non-skipped workflow runs in the window.
    pub runs: usize,
    pub workflows_total: usize,
    pub workflows_active: usize,
    /// Every job returned for in-window runs, including skipped ones.
    pub jobs_all: usize,
    /// Jobs that ran (non-skipped).
    pub job_runs: usize,
    /// GitHub billing rule: each job rounded up to the whole minute (min 1 minute when it ran).
    pub billed_minutes: u64,
    pub avg_job_s: u64,
    pub avg_queue_s: u64,
    pub failure_rate_pct: f64,
    pub failed_minutes: u64,
    /// Billed minutes keyed by the job's runner label (`""` when the job had no labels).
    pub minutes_by_runner: Vec<(String, u64)>,
    /// Runs with at least one billed job. `None` for metrics cached before this field existed.
    pub runs_with_billed: Option<usize>,
    /// Runs whose job list was fetched. Below `runs` only in a partial window; `None` for metrics cached before this field.
    pub runs_measured: Option<usize>,
    /// Billed minutes per job as GitHub names it (workflow, job name, runner label); matrix legs share a row.
    pub jobs: Vec<MeasuredJob>,
}

/// One measured job row: every run's copy of the same named job, grouped by workflow, name and runner label.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MeasuredJob {
    pub workflow: String,
    /// Job name as the API returns it, with any `${{ matrix.* }}` expression left in place.
    pub name: String,
    pub runner: String,
    /// Jobs that ran (non-skipped) in the window.
    pub job_runs: usize,
    /// In-window billed minutes; each job is rounded up to the whole minute before summing.
    pub billed_minutes: u64,
}

impl WindowMetrics {
    /// True when the headline cost is priced from these measured minutes: a window with a length and per-job minutes
    /// to price. A partial window is priced the same way when at least one run's jobs were measured; its headline is
    /// a lower bound (see [`WindowMetrics::coverage_label`]). Metrics cached before per-job minutes were stored, and
    /// partial metrics cached before `runs_measured`, keep the static estimate until they are re-synced.
    pub fn headline_is_measured(&self) -> bool {
        let coverage_ok = match self.window.mode.as_str() {
            "full" | "sampled" => true,
            "partial" => self.runs_measured.is_some_and(|n| n > 0),
            _ => false,
        };
        coverage_ok
            && self.window.days > 0
            && (!self.jobs.is_empty() || self.minutes_by_runner.iter().all(|(_, m)| *m == 0))
    }

    /// `partial: 10 of 12 runs measured` for a partial window; `None` for a full or sampled window.
    pub fn coverage_label(&self) -> Option<String> {
        if self.window.mode != "partial" {
            return None;
        }
        let measured = self.runs_measured.unwrap_or(0);
        Some(format!("partial: {} of {} runs measured", measured, self.runs))
    }

    /// Multiplier that turns in-window totals into a 30-day month.
    pub fn monthly_factor(&self) -> f64 {
        30.0 / self.window.days.max(1) as f64
    }

    /// Metrics JSON with the evidence field names, in the same key order.
    pub fn to_json(&self) -> String {
        let runners = self
            .minutes_by_runner
            .iter()
            .map(|(k, v)| format!("\"{}\":{}", json_str(k), v))
            .collect::<Vec<_>>()
            .join(",");
        let jobs = self
            .jobs
            .iter()
            .map(|j| {
                format!(
                    "{{\"workflow\":\"{}\",\"name\":\"{}\",\"runner\":\"{}\",\"job_runs\":{},\"billed_minutes\":{}}}",
                    json_str(&j.workflow),
                    json_str(&j.name),
                    json_str(&j.runner),
                    j.job_runs,
                    j.billed_minutes
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let runs_with_billed = self.runs_with_billed.map(|n| format!(",\"runs_with_billed\":{}", n)).unwrap_or_default();
        let runs_measured = self.runs_measured.map(|n| format!(",\"runs_measured\":{}", n)).unwrap_or_default();
        format!(
            "{{\"repo\":\"{}\",\"window\":{},\"runs\":{}{}{},\"workflows_total\":{},\"workflows_active\":{},\"jobs_all\":{},\"job_runs\":{},\"billed_minutes\":{},\"avg_job_s\":{},\"avg_queue_s\":{},\"failure_rate_pct\":{},\"failed_minutes\":{},\"minutes_by_runner\":{{{}}},\"jobs\":[{}]}}",
            json_str(&self.repo),
            self.window.to_json(),
            self.runs,
            runs_with_billed,
            runs_measured,
            self.workflows_total,
            self.workflows_active,
            self.jobs_all,
            self.job_runs,
            self.billed_minutes,
            self.avg_job_s,
            self.avg_queue_s,
            fmt_pct(self.failure_rate_pct),
            self.failed_minutes,
            runners,
            jobs
        )
    }

    /// Plain-text totals block shared by the CLI table, Markdown, and HTML renderers.
    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = vec![
            format!("Window          : {}", self.window.caption()),
            format!(
                "Runs / jobs     : {} · {} job runs ({} jobs incl. skipped)",
                self.runs_label(), self.job_runs, self.jobs_all
            ),
            format!(
                "Billed minutes  : {} (failed jobs: {} min, failure rate {}%)",
                self.billed_minutes,
                self.failed_minutes,
                fmt_pct(self.failure_rate_pct)
            ),
            format!("Avg job / queue : {}s / {}s", self.avg_job_s, self.avg_queue_s),
            format!(
                "Workflows       : {} active of {} total",
                self.workflows_active, self.workflows_total
            ),
        ];
        if let Some(cov) = self.coverage_label() {
            lines.insert(1, format!("Coverage        : {}; measured minutes are a lower bound", cov));
        }
        let mut by_runner: Vec<&(String, u64)> = self.minutes_by_runner.iter().filter(|(_, m)| *m > 0).collect();
        by_runner.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (label, mins) in by_runner {
            let name = if label.is_empty() { "(no label)" } else { label.as_str() };
            lines.push(format!("  {:<40} {} min", name, mins));
        }
        lines
    }

    /// `12 runs (8 with billed jobs)`; the parenthesis is omitted for metrics cached without the count.
    pub fn runs_label(&self) -> String {
        match self.runs_with_billed {
            Some(n) => format!("{} runs ({} with billed jobs)", self.runs, n),
            None => format!("{} runs", self.runs),
        }
    }

    /// Parses the object written by [`WindowMetrics::to_json`]. Returns `None` if `raw` has no `repo`.
    pub fn from_json_str(raw: &str) -> Option<Self> {
        let repo = crate::telemetry::parse_str_field(raw, "repo")?;
        let win_raw = json_object_slice(raw, "window").unwrap_or("");
        let window = ReportWindow {
            from: crate::telemetry::parse_str_field(win_raw, "from").unwrap_or_default(),
            to: crate::telemetry::parse_str_field(win_raw, "to").unwrap_or_default(),
            days: crate::telemetry::parse_num_field(win_raw, "days").unwrap_or(0.0) as u32,
            timezone: crate::telemetry::parse_str_field(win_raw, "timezone").unwrap_or_else(|| "UTC".to_string()),
            mode: crate::telemetry::parse_str_field(win_raw, "mode").unwrap_or_else(|| "full".to_string()),
            partial_reason: crate::telemetry::parse_str_field(win_raw, "partial_reason").unwrap_or_default(),
            from_epoch: 0,
            to_epoch: 0,
        };
        let num = |k: &str| crate::telemetry::parse_num_field(raw, k).unwrap_or(0.0);
        let runners_raw = json_object_slice(raw, "minutes_by_runner").unwrap_or("{}");
        let minutes_by_runner = parse_flat_object(runners_raw);
        let jobs = crate::telemetry::iter_json_array_objects(raw, "jobs")
            .into_iter()
            .filter_map(|obj| {
                Some(MeasuredJob {
                    workflow: crate::telemetry::parse_str_field(obj, "workflow")?,
                    name: crate::telemetry::parse_str_field(obj, "name")?,
                    runner: crate::telemetry::parse_str_field(obj, "runner").unwrap_or_default(),
                    job_runs: crate::telemetry::parse_num_field(obj, "job_runs").unwrap_or(0.0) as usize,
                    billed_minutes: crate::telemetry::parse_num_field(obj, "billed_minutes").unwrap_or(0.0) as u64,
                })
            })
            .collect();
        Some(Self {
            repo,
            window,
            runs: num("runs") as usize,
            workflows_total: num("workflows_total") as usize,
            workflows_active: num("workflows_active") as usize,
            jobs_all: num("jobs_all") as usize,
            job_runs: num("job_runs") as usize,
            billed_minutes: num("billed_minutes") as u64,
            avg_job_s: num("avg_job_s") as u64,
            avg_queue_s: num("avg_queue_s") as u64,
            failure_rate_pct: num("failure_rate_pct"),
            failed_minutes: num("failed_minutes") as u64,
            minutes_by_runner,
            runs_with_billed: crate::telemetry::parse_num_field(raw, "runs_with_billed").map(|n| n as usize),
            runs_measured: crate::telemetry::parse_num_field(raw, "runs_measured").map(|n| n as usize),
            jobs,
        })
    }
}

/// Accumulates job-level totals while the sync walks each run's jobs.
#[derive(Debug, Clone, Default)]
pub struct WindowAcc {
    pub jobs_all: usize,
    job_runs: usize,
    failed_jobs: usize,
    billed_mins: u64,
    failed_mins: u64,
    dur_sum_s: u64,
    dur_n: u64,
    queue_sum_s: u64,
    queue_n: u64,
    by_runner: BTreeMap<String, u64>,
    /// Runs (`run_id`) with at least one billed job, from [`WindowAcc::add_run_job`].
    runs_billed: BTreeSet<String>,
    /// (workflow, job name, runner label) -> (job runs, billed minutes).
    by_job: BTreeMap<(String, String, String), (usize, u64)>,
}

impl WindowAcc {
    /// Records one job of `run` and keeps its billed minutes under the job's name, so the per-job table can be
    /// rebuilt from the cache. `workflow` and `job` are the names GitHub returned.
    #[allow(clippy::too_many_arguments)]
    pub fn add_run_job(
        &mut self,
        run: &str,
        workflow: &str,
        job: &str,
        conclusion: &str,
        created: Option<u64>,
        started: Option<u64>,
        completed: Option<u64>,
        runner: &str,
    ) {
        let Some(billed) = self.add_job(conclusion, created, started, completed, runner) else {
            return;
        };
        let entry = self
            .by_job
            .entry((workflow.to_string(), job.to_string(), runner.to_string()))
            .or_insert((0, 0));
        entry.0 += 1;
        entry.1 += billed;
        if billed > 0 {
            self.runs_billed.insert(run.to_string());
        }
    }

    /// Records one non-skipped job. `created`/`started`/`completed` are UTC epoch seconds.
    /// Returns the job's billed minutes, or `None` when the job is not counted as a job run.
    pub fn add_job(&mut self, conclusion: &str, created: Option<u64>, started: Option<u64>, completed: Option<u64>, runner: &str) -> Option<u64> {
        // A cancelled job that ended within 1s of starting never ran a step. The Actions usage page does not
        // list it (supabase 2026-11-22: 27 of the 29 extra job runs), so it is neither a job run nor billed.
        if conclusion == "cancelled" && matches!((started, completed), (Some(st), Some(co)) if co <= st + 1) {
            return None;
        }
        self.job_runs += 1;
        let failed = matches!(conclusion, "failure" | "timed_out");
        if failed {
            self.failed_jobs += 1;
        }
        let entry = self.by_runner.entry(runner.to_string()).or_insert(0);
        if let (Some(c), Some(st)) = (created, started) {
            if st >= c {
                self.queue_sum_s += st - c;
                self.queue_n += 1;
            }
        }
        let mut billed_here = 0;
        if let (Some(st), Some(co)) = (started, completed) {
            if co > st {
                let secs = co - st;
                let billed = secs.div_ceil(60).max(1);
                self.billed_mins += billed;
                self.dur_sum_s += secs;
                self.dur_n += 1;
                *entry += billed;
                billed_here = billed;
                if failed {
                    self.failed_mins += billed;
                }
            }
        }
        Some(billed_here)
    }

    pub fn into_metrics(self, repo: &str, window: ReportWindow, runs: usize, workflows_total: usize, workflows_active: usize) -> WindowMetrics {
        let avg = |sum: u64, n: u64| if n == 0 { 0 } else { (sum as f64 / n as f64).round() as u64 };
        let failure_rate_pct = if self.job_runs == 0 {
            0.0
        } else {
            (self.failed_jobs as f64 * 1000.0 / self.job_runs as f64).round() / 10.0
        };
        WindowMetrics {
            repo: repo.to_string(),
            window,
            runs,
            workflows_total,
            workflows_active,
            jobs_all: self.jobs_all,
            job_runs: self.job_runs,
            billed_minutes: self.billed_mins,
            avg_job_s: avg(self.dur_sum_s, self.dur_n),
            avg_queue_s: avg(self.queue_sum_s, self.queue_n),
            failure_rate_pct,
            failed_minutes: self.failed_mins,
            minutes_by_runner: self.by_runner.into_iter().collect(),
            runs_with_billed: Some(self.runs_billed.len()),
            runs_measured: None,
            jobs: self
                .by_job
                .into_iter()
                .map(|((workflow, name, runner), (job_runs, billed_minutes))| MeasuredJob {
                    workflow,
                    name,
                    runner,
                    job_runs,
                    billed_minutes,
                })
                .collect(),
        }
    }
}

/// The runner key a job is billed under, from one job record in the GitHub API response.
pub(crate) fn job_runner_key(jchunk: &str) -> String {
    let labels = crate::telemetry::job_joined_labels(jchunk);
    let group = crate::telemetry::parse_str_field(jchunk, "runner_group_name").unwrap_or_default();
    let name = crate::telemetry::parse_str_field(jchunk, "runner_name").unwrap_or_default();
    classify_runner(&labels, &group, &name)
}

/// Classifies a job by its labels, then by its runner group and name (the API leaves `labels` empty on some records).
/// Labels win. A job with no labels on a GitHub-hosted runner (group `GitHub Actions`, or a `GitHub Actions N` /
/// `Hosted Compute Agent` name) is billed as `ubuntu-latest`, the default hosted SKU, because the OS is not reported.
/// Any other unlabelled runner is `self-hosted`. With no labels, group or name, the key is `""`: unclassified, not priced.
pub fn classify_runner(joined_labels: &str, runner_group: &str, runner_name: &str) -> String {
    if !joined_labels.is_empty() {
        return joined_labels.to_string();
    }
    let hosted = runner_group == "GitHub Actions"
        || runner_name.starts_with("GitHub Actions")
        || runner_name.starts_with("Hosted Compute Agent");
    if hosted {
        "ubuntu-latest".to_string()
    } else if !runner_group.is_empty() || !runner_name.is_empty() {
        "self-hosted".to_string()
    } else {
        String::new()
    }
}

/// `38` -> `38`, `8.4` -> `8.4` (matches the evidence files' number style).
pub fn fmt_pct(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{:.0}", v)
    } else {
        format!("{:.1}", v)
    }
}

fn json_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Returns the `{...}` text that follows `"key":` (nesting-aware, ignores braces inside strings).
pub(crate) fn json_object_slice<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\":", key);
    let start = raw.find(&needle)? + needle.len();
    let rest = raw[start..].trim_start();
    if !rest.starts_with('{') {
        return None;
    }
    let mut depth = 0usize;
    let mut in_str = false;
    for (i, ch) in rest.char_indices() {
        match ch {
            '"' => in_str = !in_str,
            '{' if !in_str => depth += 1,
            '}' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    return Some(&rest[..=i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Parses `{"label":12,"other":3}` into ordered pairs.
fn parse_flat_object(raw: &str) -> Vec<(String, u64)> {
    let inner = raw.trim().trim_start_matches('{').trim_end_matches('}');
    let mut out = Vec::new();
    let mut parts = inner.split('"');
    // split('"') on `"a":1,"b":2` yields ["", "a", ":1,", "b", ":2"]
    parts.next();
    while let (Some(key), Some(val)) = (parts.next(), parts.next()) {
        // Pretty-printed JSON leaves `" 12,\n    "` here, so trim the whitespace before stripping the comma.
        let num = val.trim_start_matches(':').trim().trim_end_matches(',').trim();
        if let Ok(n) = num.parse::<u64>() {
            out.push((key.to_string(), n));
        }
    }
    out
}

/// `(year, month, day)` from `YYYY-MM-DD`, rejecting impossible dates such as `2026-02-30`.
pub fn parse_ymd(s: &str) -> Result<(i64, u32, u32), String> {
    let bad = || format!("invalid date '{}': expected YYYY-MM-DD (UTC)", s);
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(bad());
    }
    let y: i64 = s[0..4].parse().map_err(|_| bad())?;
    let m: u32 = s[5..7].parse().map_err(|_| bad())?;
    let d: u32 = s[8..10].parse().map_err(|_| bad())?;
    if !(1..=12).contains(&m) || d == 0 {
        return Err(bad());
    }
    if civil_from_days(days_from_civil(y, m, d)) != (y, m, d) {
        return Err(bad());
    }
    Ok((y, m, d))
}

/// `YYYY-MM-DD` (UTC) for a UTC epoch in seconds.
pub fn civil_from_epoch(epoch: u64) -> String {
    let (y, m, d) = civil_from_days((epoch / SECS_PER_DAY) as i64);
    format!("{:04}-{:02}-{:02}", y, m, d)
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m as i64 - 3 } else { m as i64 + 9 };
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`].
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_795_000_000; // 2026-11-17 UTC

    #[test]
    fn civil_round_trip_and_known_epochs() {
        assert_eq!(civil_from_epoch(0), "1970-01-01");
        assert_eq!(civil_from_epoch(951_782_400), "2000-02-29"); // leap day
        for z in [-800_000i64, -1, 0, 1, 20_000, 60_000] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
    }

    #[test]
    fn rejects_impossible_dates() {
        assert!(parse_ymd("2026-02-30").is_err());
        assert!(parse_ymd("2026-13-01").is_err());
        assert!(parse_ymd("2026/11/01").is_err());
        assert_eq!(parse_ymd("2028-02-29").unwrap(), (2028, 2, 29));
    }

    #[test]
    fn absolute_day_is_inclusive_utc() {
        let w = ReportWindow::absolute("2026-11-22", "2026-11-22").unwrap();
        assert_eq!(w.days, 1);
        assert_eq!(w.to_epoch - w.from_epoch, SECS_PER_DAY);
        assert_eq!(civil_from_epoch(w.from_epoch), "2026-11-22");
        let w7 = ReportWindow::absolute("2026-11-01", "2026-11-07").unwrap();
        assert_eq!(w7.days, 7);
        assert_eq!(w7.projection_basis(), "7d actuals x 30/7");
    }

    #[test]
    fn rejects_reversed_and_oversized_windows() {
        assert!(ReportWindow::absolute("2026-11-07", "2026-11-01").is_err());
        assert!(ReportWindow::absolute("2025-01-01", "2026-11-01").is_err());
    }

    #[test]
    fn window_flags_resolve_consistently() {
        let by_window = WindowArgs { window: Some("7d".into()), ..Default::default() }.resolve(NOW).unwrap();
        assert_eq!(by_window.days, 7);
        assert_eq!(by_window.to_epoch, u64::MAX);
        let by_days = WindowArgs::default();
        let mut alias = WindowArgs::default();
        assert!(alias.set("--days", "90"));
        assert_eq!(alias.resolve(NOW).unwrap().days, 90);
        assert!(!alias.set("--bogus", "1"));
        let since = WindowArgs { since: Some("2026-11-01".into()), until: Some("2026-11-07".into()), ..Default::default() };
        assert_eq!(since.resolve(NOW).unwrap().days, 7);
        let from_only = WindowArgs { since: Some("2026-11-15".into()), ..Default::default() };
        assert_eq!(from_only.resolve(NOW).unwrap().to, civil_from_epoch(NOW));
        assert!(by_days.resolve(NOW).is_ok());
    }

    #[test]
    fn conflicting_and_unsupported_flags_are_errors() {
        let conflict = WindowArgs { date: Some("2026-11-22".into()), window: Some("7d".into()), ..Default::default() };
        assert!(conflict.resolve(NOW).is_err());
        let date_and_since = WindowArgs { date: Some("2026-11-22".into()), since: Some("2026-11-01".into()), ..Default::default() };
        assert!(date_and_since.resolve(NOW).unwrap_err().contains("pick one absolute style"));
        let tz = WindowArgs { tz: Some("America/New_York".into()), ..Default::default() };
        assert!(tz.resolve(NOW).unwrap_err().contains("fixed offset"));
        let until_only = WindowArgs { until: Some("2026-11-07".into()), ..Default::default() };
        assert!(until_only.resolve(NOW).is_err());
        assert!(parse_window_days("0d").is_err());
        assert!(parse_window_days("400d").is_err());
        assert_eq!(parse_window_days("30d").unwrap(), 30);
    }

    #[test]
    fn fixed_offset_tz_moves_day_boundaries_and_is_labelled() {
        assert_eq!(parse_tz("utc").unwrap(), (0, "UTC".to_string()));
        assert_eq!(parse_tz("+05:30").unwrap(), (19_800, "+05:30".to_string()));
        assert_eq!(parse_tz("-0800").unwrap(), (-28_800, "-08:00".to_string()));
        assert_eq!(parse_tz("+09").unwrap(), (32_400, "+09:00".to_string()));
        assert!(parse_tz("+25:00").is_err());
        assert!(parse_tz("+05:7").is_err());
        assert!(parse_tz("Europe/Berlin").is_err());

        // 2026-11-22 in UTC+05:30 starts 5.5h earlier in UTC than the UTC day does.
        let day_start = days_from_civil(2026, 11, 22) as u64 * SECS_PER_DAY;
        let ist = WindowArgs { date: Some("2026-11-22".into()), tz: Some("+05:30".into()), ..Default::default() };
        let w = ist.resolve(NOW).unwrap();
        assert_eq!((w.from_epoch, w.to_epoch), (day_start - 19_800, day_start + SECS_PER_DAY - 19_800));
        assert_eq!((w.timezone.as_str(), w.days), ("+05:30", 1));
        assert!(w.caption().contains("+05:30"));
        assert!(w.to_json().contains("\"timezone\":\"+05:30\""));

        // Rolling dates are shown in the requested offset; the window length is unchanged.
        let rolling = WindowArgs { window: Some("7d".into()), tz: Some("-08:00".into()), ..Default::default() };
        let r = rolling.resolve(NOW).unwrap();
        assert_eq!((r.days, r.timezone.as_str()), (7, "-08:00"));
        assert_eq!(r.to, civil_from_epoch(NOW - 28_800));
    }

    #[test]
    fn cancelled_jobs_that_never_ran_are_not_job_runs() {
        let mut acc = WindowAcc::default();
        let t = 1_000_000u64;
        acc.add_job("success", Some(t), Some(t + 2), Some(t + 62), "r");
        acc.add_job("cancelled", Some(t), Some(t + 5), Some(t + 5), "r"); // zero duration
        acc.add_job("cancelled", Some(t), Some(t + 5), Some(t + 4), "r"); // clock skew, negative
        acc.add_job("cancelled", Some(t), Some(t + 5), Some(t + 6), "r"); // 1s
        acc.add_job("cancelled", Some(t), Some(t + 5), Some(t + 7), "r"); // ran 2s, kept
        acc.add_job("success", Some(t), Some(t + 5), Some(t + 6), "r"); // short success, kept
        let m = acc.into_metrics("o/r", ReportWindow::default(), 1, 0, 0);
        assert_eq!(m.job_runs, 3);
        assert_eq!(m.billed_minutes, 3);
    }

    #[test]
    fn metrics_json_uses_evidence_field_names_and_round_trips() {
        let mut acc = WindowAcc::default();
        acc.jobs_all = 3;
        // 61s -> 2 billed minutes, queue 5s, runner "ubuntu-x"
        acc.add_job("success", Some(100), Some(105), Some(166), "ubuntu-x");
        // 60s failure -> 1 billed minute, failed
        acc.add_job("failure", Some(200), Some(200), Some(260), "ubuntu-x");
        let w = ReportWindow::absolute("2026-11-22", "2026-11-22").unwrap();
        let m = acc.into_metrics("astral-sh/uv", w, 2, 5, 4);
        assert_eq!(m.billed_minutes, 3);
        assert_eq!(m.failed_minutes, 1);
        assert_eq!(m.avg_job_s, 61); // (61 + 60) / 2 = 60.5 -> 61
        assert_eq!(m.avg_queue_s, 3); // (5 + 0) / 2 = 2.5 -> 3
        assert_eq!(m.failure_rate_pct, 50.0);
        let json = m.to_json();
        for key in [
            "\"repo\"", "\"window\"", "\"from\"", "\"to\"", "\"days\"", "\"timezone\"", "\"mode\"", "\"runs\"",
            "\"workflows_total\"", "\"workflows_active\"", "\"jobs_all\"", "\"job_runs\"", "\"billed_minutes\"",
            "\"avg_job_s\"", "\"avg_queue_s\"", "\"failure_rate_pct\"", "\"failed_minutes\"", "\"minutes_by_runner\"",
        ] {
            assert!(json.contains(key), "missing {} in {}", key, json);
        }
        assert!(json.contains("\"failure_rate_pct\":50"));
        assert!(json.contains("\"minutes_by_runner\":{\"ubuntu-x\":3}"));
        let back = WindowMetrics::from_json_str(&json).unwrap();
        assert_eq!(back.billed_minutes, 3);
        assert_eq!(back.job_runs, 2);
        assert_eq!(back.window.days, 1);
        assert_eq!(back.minutes_by_runner, vec![("ubuntu-x".to_string(), 3)]);
    }

    #[test]
    fn per_job_rows_and_runs_with_billed_round_trip_through_cache() {
        let mut acc = WindowAcc::default();
        acc.add_run_job("1", "ci", "test", "success", Some(100), Some(105), Some(166), "ubuntu-latest");
        // Ran for zero seconds: counted as a job run, but billed nothing and it does not make its run "billed".
        acc.add_run_job("2", "ci", "test", "success", Some(200), Some(200), Some(200), "ubuntu-latest");
        let m = acc.into_metrics("o/r", ReportWindow::default(), 3, 0, 0);
        assert_eq!(m.runs_with_billed, Some(1));
        assert_eq!(m.runs_label(), "3 runs (1 with billed jobs)");
        assert_eq!(
            m.jobs,
            vec![MeasuredJob {
                workflow: "ci".into(),
                name: "test".into(),
                runner: "ubuntu-latest".into(),
                job_runs: 2,
                billed_minutes: 2,
            }]
        );
        let cached = WindowMetrics::from_json_str(&m.to_json()).expect("cached metrics parse");
        assert_eq!(cached.jobs, m.jobs);
        assert_eq!(cached.runs_with_billed, Some(1));
        // Metrics cached before the field existed: no count is shown, and no job rows.
        let legacy = WindowMetrics::from_json_str(
            r#"{"repo":"o/r","window":{"mode":"full","days":1},"runs":3,"minutes_by_runner":{"ubuntu-latest":2}}"#,
        )
        .expect("legacy metrics parse");
        assert_eq!(legacy.runs_with_billed, None);
        assert_eq!(legacy.runs_label(), "3 runs");
        assert!(legacy.jobs.is_empty());
        assert!(!legacy.headline_is_measured(), "no per-job minutes to price: keep the static estimate");
    }

    #[test]
    fn partial_reason_is_shown_in_caption_and_json() {
        let mut w = ReportWindow::absolute("2026-11-01", "2026-11-07").unwrap();
        assert_eq!(w.caption(), "2026-11-01 → 2026-11-07 · UTC · 7d · full");
        w.mode = "partial".into();
        w.partial_reason = "API page cap hit".into();
        assert!(w.caption().contains("(API page cap hit)"));
        assert!(w.to_json().contains("\"partial_reason\":\"API page cap hit\""));
    }

    #[test]
    fn runner_key_uses_labels_then_group_then_name() {
        assert_eq!(classify_runner("ubuntu-24.04", "GitHub Actions", ""), "ubuntu-24.04");
        assert_eq!(classify_runner("", "GitHub Actions", "GitHub Actions 7"), "ubuntu-latest");
        assert_eq!(classify_runner("", "", "Hosted Compute Agent"), "ubuntu-latest");
        assert_eq!(classify_runner("", "arc-linux-x64", "arc-pod-42"), "self-hosted");
        assert_eq!(classify_runner("", "", "pool-7"), "self-hosted");
        assert_eq!(classify_runner("", "", ""), "");
    }
}
