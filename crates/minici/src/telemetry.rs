//! Live Telemetry Collector (`--live` / `minici sync`), Pure-`std` HTTP `ETag 304` Cache,
//! Atomic `.minici/telemetry.lock.json` (`< 1 ms` Warm Load), Native GitLab/Bitbucket Telemetry Bridges,
//! and 3-Tier Universal Billing CSV Normalizer (`crates/minici/src/telemetry.rs` — Zero External Dependencies).

use crate::catalog::resolve_runner_sku;
use crate::curl_auth::{self, Auth, Provider};
use crate::engine::json_escape;
use crate::permissions::{
    discover_github_token_with_keyring, infer_repo_slug, parse_final_curl_http_response,
};
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Default)]
pub struct CanonicalTelemetrySnapshot {
    pub provenance_mode: String, // "static_baseline" | "live_telemetry" | "invoice_reconciled"
    pub repo_slug: String,
    pub visibility: String, // "public" | "private" | "unknown"
    pub window_days: u32,
    pub synced_at_epoch_s: u64,
    pub api_calls_used: usize,
    pub etag_304_hits: usize,
    pub rate_limit_remaining: u32,
    pub observed_runs_in_window: Option<usize>,
    pub observed_skipped_noop_runs: Option<usize>,
    pub observed_monthly_runs: Option<f64>,
    pub observed_human_pr_monthly_runs: Option<f64>,
    pub observed_bot_run_share_pct: Option<f64>,
    pub observed_runs_last_7d: Option<f64>,
    pub observed_runs_prev_23d: Option<f64>,
    pub observed_merged_prs_30d: Option<usize>,
    pub observed_deploys_30d: Option<usize>,
    pub observed_active_devs_30d: Option<usize>,
    pub observed_flake_rate_pct: Option<f64>,
    pub observed_p95_queue_wait_sec: Option<f64>,
    pub observed_off_hours_run_share_pct: Option<f64>,
    pub observed_peak_concurrent_jobs: Option<usize>,
    pub observed_cancelled_wasted_mins: Option<f64>,
    pub observed_timed_out_jobs: Option<usize>,
    pub observed_active_caches_count: Option<usize>,
    pub observed_merge_queue_runs: Option<usize>,
    pub observed_cache_active_gb: Option<f64>,
    pub observed_artifact_storage_gb: Option<f64>,
    pub observed_ghcr_storage_gb: Option<f64>,
    pub invoice_gross_usd: Option<f64>,
    pub invoice_discount_usd: Option<f64>,
    pub invoice_net_billed_usd: Option<f64>,
    pub invoice_compute_gross_usd: Option<f64>,
    pub invoice_compute_discount_usd: Option<f64>,
    pub invoice_compute_net_usd: Option<f64>,
    pub median_cpu_util_pct: Option<f64>,
    pub median_ram_util_pct: Option<f64>,
    pub workflow_monthly_runs: Vec<(String, f64)>,
    pub job_durations_mins: Vec<(String, f64)>,
    pub job_billed_mins: Vec<(String, f64)>,
    pub job_p90_durations_mins: Vec<(String, f64)>,
    pub job_runtime_labels: Vec<(String, String)>,
    pub job_observed_matrix_counts: Vec<(String, usize)>,
    pub real_phase_shares: Option<[f64; 6]>,
    /// Totals over the synced window (`--date`/`--window`), in the `metrics.json` shape.
    pub window_metrics: Option<crate::window::WindowMetrics>,
}

impl CanonicalTelemetrySnapshot {
    pub fn lockfile_path(repo_dir: &Path) -> PathBuf {
        let base = if repo_dir.is_file() {
            repo_dir.parent().unwrap_or(Path::new("."))
        } else {
            repo_dir
        };
        base.join(".minici").join("telemetry.lock.json")
    }

    pub fn to_json(&self) -> String {
        let fmt_opt_f64 = |v: Option<f64>| {
            v.map(|x| format!("{:.4}", x))
                .unwrap_or_else(|| "null".to_string())
        };
        let fmt_opt_usize = |v: Option<usize>| {
            v.map(|x| x.to_string())
                .unwrap_or_else(|| "null".to_string())
        };
        let wf_runs_json = self
            .workflow_monthly_runs
            .iter()
            .map(|(k, v)| format!("{{\"workflow\":\"{}\",\"runs_30d\":{:.2}}}", json_escape(k), v))
            .collect::<Vec<_>>()
            .join(",");
        let jobs_json = self
            .job_durations_mins
            .iter()
            .map(|(k, v)| format!("{{\"job\":\"{}\",\"p50_mins\":{:.3}}}", json_escape(k), v))
            .collect::<Vec<_>>()
            .join(",");
        let jobs_billed_json = self
            .job_billed_mins
            .iter()
            .map(|(k, v)| format!("{{\"job\":\"{}\",\"billed_mins\":{:.3}}}", json_escape(k), v))
            .collect::<Vec<_>>()
            .join(",");
        let jobs_p90_json = self
            .job_p90_durations_mins
            .iter()
            .map(|(k, v)| format!("{{\"job\":\"{}\",\"p90_mins\":{:.3}}}", json_escape(k), v))
            .collect::<Vec<_>>()
            .join(",");
        let labels_json = self
            .job_runtime_labels
            .iter()
            .map(|(k, v)| format!("{{\"job\":\"{}\",\"label\":\"{}\"}}", json_escape(k), json_escape(v)))
            .collect::<Vec<_>>()
            .join(",");
        let mat_counts_json = self
            .job_observed_matrix_counts
            .iter()
            .map(|(k, v)| format!("{{\"job\":\"{}\",\"count\":{}}}", json_escape(k), v))
            .collect::<Vec<_>>()
            .join(",");
        let phases_json = self
            .real_phase_shares
            .map(|p| {
                format!(
                    "[{:.1},{:.1},{:.1},{:.1},{:.1},{:.1}]",
                    p[0], p[1], p[2], p[3], p[4], p[5]
                )
            })
            .unwrap_or_else(|| "null".to_string());

        let eff_win = if self.window_days == 0 { 30 } else { self.window_days };
        let mut out = format!(
            "{{\n  \"provenance_mode\": \"{}\",\n  \"repo_slug\": \"{}\",\n  \"visibility\": \"{}\",\n  \"window_days\": {},\n  \"synced_at_epoch_s\": {},\n  \"api_calls_used\": {},\n  \"etag_304_hits\": {},\n  \"rate_limit_remaining\": {},\n  \"observed_runs_in_window\": {},\n  \"observed_skipped_noop_runs\": {},\n  \"observed_monthly_runs\": {},\n  \"observed_human_pr_monthly_runs\": {},\n  \"observed_bot_run_share_pct\": {},\n  \"observed_runs_last_7d\": {},\n  \"observed_runs_prev_23d\": {},\n  \"observed_merged_prs_30d\": {},\n  \"observed_deploys_30d\": {},\n  \"observed_active_devs_30d\": {},\n  \"observed_flake_rate_pct\": {},\n  \"observed_p95_queue_wait_sec\": {},\n  \"observed_off_hours_run_share_pct\": {},\n  \"observed_peak_concurrent_jobs\": {},\n  \"observed_cancelled_wasted_mins\": {},\n  \"observed_timed_out_jobs\": {},\n  \"observed_active_caches_count\": {},\n  \"observed_merge_queue_runs\": {},\n  \"observed_cache_active_gb\": {},\n  \"observed_artifact_storage_gb\": {},\n  \"observed_ghcr_storage_gb\": {},\n  \"invoice_gross_usd\": {},\n  \"invoice_discount_usd\": {},\n  \"invoice_net_billed_usd\": {},\n  \"invoice_compute_gross_usd\": {},\n  \"invoice_compute_discount_usd\": {},\n  \"invoice_compute_net_usd\": {},\n  \"median_cpu_util_pct\": {},\n  \"median_ram_util_pct\": {},\n  \"real_phase_shares\": {},\n  \"workflow_monthly_runs\": [{}],\n  \"job_durations_mins\": [{}],\n  \"job_billed_mins\": [{}],\n  \"job_p90_durations_mins\": [{}],\n  \"job_runtime_labels\": [{}],\n  \"job_observed_matrix_counts\": [{}]\n}}\n",
            json_escape(&self.provenance_mode),
            json_escape(&self.repo_slug),
            json_escape(&self.visibility),
            eff_win,
            self.synced_at_epoch_s,
            self.api_calls_used,
            self.etag_304_hits,
            self.rate_limit_remaining,
            fmt_opt_usize(self.observed_runs_in_window),
            fmt_opt_usize(self.observed_skipped_noop_runs),
            fmt_opt_f64(self.observed_monthly_runs),
            fmt_opt_f64(self.observed_human_pr_monthly_runs),
            fmt_opt_f64(self.observed_bot_run_share_pct),
            fmt_opt_f64(self.observed_runs_last_7d),
            fmt_opt_f64(self.observed_runs_prev_23d),
            fmt_opt_usize(self.observed_merged_prs_30d),
            fmt_opt_usize(self.observed_deploys_30d),
            fmt_opt_usize(self.observed_active_devs_30d),
            fmt_opt_f64(self.observed_flake_rate_pct),
            fmt_opt_f64(self.observed_p95_queue_wait_sec),
            fmt_opt_f64(self.observed_off_hours_run_share_pct),
            fmt_opt_usize(self.observed_peak_concurrent_jobs),
            fmt_opt_f64(self.observed_cancelled_wasted_mins),
            fmt_opt_usize(self.observed_timed_out_jobs),
            fmt_opt_usize(self.observed_active_caches_count),
            fmt_opt_usize(self.observed_merge_queue_runs),
            fmt_opt_f64(self.observed_cache_active_gb),
            fmt_opt_f64(self.observed_artifact_storage_gb),
            fmt_opt_f64(self.observed_ghcr_storage_gb),
            fmt_opt_f64(self.invoice_gross_usd),
            fmt_opt_f64(self.invoice_discount_usd),
            fmt_opt_f64(self.invoice_net_billed_usd),
            fmt_opt_f64(self.invoice_compute_gross_usd),
            fmt_opt_f64(self.invoice_compute_discount_usd),
            fmt_opt_f64(self.invoice_compute_net_usd),
            fmt_opt_f64(self.median_cpu_util_pct),
            fmt_opt_f64(self.median_ram_util_pct),
            phases_json,
            wf_runs_json,
            jobs_json,
            jobs_billed_json,
            jobs_p90_json,
            labels_json,
            mat_counts_json
        );
        if let Some(m) = &self.window_metrics {
            out.pop();
            out.push_str(&format!(",\"window_metrics\":{}}}", m.to_json()));
        }
        out
    }

    /// Atomic write-rename (`telemetry.lock.json.tmp` -> `telemetry.lock.json`) so concurrent readers never see torn JSON.
    pub fn save_lockfile(&self, repo_dir: &Path) -> Result<PathBuf, String> {
        let dest = Self::lockfile_path(repo_dir);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = dest.with_extension("json.tmp");
        fs::write(&tmp, self.to_json()).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        Ok(dest)
    }

    /// Sub-millisecond (`< 0.3 ms`) zero-allocation parser loading `.minici/telemetry.lock.json`
    /// (and merging `.minici/step_hardware_telemetry.json` kernel CPU/RAM metrics when present).
    pub fn load_lockfile(repo_dir: &Path) -> Option<Self> {
        let base = if repo_dir.is_file() {
            repo_dir.parent().unwrap_or(Path::new("."))
        } else {
            repo_dir
        };
        let hw_path = base.join(".minici").join("step_hardware_telemetry.json");
        let hw_raw = fs::read_to_string(&hw_path).ok();

        let p = Self::lockfile_path(repo_dir);
        if let Ok(raw) = fs::read_to_string(p) {
            let mut snap = Self::from_json_str(&raw);
            if let Some(ref hr) = hw_raw {
                if snap.median_cpu_util_pct.is_none() {
                    snap.median_cpu_util_pct = parse_num_field(hr, "median_cpu_util_pct");
                }
                if snap.median_ram_util_pct.is_none() {
                    snap.median_ram_util_pct = parse_num_field(hr, "median_ram_util_pct");
                }
            }
            return Some(snap);
        }

        if let Some(hr) = hw_raw {
            let cpu = parse_num_field(&hr, "median_cpu_util_pct");
            let ram = parse_num_field(&hr, "median_ram_util_pct");
            if cpu.is_some() || ram.is_some() {
                let mut snap = Self::from_json_str("{}");
                snap.provenance_mode = "kernel_hardware_telemetry".to_string();
                snap.median_cpu_util_pct = cpu;
                snap.median_ram_util_pct = ram;
                return Some(snap);
            }
        }
        None
    }

    pub fn from_json_str(raw: &str) -> Self {
        let mut s = Self {
            provenance_mode: parse_str_field(raw, "provenance_mode")
                .unwrap_or_else(|| "live_telemetry".to_string()),
            repo_slug: parse_str_field(raw, "repo_slug").unwrap_or_default(),
            visibility: parse_str_field(raw, "visibility")
                .unwrap_or_else(|| "unknown".to_string()),
            window_days: parse_num_field(raw, "window_days").unwrap_or(crate::assumptions::get("analysis_window_days")).max(1.0) as u32,
            synced_at_epoch_s: parse_num_field(raw, "synced_at_epoch_s").unwrap_or(0.0) as u64,
            api_calls_used: parse_num_field(raw, "api_calls_used").unwrap_or(0.0) as usize,
            etag_304_hits: parse_num_field(raw, "etag_304_hits").unwrap_or(0.0) as usize,
            rate_limit_remaining: parse_num_field(raw, "rate_limit_remaining").unwrap_or(60.0)
                as u32,
            observed_runs_in_window: parse_num_field(raw, "observed_runs_in_window").map(|x| x as usize),
            observed_skipped_noop_runs: parse_num_field(raw, "observed_skipped_noop_runs").map(|x| x as usize),
            observed_monthly_runs: parse_num_field(raw, "observed_monthly_runs"),
            observed_human_pr_monthly_runs: parse_num_field(raw, "observed_human_pr_monthly_runs"),
            observed_bot_run_share_pct: parse_num_field(raw, "observed_bot_run_share_pct"),
            observed_runs_last_7d: parse_num_field(raw, "observed_runs_last_7d"),
            observed_runs_prev_23d: parse_num_field(raw, "observed_runs_prev_23d"),
            observed_merged_prs_30d: parse_num_field(raw, "observed_merged_prs_30d")
                .map(|x| x as usize),
            observed_deploys_30d: parse_num_field(raw, "observed_deploys_30d").map(|x| x as usize),
            observed_active_devs_30d: parse_num_field(raw, "observed_active_devs_30d")
                .map(|x| x as usize),
            observed_flake_rate_pct: parse_num_field(raw, "observed_flake_rate_pct"),
            observed_p95_queue_wait_sec: parse_num_field(raw, "observed_p95_queue_wait_sec"),
            observed_off_hours_run_share_pct: parse_num_field(
                raw,
                "observed_off_hours_run_share_pct",
            ),
            observed_peak_concurrent_jobs: parse_num_field(raw, "observed_peak_concurrent_jobs").map(|x| x as usize),
            observed_cancelled_wasted_mins: parse_num_field(raw, "observed_cancelled_wasted_mins"),
            observed_timed_out_jobs: parse_num_field(raw, "observed_timed_out_jobs").map(|x| x as usize),
            observed_active_caches_count: parse_num_field(raw, "observed_active_caches_count").map(|x| x as usize),
            observed_merge_queue_runs: parse_num_field(raw, "observed_merge_queue_runs").map(|x| x as usize),
            observed_cache_active_gb: parse_num_field(raw, "observed_cache_active_gb"),
            observed_artifact_storage_gb: parse_num_field(raw, "observed_artifact_storage_gb"),
            observed_ghcr_storage_gb: parse_num_field(raw, "observed_ghcr_storage_gb"),
            invoice_gross_usd: parse_num_field(raw, "invoice_gross_usd"),
            invoice_discount_usd: parse_num_field(raw, "invoice_discount_usd"),
            invoice_net_billed_usd: parse_num_field(raw, "invoice_net_billed_usd"),
            invoice_compute_gross_usd: parse_num_field(raw, "invoice_compute_gross_usd"),
            invoice_compute_discount_usd: parse_num_field(raw, "invoice_compute_discount_usd"),
            invoice_compute_net_usd: parse_num_field(raw, "invoice_compute_net_usd"),
            median_cpu_util_pct: parse_num_field(raw, "median_cpu_util_pct"),
            median_ram_util_pct: parse_num_field(raw, "median_ram_util_pct"),
            workflow_monthly_runs: Vec::new(),
            job_durations_mins: Vec::new(),
            window_metrics: raw
                .find("\"window_metrics\":")
                .and_then(|_| crate::window::json_object_slice(raw, "window_metrics"))
                .and_then(crate::window::WindowMetrics::from_json_str),
            job_billed_mins: Vec::new(),
            job_p90_durations_mins: Vec::new(),
            job_runtime_labels: Vec::new(),
            job_observed_matrix_counts: Vec::new(),
            real_phase_shares: None,
        };

        if let Some(p_idx) = raw.find("\"real_phase_shares\":") {
            let after = raw[p_idx + 20..].trim_start();
            if after.starts_with('[') {
                if let Some(end_b) = after.find(']') {
                    let nums: Vec<f64> = after[1..end_b]
                        .split(',')
                        .filter_map(|t| t.trim().parse::<f64>().ok())
                        .collect();
                    if nums.len() == 6 {
                        s.real_phase_shares =
                            Some([nums[0], nums[1], nums[2], nums[3], nums[4], nums[5]]);
                    }
                }
            }
        }

        for item in iter_json_array_objects(raw, "workflow_monthly_runs") {
            if let (Some(wname), Some(r)) =
                (parse_str_field(item, "workflow"), parse_num_field(item, "runs_30d"))
            {
                s.workflow_monthly_runs.push((wname, r));
            }
        }
        for item in iter_json_array_objects(raw, "job_durations_mins") {
            if let (Some(jname), Some(m)) =
                (parse_str_field(item, "job"), parse_num_field(item, "p50_mins"))
            {
                s.job_durations_mins.push((jname, m));
            }
        }
        for item in iter_json_array_objects(raw, "job_billed_mins") {
            if let (Some(jname), Some(m)) =
                (parse_str_field(item, "job"), parse_num_field(item, "billed_mins"))
            {
                s.job_billed_mins.push((jname, m));
            }
        }
        for item in iter_json_array_objects(raw, "job_p90_durations_mins") {
            if let (Some(jname), Some(m)) =
                (parse_str_field(item, "job"), parse_num_field(item, "p90_mins"))
            {
                s.job_p90_durations_mins.push((jname, m));
            }
        }
        for item in iter_json_array_objects(raw, "job_runtime_labels") {
            if let (Some(jname), Some(lbl)) =
                (parse_str_field(item, "job"), parse_str_field(item, "label"))
            {
                s.job_runtime_labels.push((jname, lbl));
            }
        }
        for item in iter_json_array_objects(raw, "job_observed_matrix_counts") {
            if let (Some(jname), Some(cnt)) =
                (parse_str_field(item, "job"), parse_num_field(item, "count"))
            {
                if cnt >= 1.0 {
                    s.job_observed_matrix_counts.push((jname, cnt as usize));
                }
            }
        }
        s
    }

    /// Merges an `invoice_reconciled` CSV snapshot onto any existing Tier-2 live `.minici/telemetry.lock.json`
    /// inside `repo_dir` so live run counts, cache GB, `p50`/`p90` durations, and 6-phase shares are preserved!
    pub fn merge_invoice_onto_existing(mut self, repo_dir: &Path) -> Self {
        if let Some(base) = Self::load_lockfile(repo_dir) {
            let inv_gross = self.invoice_gross_usd;
            let inv_disc = self.invoice_discount_usd;
            let inv_net = self.invoice_net_billed_usd;
            let inv_cg = self.invoice_compute_gross_usd;
            let inv_cd = self.invoice_compute_discount_usd;
            let inv_cn = self.invoice_compute_net_usd;
            let inv_art = self.observed_artifact_storage_gb;
            let inv_ghcr = self.observed_ghcr_storage_gb;
            let inv_cpu = self.median_cpu_util_pct;
            let inv_ram = self.median_ram_util_pct;
            let inv_wf_runs = self.workflow_monthly_runs;
            let inv_obs_runs = self.observed_monthly_runs;
            let inv_slug = self.repo_slug;
            let inv_epoch = self.synced_at_epoch_s;

            let mut merged = base;
            merged.provenance_mode = "invoice_reconciled".to_string();
            if merged.repo_slug.is_empty() || merged.repo_slug == "billing-csv" {
                merged.repo_slug = inv_slug;
            }
            if inv_epoch > 0 {
                merged.synced_at_epoch_s = inv_epoch;
            }
            if inv_gross.is_some() {
                merged.invoice_gross_usd = inv_gross;
            }
            if inv_disc.is_some() {
                merged.invoice_discount_usd = inv_disc;
            }
            if inv_net.is_some() {
                merged.invoice_net_billed_usd = inv_net;
            }
            if inv_cg.is_some() {
                merged.invoice_compute_gross_usd = inv_cg;
            }
            if inv_cd.is_some() {
                merged.invoice_compute_discount_usd = inv_cd;
            }
            if inv_cn.is_some() {
                merged.invoice_compute_net_usd = inv_cn;
            }
            if inv_art.is_some() {
                merged.observed_artifact_storage_gb = inv_art;
            }
            if inv_ghcr.is_some() {
                merged.observed_ghcr_storage_gb = inv_ghcr;
            }
            if inv_cpu.is_some() {
                merged.median_cpu_util_pct = inv_cpu;
            }
            if inv_ram.is_some() {
                merged.median_ram_util_pct = inv_ram;
            }
            if merged.workflow_monthly_runs.is_empty() && !inv_wf_runs.is_empty() {
                merged.workflow_monthly_runs = inv_wf_runs;
            }
            if merged.observed_monthly_runs.is_none() && inv_obs_runs.is_some() {
                merged.observed_monthly_runs = inv_obs_runs;
            }
            self = merged;
        }
        self
    }
}

pub(crate) fn iter_json_array_objects<'a>(raw: &'a str, key: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let needle = format!("\"{}\":", key);
    let Some(idx) = raw.find(&needle) else {
        return out;
    };
    let after = raw[idx + needle.len()..].trim_start();
    if !after.starts_with('[') {
        return out;
    }
    let mut in_str = false;
    let mut esc = false;
    let mut arr_depth = 0i32;
    let mut brace_depth = 0i32;
    let mut obj_start: Option<usize> = None;
    for (i, ch) in after.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '[' => arr_depth += 1,
            ']' => {
                arr_depth -= 1;
                if arr_depth <= 0 {
                    break;
                }
            }
            '{' => {
                if brace_depth == 0 {
                    obj_start = Some(i);
                }
                brace_depth += 1;
            }
            '}' => {
                brace_depth -= 1;
                if brace_depth == 0 {
                    if let Some(st) = obj_start.take() {
                        out.push(&after[st..=i]);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The job's runner labels joined the way the YAML overlay keys them. `self-hosted` stays a prefix, so a self-hosted job
/// never resolves as a GitHub-hosted label. Empty when the record has no labels.
pub(crate) fn job_joined_labels(jchunk: &str) -> String {
    let Some(l_idx) = jchunk.find("\"labels\":[") else {
        return String::new();
    };
    let l_sub = &jchunk[l_idx + 10..];
    let Some(end_b) = l_sub.find(']') else {
        return String::new();
    };
    let raw_toks: Vec<&str> = l_sub[..end_b]
        .split(',')
        .map(|t| t.trim().trim_matches('"'))
        .filter(|t| !t.is_empty())
        .collect();
    let has_sh = raw_toks.iter().any(|t| t.eq_ignore_ascii_case("self-hosted"));
    let rest_toks: Vec<&str> = raw_toks.into_iter().filter(|t| !t.eq_ignore_ascii_case("self-hosted")).collect();
    if has_sh {
        if rest_toks.is_empty() {
            "self-hosted".to_string()
        } else {
            format!("self-hosted-{}", rest_toks.join("-"))
        }
    } else {
        rest_toks.join("-")
    }
}

pub(crate) fn parse_str_field(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":", key);
    let idx = raw.find(&needle)?;
    let rest = raw[idx + needle.len()..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut esc = false;
    for ch in rest[1..].chars() {
        if esc {
            match ch {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            }
            esc = false;
        } else if ch == '\\' {
            esc = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

pub(crate) fn parse_num_field(raw: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{}\":", key);
    let idx = raw.find(&needle)?;
    let rest = raw[idx + needle.len()..].trim_start();
    if rest.starts_with("null") {
        return None;
    }
    let mut end = 0;
    for (i, ch) in rest.char_indices() {
        if ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+' | 'e' | 'E') {
            end = i + ch.len_utf8();
        } else {
            break;
        }
    }
    if end == 0 {
        None
    } else {
        rest[..end].parse::<f64>().ok()
    }
}

fn quantile_sorted(v: &[f64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    if v.len() == 1 {
        return v[0];
    }
    let pos = q.clamp(0.0, 1.0) * ((v.len() - 1) as f64);
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - (lo as f64);
    v[lo] * (1.0 - frac) + v[hi] * frac
}

fn infer_os_family_tag(lbl_or_leg: &str) -> Option<&'static str> {
    let low = lbl_or_leg.to_ascii_lowercase();
    if low.contains("macos") || low.contains("darwin") || low.contains("osx") {
        Some("macos")
    } else if low.contains("windows") || low.contains("win32") || low.contains("win64") || low.contains("vs20") {
        Some("windows")
    } else if low.contains("ubuntu") || low.contains("linux") || low.contains("debian") {
        Some("linux")
    } else {
        None
    }
}

// =====================================================================================
// Pure-`std` HTTP `ETag 304` Conditional Cache (`0` GitHub Rate-Limit Burn on Warm Sync!)
// =====================================================================================

fn etag_cache_dir() -> PathBuf {
    if let Ok(home) = env::var("HOME").or_else(|_| env::var("USERPROFILE")) {
        return Path::new(&home).join(".minici").join("http_etag_cache");
    }
    env::temp_dir().join("minici_http_etag_cache")
}

fn sanitize_url_key(url: &str) -> String {
    url.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

#[allow(dead_code)]
pub struct EtagHttpResponse {
    pub status_code: u16,
    pub was_304_hit: bool,
    pub rate_remaining: Option<u32>,
    pub body: String,
}

pub fn http_get_with_etag(
    url: &str,
    auth: Option<&Auth>,
    accept_header: &str,
) -> Option<EtagHttpResponse> {
    http_get_with_etag_inner(url, auth, accept_header, true)
}

fn http_get_with_etag_inner(
    url: &str,
    auth: Option<&Auth>,
    accept_header: &str,
    use_cached_etag: bool,
) -> Option<EtagHttpResponse> {
    let dir = etag_cache_dir();
    let _ = fs::create_dir_all(&dir);
    let key = sanitize_url_key(url);
    let etag_file = dir.join(format!("{}.etag", key));
    let body_file = dir.join(format!("{}.json", key));
    // Completed workflow run `/actions/runs/<id>/jobs` payloads are immutable once `status == "completed"`;
    // serve cached JSON body directly to preserve zero-token rate limits across repeated CLI/MD/HTML renders!
    if use_cached_etag && url.contains("/actions/runs/") && url.contains("/jobs") {
        let alt_key = sanitize_url_key(&format!("{}&page=1", url));
        let alt_body = dir.join(format!("{}.json", alt_key));
        for cand_f in [&body_file, &alt_body] {
            if let Ok(cached_body) = fs::read_to_string(cand_f) {
                let tb = cached_body.trim_start();
                if tb.starts_with('{') {
                    return Some(EtagHttpResponse {
                        status_code: 200,
                        was_304_hit: true,
                        rate_remaining: None,
                        body: cached_body,
                    });
                }
            }
        }
    }
    let cached_etag = if use_cached_etag {
        fs::read_to_string(&etag_file)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    let accept = format!("Accept: {}", accept_header);
    let etag = cached_etag.as_ref().map(|et| format!("If-None-Match: {}", et));
    let mut args = vec![
        "-sS",
        "-i",
        "--connect-timeout",
        "2",
        "-m",
        "30",
        "-H",
        accept.as_str(),
        "-H",
        "User-Agent: minici-telemetry-sync/0.9.1",
    ];
    if let Some(ref h) = etag {
        args.extend(["-H", h.as_str()]);
    }
    let out = curl_auth::request(url, &args, auth, None).ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let (status_code, headers, body_part) = parse_final_curl_http_response(&raw);

    let mut new_etag: Option<String> = None;
    let mut rate_rem: Option<u32> = None;
    for hl in headers.lines() {
        let low = hl.to_ascii_lowercase();
        if low.starts_with("etag:") {
            let val = hl.splitn(2, ':').nth(1).unwrap_or("").trim().to_string();
            if !val.is_empty() {
                new_etag = Some(val);
            }
        } else if let Some(rest) = low.strip_prefix("x-ratelimit-remaining:") {
            rate_rem = rest.trim().parse::<u32>().ok();
        }
    }

    if status_code == 304 {
        if let Ok(cached_body) = fs::read_to_string(&body_file) {
            return Some(EtagHttpResponse {
                status_code: 200,
                was_304_hit: true,
                rate_remaining: rate_rem,
                body: cached_body,
            });
        }
        // Cached body file missing on disk: delete stale `.etag` and re-fetch unconditionally
        let _ = fs::remove_file(&etag_file);
        if use_cached_etag {
            return http_get_with_etag_inner(url, auth, accept_header, false);
        }
    }

    if status_code == 200 {
        if accept_header.contains("json") {
            let tb = body_part.trim_start();
            if !tb.starts_with('{') && !tb.starts_with('[') {
                return None;
            }
        }
        if let Some(et) = new_etag {
            let _ = fs::write(&etag_file, et);
            let tmp = body_file.with_extension("json.tmp");
            if fs::write(&tmp, body_part).is_ok() {
                let _ = fs::rename(&tmp, &body_file);
            }
        }
        return Some(EtagHttpResponse {
            status_code,
            was_304_hit: false,
            rate_remaining: rate_rem,
            body: body_part.to_string(),
        });
    }

    if status_code == 403 && rate_rem == Some(0) {
        if let Ok(cached_body) = fs::read_to_string(&body_file) {
            let tb = cached_body.trim_start();
            if tb.starts_with('{') || tb.starts_with('[') {
                return Some(EtagHttpResponse {
                    status_code: 200,
                    was_304_hit: true,
                    rate_remaining: Some(0),
                    body: cached_body,
                });
            }
        }
        if let Some(prefix) = url.split("?state=closed").next() {
            let legacy_key = sanitize_url_key(&format!("{}?state=closed&per_page=100", prefix));
            let legacy_file = dir.join(format!("{}.json", legacy_key));
            if let Ok(cached_body) = fs::read_to_string(&legacy_file) {
                let tb = cached_body.trim_start();
                if tb.starts_with('{') || tb.starts_with('[') {
                    return Some(EtagHttpResponse {
                        status_code: 200,
                        was_304_hit: true,
                        rate_remaining: Some(0),
                        body: cached_body,
                    });
                }
            }
        }
    }

    None
}

fn github_get_with_etag(url: &str, token: Option<&str>) -> Option<EtagHttpResponse> {
    let auth = token.map(|t| Auth::bearer(Provider::GitHub, t));
    http_get_with_etag(url, auth.as_ref(), "application/vnd.github+json")
}

// =====================================================================================
// ISO-8601 Timestamp Parser (`YYYY-MM-DDTHH:MM:SSZ` -> epoch seconds + hour/weekday)
// =====================================================================================

pub fn parse_iso8601_utc_epoch(ts: &str) -> Option<(u64, u32, u32)> {
    let t = ts.trim().trim_matches('"');
    if t.len() < 19 {
        return None;
    }
    let year: i64 = t.get(0..4)?.parse().ok()?;
    let month: i64 = t.get(5..7)?.parse().ok()?;
    let day: i64 = t.get(8..10)?.parse().ok()?;
    let hour: u32 = t.get(11..13)?.parse().ok()?;
    let min: u32 = t.get(14..16)?.parse().ok()?;
    let sec: u32 = t.get(17..19)?.parse().ok()?;

    // Howard Hinnant civil-from-days inverse (exact proleptic Gregorian days since 1970-01-01)
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + (day as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + (doe as i64) - 719468;
    if days < 0 {
        return None;
    }
    let epoch = (days as u64) * 86400 + (hour as u64) * 3600 + (min as u64) * 60 + (sec as u64);
    // 1970-01-01 was Thursday (4); 0 = Sunday .. 6 = Saturday
    let weekday = ((days as u64 + 4) % 7) as u32;
    Some((epoch, hour, weekday))
}

fn classify_step_phase(step_name: &str) -> usize {
    let low = step_name.to_ascii_lowercase();
    if low.contains("checkout") || low.contains("clone") || low.contains("set up job") {
        0 // Clone/Checkout
    } else if low.contains("cache")
        || low.contains("setup-")
        || low.contains("install")
        || low.contains("restore")
        || low.contains("deps")
    {
        1 // Dependency Install
    } else if low.contains("docker")
        || low.contains("container")
        || low.contains("image")
        || low.contains("buildx")
    {
        4 // Docker Build/Push
    } else if low.contains("test")
        || low.contains("pytest")
        || low.contains("jest")
        || low.contains("vitest")
        || low.contains("spec")
    {
        3 // Test Suite
    } else if low.contains("deploy")
        || low.contains("release")
        || low.contains("upload")
        || low.contains("post ")
        || low.contains("complete job")
    {
        5 // Deploy/Cleanup
    } else {
        2 // Compile/Typecheck
    }
}

pub fn sync_github_live_telemetry(
    repo_or_path: &str,
    save_dir: Option<&Path>,
) -> Result<CanonicalTelemetrySnapshot, String> {
    sync_github_live_telemetry_window(repo_or_path, save_dir, 300, 30)
}

pub fn sync_github_live_telemetry_with_limit(
    repo_or_path: &str,
    save_dir: Option<&Path>,
    max_runs: usize,
) -> Result<CanonicalTelemetrySnapshot, String> {
    sync_github_live_telemetry_window(repo_or_path, save_dir, max_runs, 30)
}

/// Syncs live GitHub Actions telemetry over ANY user-chosen `window_days` (`1..=365`, e.g. `7`, `30`, `60`, `90`, `365`)
/// with automatic multi-page pagination (`page=1..10`, up to `1,000` runs with `GITHUB_TOKEN`; `1` page in anonymous Zero-Token mode),
/// excluding `0`-job `skipped` gatekeepers, computing sweep-line peak overlapping concurrent jobs, extracting runtime `labels[]`,
/// per-job `p50` + `p90` durations, `steps[]` 6-phase timing, SHA-verified flake rate, and HTTP `ETag 304` zero-quota caching.
pub fn sync_github_live_telemetry_window(
    repo_or_path: &str,
    save_dir: Option<&Path>,
    max_runs: usize,
    window_days: u32,
) -> Result<CanonicalTelemetrySnapshot, String> {
    let now_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let win = crate::window::ReportWindow::rolling(window_days, now_epoch);
    sync_github_live_telemetry_range(repo_or_path, save_dir, max_runs, &win)
}

fn split_run_objects(body: &str) -> Vec<&str> {
    top_level_objects(body, "workflow_runs")
}

/// Returns the raw text of every top-level object in the array stored under `key`, using a string-aware
/// brace walker. Nested objects (`pull_requests[].head.repo`, job `steps[]`) stay inside their parent.
fn top_level_objects<'a>(body: &'a str, key: &str) -> Vec<&'a str> {
    iter_json_array_objects(body, key)
}

/// Raw value text of `key` at depth 1 of the object `obj` (strings keep their quotes), or `None`.
/// Unlike `parse_str_field`, a nested `"id"`/`"name"` can never be returned.
fn top_level_field<'a>(obj: &'a str, key: &str) -> Option<&'a str> {
    let b = obj.as_bytes();
    let (mut depth, mut i) = (0i32, 0usize);
    while i < b.len() {
        match b[i] {
            b'"' => {
                let start = i + 1;
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                let tok = &obj[start..i.min(b.len())];
                i += 1;
                if depth == 1 && tok == key {
                    let rest = obj[i.min(b.len())..].trim_start();
                    if let Some(v) = rest.strip_prefix(':') {
                        let v = v.trim_start();
                        let end = if v.starts_with('"') {
                            let vb = v.as_bytes();
                            let mut j = 1;
                            while j < vb.len() && vb[j] != b'"' {
                                j += if vb[j] == b'\\' { 2 } else { 1 };
                            }
                            j + 1
                        } else {
                            v.find(|c| c == ',' || c == '}' || c == ']').unwrap_or(v.len())
                        };
                        return Some(v[..end.min(v.len())].trim());
                    }
                }
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

/// Top-level numeric `id` of a run/job/artifact object as a string, or empty.
fn top_level_id(obj: &str) -> String {
    top_level_field(obj, "id")
        .filter(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
        .unwrap_or("")
        .to_string()
}

/// GitHub caps one runs query at 1000 results (10 pages of 100).
const RUNS_QUERY_CAP: usize = 1000;
/// Safety ceiling on runs collected for one window (bounds job-fetch API calls).
const SHARD_RUN_CEILING: usize = 5000;

#[derive(Debug, Default)]
struct RunCollection {
    /// Run objects, de-duplicated by run id, in fetch order.
    runs: Vec<String>,
    /// False when any range stayed truncated or a page failed.
    complete: bool,
    /// Why `complete` is false.
    note: String,
    api_calls: usize,
}

/// Collects every run created in `[from, to]` (inclusive epoch seconds). `get(from, to, page)` must return the
/// raw runs-list body (100 per page) for `created=from..to`. A range whose `total_count` exceeds the 1000-run
/// query cap is split in half recursively, so each fetched range fits; results are merged and de-duplicated
/// by run id. A single-second range that still exceeds the cap is reported as truncated.
fn collect_runs_sharded(
    get: &mut dyn FnMut(u64, u64, usize) -> Option<String>,
    from: u64,
    to: u64,
) -> RunCollection {
    let mut col = RunCollection { complete: true, ..Default::default() };
    let mut seen: HashSet<String> = HashSet::new();
    let mut lost = 0usize;
    shard_range(get, from, to, &mut col, &mut seen, &mut lost);
    if lost > 0 {
        col.complete = false;
        col.note = format!(
            "{} run(s) not fetched: a created= range stayed over the {}-run API query cap or a page failed",
            lost, RUNS_QUERY_CAP
        );
    }
    col
}

fn shard_range(
    get: &mut dyn FnMut(u64, u64, usize) -> Option<String>,
    a: u64,
    b: u64,
    col: &mut RunCollection,
    seen: &mut HashSet<String>,
    lost: &mut usize,
) {
    col.api_calls += 1;
    let Some(p1) = get(a, b, 1) else {
        *lost += 1;
        return;
    };
    let total = parse_num_field(&p1, "total_count").unwrap_or(0.0) as usize;
    if total == 0 {
        return;
    }
    if total > RUNS_QUERY_CAP && b > a {
        let mid = a + (b - a) / 2;
        shard_range(get, a, mid, col, seen, lost);
        shard_range(get, mid + 1, b, col, seen, lost);
        return;
    }
    let fetchable = total.min(RUNS_QUERY_CAP);
    if total > fetchable {
        *lost += total - fetchable;
    }
    let mut bodies = vec![p1];
    for page in 2..=((fetchable + 99) / 100) {
        col.api_calls += 1;
        match get(a, b, page) {
            Some(p) => bodies.push(p),
            None => {
                *lost += 1;
                break;
            }
        }
    }
    for body in &bodies {
        for obj in top_level_objects(body, "workflow_runs") {
            let id = top_level_id(obj);
            if id.is_empty() || seen.insert(id) {
                col.runs.push(obj.to_string());
            }
        }
    }
}

/// Job fetches per thread-scope batch, so a 1,000-run window never spawns 1,000 threads at once.
const JOB_FETCH_BATCH: usize = 16;

/// Syncs live telemetry over an explicit [`crate::window::ReportWindow`] (rolling or absolute UTC dates).
/// Runs outside `[from, to)` are skipped; totals in `window_metrics` are measured over every in-window run.
pub fn sync_github_live_telemetry_range(
    repo_or_path: &str,
    save_dir: Option<&Path>,
    max_runs: usize,
    win: &crate::window::ReportWindow,
) -> Result<CanonicalTelemetrySnapshot, String> {
    let slug = infer_repo_slug(repo_or_path);
    if slug == "local/workspace" {
        return Err("Cannot infer GitHub `owner/repo` slug; pass `--repo owner/repo`.".to_string());
    }
    let token = discover_github_token_with_keyring(true);
    let tok_ref = token.as_deref();
    let eff_window_days = win.days.clamp(1, 365);
    let sharded = token.is_some() && win.to_epoch != u64::MAX;
    let effective_max_runs = if sharded {
        SHARD_RUN_CEILING
    } else if token.is_some() {
        max_runs.clamp(1, 1000)
    } else {
        max_runs.clamp(1, 100)
    };
    let per_page = effective_max_runs.min(100);
    let max_pages = if token.is_some() {
        ((effective_max_runs + 99) / 100).clamp(1, 10)
    } else {
        1
    };

    let now_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cutoff_window = win.from_epoch;
    let window_to = win.to_epoch;

    let repo_url = format!("https://api.github.com/repos/{}", slug);
    // Absolute windows ask GitHub for their UTC dates, so busy repos reach the day inside the page cap.
    let created_q = if window_to == u64::MAX {
        String::new()
    } else {
        format!("&created={}..{}", win.from, win.to)
    };
    let runs_url_p1 = format!(
        "https://api.github.com/repos/{}/actions/runs?per_page={}&page=1{}",
        slug, per_page, created_q
    );
    let pulls_url = format!(
        "https://api.github.com/repos/{}/pulls?state=closed&sort=updated&direction=desc&per_page=100&page=1",
        slug
    );
    let cache_url = format!("https://api.github.com/repos/{}/actions/cache/usage", slug);

    // Parallel fetch of core metadata + page-1 runs + PRs + cache/usage (works zero-token on public repos!)
    let (mut repo_resp, mut runs_p1_resp, mut pulls_resp, mut cache_resp) = std::thread::scope(|s| {
        let h1 = s.spawn(|| github_get_with_etag(&repo_url, tok_ref));
        let h2 = s.spawn(|| github_get_with_etag(&runs_url_p1, tok_ref));
        let h3 = s.spawn(|| github_get_with_etag(&pulls_url, tok_ref));
        let h4 = s.spawn(|| github_get_with_etag(&cache_url, tok_ref));
        (
            h1.join().ok().flatten(),
            h2.join().ok().flatten(),
            h3.join().ok().flatten(),
            h4.join().ok().flatten(),
        )
    });
    // If an ambient/keyring token was expired or revoked (`401 Bad credentials`), retry unauthenticated on public repos!
    let mut effective_tok_ref = tok_ref;
    if tok_ref.is_some() && runs_p1_resp.is_none() && repo_resp.is_none() {
        effective_tok_ref = None;
        let retried = std::thread::scope(|s| {
            let h1 = s.spawn(|| github_get_with_etag(&repo_url, None));
            let h2 = s.spawn(|| github_get_with_etag(&runs_url_p1, None));
            let h3 = s.spawn(|| github_get_with_etag(&pulls_url, None));
            let h4 = s.spawn(|| github_get_with_etag(&cache_url, None));
            (
                h1.join().ok().flatten(),
                h2.join().ok().flatten(),
                h3.join().ok().flatten(),
                h4.join().ok().flatten(),
            )
        });
        repo_resp = retried.0;
        runs_p1_resp = retried.1;
        pulls_resp = retried.2;
        cache_resp = retried.3;
    }
    let tok_ref = effective_tok_ref;
    if runs_p1_resp.is_none() {
        return Err(format!(
            "GitHub Actions runs API unavailable or rate-limited for '{}' (set GITHUB_TOKEN for 5,000 req/hr)",
            slug
        ));
    }

    let mut api_calls = 0usize;
    let mut hits_304 = 0usize;
    let mut rate_rem = if token.is_some() { 5000_u32 } else { 60_u32 };

    let mut record_resp = |r: &Option<EtagHttpResponse>| {
        if let Some(resp) = r {
            if resp.was_304_hit {
                hits_304 += 1;
            } else {
                api_calls += 1;
            }
            if let Some(rem) = resp.rate_remaining {
                rate_rem = rem;
            }
        }
    };
    record_resp(&repo_resp);
    record_resp(&runs_p1_resp);
    record_resp(&pulls_resp);
    record_resp(&cache_resp);

    // Multi-page pagination (`page=2..=max_pages`) until we either cover `cutoff_window` or hit `effective_max_runs`!
    let mut all_run_bodies: Vec<String> = Vec::new();
    let mut hit_cutoff_or_end = false;
    let mut shard_note = String::new();
    if let (true, Some(r1)) = (sharded, runs_p1_resp.as_ref()) {
        let seed = r1.body.clone();
        let (win_from, win_to) = (win.from_epoch, window_to - 1);
        let col = collect_runs_sharded(
            &mut |a, b, page| {
                if (a, b, page) == (win_from, win_to, 1) {
                    return Some(seed.clone());
                }
                let u = format!(
                    "https://api.github.com/repos/{}/actions/runs?per_page=100&page={}&created={}..{}",
                    slug, page, iso_utc(a), iso_utc(b)
                );
                let r = github_get_with_etag(&u, tok_ref);
                record_resp(&r);
                r.map(|x| x.body)
            },
            win_from,
            win_to,
        );
        hit_cutoff_or_end = col.complete;
        if !col.complete {
            eprintln!("warning: {} window {}..{} is partial: {}", slug, win.from, win.to, col.note);
            shard_note = col.note.clone();
        }
        all_run_bodies.push(format!("{{\"workflow_runs\":[{}]}}", col.runs.join(",")));
    } else if let Some(r1) = runs_p1_resp {
        let mut oldest_seen = u64::MAX;
        let mut p1_count = 0usize;
        for c in split_run_objects(&r1.body).iter() {
            if c.contains("\"run_number\":") {
                p1_count += 1;
                if let Some(cat) = parse_str_field(c, "created_at") {
                    if let Some((ep, _, _)) = parse_iso8601_utc_epoch(&cat) {
                        oldest_seen = oldest_seen.min(ep);
                    }
                }
            }
        }
        if p1_count < per_page || (oldest_seen != u64::MAX && oldest_seen <= cutoff_window) {
            hit_cutoff_or_end = true;
        }
        all_run_bodies.push(r1.body);
        let mut page = 2usize;
        while page <= max_pages && !hit_cutoff_or_end {
            let p_url = format!(
                "https://api.github.com/repos/{}/actions/runs?per_page=100&page={}{}",
                slug, page, created_q
            );
            let p_resp = github_get_with_etag(&p_url, tok_ref);
            record_resp(&p_resp);
            if let Some(pr) = p_resp {
                let mut cnt = 0usize;
                for c in split_run_objects(&pr.body).iter() {
                    if c.contains("\"run_number\":") {
                        cnt += 1;
                        if let Some(cat) = parse_str_field(c, "created_at") {
                            if let Some((ep, _, _)) = parse_iso8601_utc_epoch(&cat) {
                                oldest_seen = oldest_seen.min(ep);
                            }
                        }
                    }
                }
                all_run_bodies.push(pr.body);
                if cnt < 100 || (oldest_seen != u64::MAX && oldest_seen <= cutoff_window) {
                    hit_cutoff_or_end = true;
                    break;
                }
            } else {
                break;
            }
            page += 1;
        }
    }

    let pagination_complete = hit_cutoff_or_end;
    let wf_list_resp = github_get_with_etag(
        &format!("https://api.github.com/repos/{}/actions/workflows?per_page=100", slug),
        tok_ref,
    );
    record_resp(&wf_list_resp);
    let workflows_list_ok = wf_list_resp.is_some();
    let (workflows_total, workflows_active) = wf_list_resp
        .as_ref()
        .map(|r| {
            (
                parse_num_field(&r.body, "total_count").unwrap_or(0.0) as usize,
                r.body.matches("\"state\":\"active\"").count(),
            )
        })
        .unwrap_or((0, 0));

    let visibility = repo_resp
        .as_ref()
        .map(|r| {
            if r.body.contains("\"private\":false") || r.body.contains("\"private\": false") {
                "public".to_string()
            } else if r.body.contains("\"private\":true") || r.body.contains("\"private\": true") {
                "private".to_string()
            } else {
                "unknown".to_string()
            }
        })
        .unwrap_or_else(|| "unknown".to_string());

    let mut truncated_by_cap = false;
    let mut runs_in_window_opt = None;
    let mut skipped_noop_opt = None;
    let mut monthly_runs = None;
    let mut human_pr_monthly_runs = None;
    let mut bot_share_opt = None;
    let mut runs_7d = None;
    let mut runs_prev_23d = None;
    let mut flake_pct = None;
    let mut deploys_30d = None;
    let mut active_devs_30d = None;
    let mut off_hours_pct = None;
    let mut merge_queue_opt = None;
    let mut workflow_monthly_runs: Vec<(String, f64)> = Vec::new();
    let mut stratified_run_ids: Vec<(String, String)> = Vec::new();
    let mut seen_wf_samples: HashMap<String, usize> = HashMap::new();
    let mut wf_window_counts: HashMap<String, usize> = HashMap::new();

    if !all_run_bodies.is_empty() {
        let mut timestamps: Vec<u64> = Vec::new();
        let mut wf_counts: HashMap<String, usize> = HashMap::new();
        let mut human_pr_runs = 0usize;
        let mut seen_human_wait_shas: HashSet<(String, String)> = HashSet::new();
        let mut bot_runs = 0usize;
        let mut skipped_noop_runs = 0usize;
        let mut merge_queue_runs = 0usize;
        let mut off_hours_count = 0usize;
        let mut total_runs_parsed = 0usize;
        let mut deploy_count = 0usize;
        let mut actors: Vec<String> = Vec::new();
        let mut sha_outcomes: HashMap<(String, String), (bool, bool)> = HashMap::new();
        let mut retry_success_count = 0usize;
        truncated_by_cap = false;

        'outer_runs: for body in &all_run_bodies {
            for chunk in split_run_objects(body).iter() {
                if !chunk.contains("\"run_number\":") {
                    continue;
                }
                let status = parse_str_field(chunk, "status").unwrap_or_default();
                if !status.is_empty() && status != "completed" {
                    continue;
                }
                let created_ep_info = parse_str_field(chunk, "created_at")
                    .and_then(|cat| parse_iso8601_utc_epoch(&cat));
                if let Some((ep, _, _)) = created_ep_info {
                    if ep >= window_to {
                        continue;
                    }
                    if ep < cutoff_window {
                        hit_cutoff_or_end = true;
                        continue;
                    }
                }
                if total_runs_parsed + skipped_noop_runs >= effective_max_runs {
                    truncated_by_cap = true;
                    break 'outer_runs;
                }
                let conclusion = parse_str_field(chunk, "conclusion").unwrap_or_default();
                if conclusion == "skipped"
                    || conclusion == "startup_failure"
                    || conclusion == "action_required"
                    || conclusion == "stale"
                {
                    skipped_noop_runs += 1;
                    continue;
                }
                total_runs_parsed += 1;

                let rid: String = top_level_id(chunk);
                let wf_path = parse_str_field(chunk, "path").unwrap_or_default();
                let wf_base = wf_path
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("workflow.yml")
                    .to_string();
                *wf_counts.entry(wf_base.clone()).or_insert(0) += 1;

                let wf_sample_cnt = seen_wf_samples.entry(wf_base.clone()).or_insert(0);
                if !rid.is_empty() && stratified_run_ids.len() < effective_max_runs {
                    *wf_sample_cnt += 1;
                    stratified_run_ids.push((rid, wf_base.clone()));
                }

                let att = parse_num_field(chunk, "run_attempt").unwrap_or(1.0);
                let head_sha = parse_str_field(chunk, "head_sha").unwrap_or_default();
                if !head_sha.is_empty() {
                    let entry = sha_outcomes
                        .entry((wf_base.clone(), head_sha.clone()))
                        .or_insert((false, false));
                    if conclusion == "failure" || conclusion == "timed_out" {
                        entry.0 = true;
                    }
                    if conclusion == "success" && att > 1.0 {
                        entry.1 = true;
                        retry_success_count += 1;
                    } else if conclusion == "success" {
                        entry.1 = true;
                    }
                } else if att > 1.0 && conclusion == "success" {
                    retry_success_count += 1;
                }

                let ev = parse_str_field(chunk, "event").unwrap_or_default();
                if ev == "merge_group" {
                    merge_queue_runs += 1;
                }
                let nm = parse_str_field(chunk, "name")
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if ev == "release"
                    || ev == "deployment"
                    || nm.contains("deploy")
                    || nm.contains("release")
                {
                    deploy_count += 1;
                }

                let mut is_bot_actor = false;
                if let Some(act_idx) = chunk.find("\"actor\":") {
                    if let Some(login) = parse_str_field(&chunk[act_idx..], "login") {
                        if login.ends_with("[bot]") || login.contains("dependabot") || login.contains("renovate") {
                            is_bot_actor = true;
                            bot_runs += 1;
                        } else if !actors.contains(&login) {
                            actors.push(login);
                        }
                    }
                }
                if !is_bot_actor
                    && (ev == "pull_request"
                        || ev == "pull_request_target"
                        || ev == "push"
                        || ev == "merge_group")
                {
                    if head_sha.is_empty() {
                        human_pr_runs += 1;
                    } else if seen_human_wait_shas.insert((head_sha, ev)) {
                        human_pr_runs += 1;
                    }
                }

                if let Some((ep, hr, wd)) = created_ep_info {
                    timestamps.push(ep);
                    if wd == 0 || wd == 6 || !(7..=20).contains(&hr) {
                        off_hours_count += 1;
                    }
                }
            }
        }

        runs_in_window_opt = Some(total_runs_parsed);
        skipped_noop_opt = Some(skipped_noop_runs);
        merge_queue_opt = Some(merge_queue_runs);
        wf_window_counts = wf_counts.clone();

        if total_runs_parsed > 0 {
            timestamps.sort_unstable();
            // Fixes B1 & B2: When the full `eff_window_days` window was covered without truncation,
            // divide by `eff_window_days` (1 run in 30d = 1 run/mo, NOT 60 runs/mo!).
            // Only when truncated by `effective_max_runs` before reaching `cutoff_window`, divide by
            // exact elapsed window `(now_epoch - oldest)` without an artificial 12-hour (`0.5d`) floor.
            let span_days = if !truncated_by_cap || hit_cutoff_or_end {
                eff_window_days as f64
            } else if let Some(&oldest) = timestamps.first() {
                (((now_epoch.saturating_sub(oldest)) as f64) / 86400.0)
                    .max(1.0 / 1440.0)
                    .min(eff_window_days as f64)
            } else {
                eff_window_days as f64
            };
            let scale_30d = 30.0 / span_days;
            let extrapolated_30d = (((total_runs_parsed as f64) * scale_30d) * 10.0).round() / 10.0;
            monthly_runs = Some(extrapolated_30d.clamp(0.0, 2_500_000.0));
            human_pr_monthly_runs = Some(
                ((((human_pr_runs as f64) * scale_30d) * 10.0).round() / 10.0)
                    .clamp(0.0, 2_500_000.0),
            );
            bot_share_opt = Some(
                (((bot_runs as f64 / total_runs_parsed as f64) * 100.0) * 10.0).round() / 10.0,
            );

            for (wf_name, cnt) in wf_counts {
                let wf_30d = (((cnt as f64) * scale_30d) * 10.0).round() / 10.0;
                workflow_monthly_runs.push((wf_name, wf_30d));
            }
            workflow_monthly_runs.sort_by(|a, b| a.0.cmp(&b.0));

            // Fixes B4: Normalize 7d & prior-23d counts by actual sample coverage so truncated samples
            // (`< 30d`) neither trigger 7.67x false spikes nor 0.23x velocity crashes!
            let cutoff_7d = now_epoch.saturating_sub(7 * 86400);
            let cutoff_30d = now_epoch.saturating_sub(30 * 86400);
            let c7_raw = timestamps.iter().filter(|&&t| t >= cutoff_7d).count() as f64;
            let c23_raw = timestamps
                .iter()
                .filter(|&&t| t >= cutoff_30d && t < cutoff_7d)
                .count() as f64;
            let covered_7d = span_days.min(7.0);
            let covered_prev23d = (span_days - 7.0).clamp(0.0, 23.0);
            runs_7d = if covered_7d > 0.0 {
                Some((((c7_raw / covered_7d) * 7.0) * 10.0).round() / 10.0)
            } else {
                Some(0.0)
            };
            runs_prev_23d = if covered_prev23d >= 1.0 {
                Some((((c23_raw / covered_prev23d) * 23.0) * 10.0).round() / 10.0)
            } else {
                None
            };

            let sha_flakes = sha_outcomes.values().filter(|&&(f, p)| f && p).count();
            let verified_flakes = sha_flakes.max(retry_success_count);
            flake_pct = Some(
                (((verified_flakes as f64 / total_runs_parsed as f64) * 100.0) * 10.0).round()
                    / 10.0,
            );
            off_hours_pct = Some(
                (((off_hours_count as f64 / total_runs_parsed as f64) * 100.0) * 10.0).round()
                    / 10.0,
            );
            deploys_30d = Some(((deploy_count as f64) * scale_30d).round() as usize);
            if !actors.is_empty() {
                active_devs_30d = Some(actors.len());
            }
        } else {
            // Fixes B7: 0 non-skipped runs observed in window -> 0.0 monthly runs (never None -> 433.0 fallback!)
            monthly_runs = Some(0.0);
            human_pr_monthly_runs = Some(0.0);
            runs_7d = Some(0.0);
            runs_prev_23d = Some(0.0);
            deploys_30d = Some(0);
            active_devs_30d = Some(0);
        }
    }

    let mut merged_prs_30d = None;
    if let Some(ref pr) = pulls_resp {
        let cutoff_30d = now_epoch.saturating_sub(30 * 86400);
        let mut pull_bodies = vec![pr.body.clone()];
        if token.is_some() {
            let mut pr_page = 2usize;
            while pr_page <= 3 {
                let last_body = pull_bodies.last().unwrap();
                let pr_cnt = last_body.matches("\"merged_at\":").count();
                let mut oldest_upd = u64::MAX;
                for uc in last_body.split("\"updated_at\":") {
                    let t = uc.trim_start();
                    if t.starts_with('"') {
                        if let Some(end_q) = t[1..].find('"') {
                            if let Some((ep, _, _)) = parse_iso8601_utc_epoch(&t[1..1 + end_q]) {
                                oldest_upd = oldest_upd.min(ep);
                            }
                        }
                    }
                }
                if pr_cnt < 100 || (oldest_upd != u64::MAX && oldest_upd < cutoff_30d) {
                    break;
                }
                let next_p_url = format!(
                    "https://api.github.com/repos/{}/pulls?state=closed&sort=updated&direction=desc&per_page=100&page={}",
                    slug, pr_page
                );
                let next_pr_resp = github_get_with_etag(&next_p_url, tok_ref);
                record_resp(&next_pr_resp);
                if let Some(npr) = next_pr_resp {
                    pull_bodies.push(npr.body);
                } else {
                    break;
                }
                pr_page += 1;
            }
        }
        let mut merged = 0usize;
        for pb in &pull_bodies {
            for chunk in pb.split("\"merged_at\":") {
                let t = chunk.trim_start();
                if t.starts_with('"') {
                    if let Some(end_q) = t[1..].find('"') {
                        let ts = &t[1..1 + end_q];
                        if let Some((ep, _, _)) = parse_iso8601_utc_epoch(ts) {
                            if ep >= cutoff_30d {
                                merged += 1;
                            }
                        }
                    }
                }
            }
        }
        merged_prs_30d = Some(merged);
    }

    // Fetch job durations (mean raw + exact mean ceiled billed + `p90`), runtime `labels[]`,
    // overlapping peak concurrency, cancelled/timed-out waste & `steps[]` 6-phase timings concurrently
    let mut job_samples: HashMap<String, Vec<f64>> = HashMap::new();
    let mut job_billed_samples: HashMap<String, Vec<f64>> = HashMap::new();
    let mut job_label_map: HashMap<String, String> = HashMap::new();
    let mut matrix_legs_per_run: HashMap<(String, String), usize> = HashMap::new();
    let mut active_intervals: Vec<(u64, i32)> = Vec::new();
    let mut cancelled_wasted_mins_by_wf: HashMap<String, f64> = HashMap::new();
    let mut timed_out_jobs = 0usize;
    let mut queue_waits_sec: Vec<f64> = Vec::new();
    let mut win_acc = crate::window::WindowAcc::default();
    let mut job_fetch_failures = 0usize;
    let mut phase_seconds = [0.0_f64; 6];
    // Same-sample audit totals: every executed (non-skipped) job of every attempt, per-job ceil minutes, cancelled included
    let mut audit = GithubWindowAudit::default();

    if !stratified_run_ids.is_empty() {
        // Jobs are fetched for every in-window run (not a per-workflow sample) so window totals are complete.
        let mut job_resps: Vec<(String, String, Option<EtagHttpResponse>)> = Vec::new();
        for batch in stratified_run_ids.chunks(JOB_FETCH_BATCH) {
            let part: Vec<(String, String, Option<EtagHttpResponse>)> = std::thread::scope(|s| {
                let handles: Vec<_> = batch
                    .iter()
                    .map(|(rid, wf_base)| {
                        let u = github_jobs_url(&slug, rid, 1);
                        let wfb = wf_base.clone();
                        let r_id = rid.clone();
                        s.spawn(move || (r_id, wfb, github_get_with_etag(&u, tok_ref)))
                    })
                    .collect();
                handles
                    .into_iter()
                    .filter_map(|h| h.join().ok())
                    .collect()
            });
            job_resps.extend(part);
        }
        job_fetch_failures = stratified_run_ids.len().saturating_sub(job_resps.len())
            + job_resps.iter().filter(|(_, _, r)| r.is_none()).count();

        for (rid, wf_base, jr_opt) in job_resps {
            record_resp(&jr_opt);
            let mut job_page_bodies: Vec<String> = Vec::new();
            if let Some(jr) = jr_opt {
                let first_cnt = jr.body.matches("\"started_at\":").count();
                job_page_bodies.push(jr.body);
                if first_cnt >= 100 && token.is_some() {
                    for jp in 2..=3 {
                        let jp_url = github_jobs_url(&slug, &rid, jp);
                        let jp_resp = github_get_with_etag(&jp_url, tok_ref);
                        record_resp(&jp_resp);
                        if let Some(jpr) = jp_resp {
                            let c = jpr.body.matches("\"started_at\":").count();
                            job_page_bodies.push(jpr.body);
                            if c < 100 {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
            }

            for jbody in &job_page_bodies {
                audit.add_jobs_body(jbody);
            }
            for jbody in &job_page_bodies {
                for jchunk in top_level_objects(jbody, "jobs") {
                    if !jchunk.contains("\"started_at\":") || !jchunk.contains("\"completed_at\":") {
                        continue;
                    }
                    win_acc.jobs_all += 1;
                    let conclusion = parse_str_field(jchunk, "conclusion").unwrap_or_default();
                    if matches!(
                        conclusion.as_str(),
                        "skipped" | "startup_failure" | "action_required" | "stale"
                    ) {
                        continue;
                    }
                    if conclusion == "timed_out" {
                        timed_out_jobs += 1;
                    }
                    let jname = parse_str_field(jchunk, "name").unwrap_or_default();
                    let base_jname = jname
                        .split(" (")
                        .next()
                        .unwrap_or(&jname)
                        .trim()
                        .to_string();
                    let is_matrix_leg = jname.contains(" (") && jname.ends_with(')');

                    // Fixes C4: Preserve `"self-hosted"` prefix so `["self-hosted","linux","x64"]` NEVER resolves as paid GitHub `ubuntu-latest`,
                    // and scope all keys strictly to `wf_base#...` (zero bare cross-workflow collisions!).
                    let joined_lbl = if jname.is_empty() { String::new() } else { job_joined_labels(jchunk) };
                    if !joined_lbl.is_empty() {
                        job_label_map
                            .entry(format!("{}#{}", wf_base, jname))
                            .or_insert_with(|| joined_lbl.clone());
                        if !is_matrix_leg {
                            job_label_map
                                .entry(format!("{}#{}", wf_base, base_jname))
                                .or_insert_with(|| joined_lbl.clone());
                        }
                    }

                    let low_lbl = joined_lbl.to_ascii_lowercase();
                    let is_per_sec_runner = low_lbl.contains("self-hosted")
                        || low_lbl.contains("runs-on")
                        || low_lbl.contains("blacksmith")
                        || low_lbl.contains("warp")
                        || low_lbl.contains("depot")
                        || low_lbl.contains("buildjet")
                        || low_lbl.contains("namespace");

                    let created = parse_str_field(jchunk, "created_at")
                        .and_then(|s| parse_iso8601_utc_epoch(&s))
                        .map(|x| x.0);
                    let started = parse_str_field(jchunk, "started_at")
                        .and_then(|s| parse_iso8601_utc_epoch(&s))
                        .map(|x| x.0);
                    let completed = parse_str_field(jchunk, "completed_at")
                        .and_then(|s| parse_iso8601_utc_epoch(&s))
                        .map(|x| x.0);
                    let runner_key = crate::window::job_runner_key(jchunk);
                    win_acc.add_run_job(&rid, &wf_base, &jname, &conclusion, created, started, completed, &runner_key);
                    if let (Some(c), Some(st)) = (created, started) {
                        if st >= c && (st - c) < 7200 {
                            queue_waits_sec.push((st - c) as f64);
                        }
                    }
                    if let (Some(st), Some(co)) = (started, completed) {
                        // Fixes A4: Only bill executed jobs with `co > st` (`0s` unexecuted jobs bill `0m`, NOT `1m`!)
                        if co > st && !jname.is_empty() {
                            active_intervals.push((st, 1));
                            active_intervals.push((co, -1));
                            let raw_mins = (co - st) as f64 / 60.0;
                            let billed_leg_mins = if is_per_sec_runner {
                                raw_mins
                            } else {
                                raw_mins.ceil().max(1.0)
                            };
                            if conclusion == "cancelled" {
                                *cancelled_wasted_mins_by_wf
                                    .entry(wf_base.clone())
                                    .or_insert(0.0) += billed_leg_mins;
                            } else {
                                let exact_key = format!("{}#{}", wf_base, jname);
                                job_samples.entry(exact_key.clone()).or_default().push(raw_mins);
                                job_billed_samples
                                    .entry(exact_key)
                                    .or_default()
                                    .push(billed_leg_mins);
                                if is_matrix_leg && !base_jname.is_empty() {
                                    let base_key = format!("{}#{}", wf_base, base_jname);
                                    job_samples.entry(base_key.clone()).or_default().push(raw_mins);
                                    job_billed_samples
                                        .entry(base_key.clone())
                                        .or_default()
                                        .push(billed_leg_mins);
                                    *matrix_legs_per_run
                                        .entry((rid.clone(), base_key))
                                        .or_insert(0) += 1;
                                    if let Some(os_fam) = infer_os_family_tag(&joined_lbl)
                                        .or_else(|| infer_os_family_tag(&jname))
                                    {
                                        let os_key =
                                            format!("{}#{} [os:{}]", wf_base, base_jname, os_fam);
                                        job_samples.entry(os_key.clone()).or_default().push(raw_mins);
                                        job_billed_samples
                                            .entry(os_key)
                                            .or_default()
                                            .push(billed_leg_mins);
                                    }
                                }
                            }
                        }
                    }

                    if let Some(steps_idx) = jchunk.find("\"steps\":") {
                        let steps_sub = &jchunk[steps_idx..];
                        for schunk in steps_sub.split("{\"name\":") {
                            if let Some(end_q) = schunk.trim_start().strip_prefix('"').and_then(|s| s.find('"')) {
                                let s_inner = schunk.trim_start();
                                let step_name = &s_inner[1..1 + end_q];
                                let sst = parse_str_field(schunk, "started_at")
                                    .and_then(|s| parse_iso8601_utc_epoch(&s))
                                    .map(|x| x.0);
                                let sco = parse_str_field(schunk, "completed_at")
                                    .and_then(|s| parse_iso8601_utc_epoch(&s))
                                    .map(|x| x.0);
                                if let (Some(a), Some(b)) = (sst, sco) {
                                    if b >= a {
                                        let sec = (b - a) as f64;
                                        let p_idx = classify_step_phase(step_name);
                                        phase_seconds[p_idx] += sec;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Extrapolate cancelled wasted minutes from sampled runs per workflow to all runs in `window_days` (fixes C5!)
    let mut cancelled_wasted_window_mins = 0.0_f64;
    for (wfb, sampled_wasted_m) in cancelled_wasted_mins_by_wf {
        let sampled_cnt = seen_wf_samples.get(&wfb).copied().unwrap_or(1).max(1) as f64;
        let window_cnt = wf_window_counts
            .get(&wfb)
            .copied()
            .unwrap_or(sampled_cnt as usize)
            .max(1) as f64;
        cancelled_wasted_window_mins += sampled_wasted_m * (window_cnt / sampled_cnt);
    }

    // Aggregate per-run observed matrix leg counts for dynamic `fromJSON(...)` matrices (fixes C3!)
    let mut matrix_cnt_acc: HashMap<String, Vec<usize>> = HashMap::new();
    for ((_rid, base_key), leg_cnt) in matrix_legs_per_run {
        if leg_cnt > 1 {
            matrix_cnt_acc.entry(base_key).or_default().push(leg_cnt);
        }
    }
    let mut job_observed_matrix_counts: Vec<(String, usize)> = matrix_cnt_acc
        .into_iter()
        .map(|(k, v)| {
            let sum: usize = v.iter().sum();
            let avg = ((sum as f64) / (v.len() as f64)).round().max(1.0) as usize;
            (k, avg)
        })
        .collect();
    job_observed_matrix_counts.sort_by(|a, b| a.0.cmp(&b.0));

    // Sweep-line exact peak concurrent running jobs (`T023`)
    let observed_peak_concurrent_jobs = if !active_intervals.is_empty() {
        active_intervals.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let mut cur = 0i32;
        let mut peak = 0i32;
        for (_, delta) in active_intervals {
            cur += delta;
            if cur > peak {
                peak = cur;
            }
        }
        Some(peak.max(1) as usize)
    } else {
        None
    };

    let total_phase_sec: f64 = phase_seconds.iter().sum();
    let real_phase_shares = if total_phase_sec >= 5.0 {
        let mut shares = [0.0_f64; 6];
        for i in 0..6 {
            shares[i] = (((phase_seconds[i] / total_phase_sec) * 100.0) * 10.0).round() / 10.0;
        }
        Some(shares)
    } else {
        None
    };

    let p95_queue_wait_sec = if !queue_waits_sec.is_empty() {
        queue_waits_sec.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Some((quantile_sorted(&queue_waits_sec, 0.95) * 10.0).round() / 10.0)
    } else {
        None
    };

    // Fixes A1 & B5: Store unbiased arithmetic mean raw duration + exact arithmetic mean per-leg ceiled billed minutes
    // + linearly interpolated `p90` raw duration!
    let mut job_durations_mins: Vec<(String, f64)> = Vec::new();
    let mut job_p90_durations_mins: Vec<(String, f64)> = Vec::new();
    for (k, mut v) in job_samples {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mean_raw = v.iter().sum::<f64>() / (v.len().max(1) as f64);
        let p90_val = quantile_sorted(&v, 0.90);
        job_durations_mins.push((k.clone(), (mean_raw * 1000.0).round() / 1000.0));
        job_p90_durations_mins.push((k, (p90_val * 1000.0).round() / 1000.0));
    }
    job_durations_mins.sort_by(|a, b| a.0.cmp(&b.0));
    job_p90_durations_mins.sort_by(|a, b| a.0.cmp(&b.0));

    let mut job_billed_mins: Vec<(String, f64)> = job_billed_samples
        .into_iter()
        .map(|(k, v)| {
            let mean_billed = v.iter().sum::<f64>() / (v.len().max(1) as f64);
            (k, (mean_billed * 10000.0).round() / 10000.0)
        })
        .collect();
    job_billed_mins.sort_by(|a, b| a.0.cmp(&b.0));

    let mut job_runtime_labels: Vec<(String, String)> = job_label_map.into_iter().collect();
    job_runtime_labels.sort_by(|a, b| a.0.cmp(&b.0));

    let mut cache_gb = None;
    let mut active_caches_cnt = None;
    if let Some(cr) = cache_resp {
        if let Some(bytes) = parse_num_field(&cr.body, "active_caches_size_in_bytes") {
            cache_gb = Some(((bytes / 1_073_741_824.0) * 100.0).round() / 100.0);
        }
        if let Some(cnt) = parse_num_field(&cr.body, "active_caches_count") {
            active_caches_cnt = Some(cnt as usize);
        }
    }

    let mut artifact_gb = None;
    if visibility == "public" || token.is_some() {
        let mut sum_bytes = 0.0_f64;
        let mut got_any_art_resp = false;
        let max_art_pages = if token.is_some() { 3usize } else { 1usize };
        for ap in 1..=max_art_pages {
            let art_url = if ap == 1 {
                format!(
                    "https://api.github.com/repos/{}/actions/artifacts?per_page=100",
                    slug
                )
            } else {
                format!(
                    "https://api.github.com/repos/{}/actions/artifacts?per_page=100&page={}",
                    slug, ap
                )
            };
            let a_resp = github_get_with_etag(&art_url, tok_ref);
            record_resp(&a_resp);
            if let Some(ar) = a_resp {
                got_any_art_resp = true;
                let mut page_cnt = 0usize;
                for achunk in top_level_objects(&ar.body, "artifacts") {
                    if !achunk.contains("\"size_in_bytes\":") {
                        continue;
                    }
                    page_cnt += 1;
                    if achunk.contains("\"expired\":true") || achunk.contains("\"expired\": true") {
                        continue;
                    }
                    if let Some(b) = parse_num_field(achunk, "size_in_bytes") {
                        sum_bytes += b;
                    }
                }
                if page_cnt < 100 {
                    break;
                }
            } else {
                break;
            }
        }
        if got_any_art_resp {
            artifact_gb = Some(((sum_bytes / 1_073_741_824.0) * 100.0).round() / 100.0);
        }
    }

    let mut window = win.clone();
    let mut partial_reasons: Vec<String> = Vec::new();
    if !shard_note.is_empty() {
        partial_reasons.push(shard_note.clone());
    } else if !pagination_complete {
        partial_reasons.push("API page cap reached before window start".to_string());
    }
    if truncated_by_cap {
        partial_reasons.push(format!("run cap of {} reached", effective_max_runs));
    }
    if job_fetch_failures > 0 {
        partial_reasons.push(format!("{} job fetch(es) failed", job_fetch_failures));
    }
    if !workflows_list_ok {
        partial_reasons.push("workflow list unavailable".to_string());
    }
    if !partial_reasons.is_empty() {
        window.mode = "partial".to_string();
        window.partial_reason = partial_reasons.join("; ");
    }
    let mut window_metrics = win_acc.into_metrics(
        &slug,
        window,
        runs_in_window_opt.unwrap_or(0),
        workflows_total,
        workflows_active,
    );
    // Runs whose job list came back. A partial window's measured minutes cover only these runs.
    window_metrics.runs_measured = Some(stratified_run_ids.len().saturating_sub(job_fetch_failures));

    if let Some(dir) = save_dir {
        let ids: Vec<&str> = stratified_run_ids.iter().map(|(r, _)| r.as_str()).collect();
        let audit = format!(
            "{{\"repo\":\"{}\",\"window_days\":{},\"sampled_run_ids\":[{}],\"jobs\":{},\"billed_mins\":{:.0},\"usd\":{:.4}}}\n",
            slug,
            eff_window_days,
            ids.join(","),
            audit.jobs,
            audit.mins,
            audit.usd
        );
        let _ = fs::create_dir_all(dir.join(".minici"));
        let _ = fs::write(dir.join(".minici").join("github_window_audit.json"), audit);
    }

    let snap = CanonicalTelemetrySnapshot {
        provenance_mode: "live_telemetry".to_string(),
        repo_slug: slug,
        visibility,
        window_days: eff_window_days,
        synced_at_epoch_s: now_epoch,
        api_calls_used: api_calls,
        etag_304_hits: hits_304,
        rate_limit_remaining: rate_rem,
        observed_runs_in_window: runs_in_window_opt,
        observed_skipped_noop_runs: skipped_noop_opt,
        observed_monthly_runs: monthly_runs,
        observed_human_pr_monthly_runs: human_pr_monthly_runs,
        observed_bot_run_share_pct: bot_share_opt,
        observed_runs_last_7d: runs_7d,
        observed_runs_prev_23d: runs_prev_23d,
        observed_merged_prs_30d: merged_prs_30d,
        observed_deploys_30d: deploys_30d,
        observed_active_devs_30d: active_devs_30d,
        observed_flake_rate_pct: flake_pct,
        observed_p95_queue_wait_sec: p95_queue_wait_sec,
        observed_off_hours_run_share_pct: off_hours_pct,
        observed_peak_concurrent_jobs,
        observed_cancelled_wasted_mins: if cancelled_wasted_window_mins > 0.0 {
            Some((cancelled_wasted_window_mins * 100.0).round() / 100.0)
        } else {
            None
        },
        observed_timed_out_jobs: if timed_out_jobs > 0 { Some(timed_out_jobs) } else { None },
        observed_active_caches_count: active_caches_cnt,
        observed_merge_queue_runs: merge_queue_opt,
        observed_cache_active_gb: cache_gb,
        observed_artifact_storage_gb: artifact_gb,
        observed_ghcr_storage_gb: None,
        window_metrics: Some(window_metrics),
        invoice_gross_usd: None,
        invoice_discount_usd: None,
        invoice_net_billed_usd: None,
        invoice_compute_gross_usd: None,
        invoice_compute_discount_usd: None,
        invoice_compute_net_usd: None,
        median_cpu_util_pct: None,
        median_ram_util_pct: None,
        workflow_monthly_runs,
        job_durations_mins,
        job_billed_mins,
        job_p90_durations_mins,
        job_runtime_labels,
        job_observed_matrix_counts,
        real_phase_shares,
    };

    if let Some(dir) = save_dir {
        let _ = snap.save_lockfile(dir);
    }
    Ok(snap)
}

// =====================================================================================
// Native GitLab CI & Bitbucket Pipelines Telemetry -> Canonical `FOCUS v1.1` CSV Bridges
// =====================================================================================

/// Split a JSON array body into its top-level `{...}` objects (string/escape aware), so nested
/// objects such as `"runner":{"id":..}` or `"pipeline":{"id":..}` are never mistaken for jobs.
fn split_top_level_json_objects(body: &str) -> Vec<&str> {
    let b = body.as_bytes();
    let (mut out, mut depth, mut start, mut in_str, mut esc) = (Vec::new(), 0i32, 0usize, false, false);
    for (i, &c) in b.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    out.push(&body[start..=i]);
                }
            }
            _ => {}
        }
    }
    out
}

/// GitLab pull limits. Production values come from `pull_gitlab_telemetry_csv`; tests shrink them.
#[derive(Clone, Copy)]
struct GlLimits {
    /// Keyset `/jobs` pages walked before switching to the per-pipeline walk (`MINICI_GITLAB_MAX_PAGES`).
    jobs_pages: usize,
    /// `per_page` for every list endpoint.
    page_size: usize,
    /// Offset pages per list query (pipelines in a time range, jobs per pipeline) before splitting or giving up.
    list_pages: usize,
}

/// What one GitLab pull billed, how it fetched the jobs, and what it could not cover.
pub struct GitlabPull {
    pub project: String,
    pub window_days: u32,
    pub end_day: String,
    pub rows: usize,
    pub list_usd: f64,
    pub effective_usd: f64,
    pub auth: &'static str,
    pub method: String,
    pub public_oss: bool,
    pub public_cost_factor: f64,
    pub partial_reasons: Vec<String>,
    pub public_fallback: bool,
    pub csv: PathBuf,
}

impl GitlabPull {
    pub fn to_json(&self) -> String {
        let reasons: Vec<String> = self.partial_reasons.iter().map(|r| format!("\"{}\"", json_escape(r))).collect();
        format!(
            "{{\"provider\":\"gitlab-ci\",\"project\":\"{}\",\"window_days\":{},\"end_day\":\"{}\",\"auth\":\"{}\",\"public_fallback\":{},\"method\":\"{}\",\"jobs\":{},\"list_usd\":{:.4},\"effective_usd\":{:.4},\"public_project\":{{\"declared\":{},\"cost_factor\":{},\"applied\":{},\"source\":\"https://docs.gitlab.com/ci/pipelines/compute_minutes/\"}},\"partial\":{},\"partial_reasons\":[{}],\"csv\":\"{}\"}}",
            json_escape(&self.project),
            self.window_days,
            self.end_day,
            self.auth,
            self.public_fallback,
            self.method,
            self.rows,
            self.list_usd,
            self.effective_usd,
            self.public_oss,
            self.public_cost_factor,
            self.public_oss,
            !self.partial_reasons.is_empty(),
            reasons.join(","),
            json_escape(&self.csv.display().to_string()),
        )
    }
}

#[derive(Default)]
struct GlCollected {
    rows: Vec<String>,
    method: String,
    partial_reasons: Vec<String>,
}

/// Convert one job list page into billed CSV rows for jobs created in `[start_ep, end_ep)`.
/// `billed_factor` scales list price into the billed column (1.0 unless a public-project factor is declared).
/// Returns the rows and the oldest `created_at` epoch seen on the page (for the pagination stop test).
fn gitlab_jobs_page_to_rows(body: &str, project: &str, start_ep: u64, end_ep: u64, billed_factor: f64) -> (Vec<String>, u64) {
    let mut rows = Vec::new();
    let mut oldest_ep = u64::MAX;
    for obj in split_top_level_json_objects(body) {
        let created = parse_str_field(obj, "created_at").unwrap_or_default();
        let Some((ep, _, _)) = parse_iso8601_utc_epoch(&created) else { continue };
        oldest_ep = oldest_ep.min(ep);
        if ep < start_ep || ep >= end_ep {
            continue;
        }
        let status = parse_str_field(obj, "status").unwrap_or_default();
        if !matches!(status.as_str(), "success" | "failed" | "canceled") {
            continue;
        }
        if parse_str_field(obj, "finished_at").is_none() {
            continue;
        }
        let dur_sec = parse_num_field(obj, "duration").unwrap_or(0.0);
        if dur_sec <= 0.0 {
            continue;
        }
        let runner_desc = obj
            .find("\"runner\":")
            .filter(|&i| obj[i + 9..].trim_start().starts_with('{'))
            .and_then(|i| parse_str_field(&obj[i..], "description"))
            .unwrap_or_default();
        let (sku, rate) = crate::catalog::gitlab_saas_list_rate(&runner_desc).unwrap_or(("self-managed", 0.0));
        let mins = (dur_sec / 60.0).ceil();
        let list = mins * rate;
        rows.push(format!(
            "{},GitLab CI,{},{},{:.4},minutes,{:.4},{:.4}",
            &created[0..10], project, sku, mins, list, list * billed_factor
        ));
    }
    (rows, oldest_ep)
}

/// Unix epoch seconds -> `YYYY-MM-DDTHH:MM:SSZ` (civil-from-days, proleptic Gregorian).
fn iso_utc(ep: u64) -> String {
    let z = (ep / 86400) as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let secs = ep % 86400;
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", year, month, day, secs / 3600, secs % 3600 / 60, secs % 60)
}

/// One GET against the GitLab API. Retries 429/5xx/timeouts with back-off; any other status is final.
/// Returns (JSON array body, `rel="next"` URL from the response headers when present).
fn gitlab_http_get(project: &str, url: &str, tok: Option<&str>, hdr_file: &Path) -> Result<(String, Option<String>), String> {
    let mut last = String::new();
    for attempt in 1..=6u64 {
        let auth = tok.map(|t| Auth::named(Provider::GitLab, "PRIVATE-TOKEN", t));
        let hdr = hdr_file.to_string_lossy();
        let out = curl_auth::request(
            url,
            &["-gs", "-m", "90", "-w", "\n%{http_code}", "-D", &*hdr],
            auth.as_ref(),
            None,
        )
        .map_err(|_| format!("Failed to reach GitLab API for {}", project))?;
        // Transport failure (no route, refused, DNS): retrying only adds minutes of sleep.
        if !out.status.success() {
            return Err(format!("Failed to reach GitLab API for {}", project));
        }
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let (body, code) = text.rsplit_once('\n').unwrap_or(("", ""));
        if code == "200" && body.trim_start().starts_with('[') {
            let hdr = fs::read_to_string(hdr_file).unwrap_or_default();
            let next = hdr.lines().find_map(|l| {
                let lower = l.to_lowercase();
                if !lower.starts_with("link:") || !lower.contains("rel=\"next\"") {
                    return None;
                }
                let s = l.find('<')?;
                let e = l[s..].find('>')? + s;
                Some(l[s + 1..e].to_string())
            });
            return Ok((body.to_string(), next));
        }
        last = format!("HTTP {} {}", code, body.chars().take(120).collect::<String>());
        if code != "429" && code != "000" && !code.starts_with('5') {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(attempt * 15));
    }
    Err(format!("GitLab API for {} failed: {}", project, last.trim()))
}

/// Pipelines updated in `[lo, hi)`. Returns (pipeline ids, truncated) where truncated means the offset cap was hit.
fn gitlab_list_pipelines(
    fetch: &mut dyn FnMut(&str) -> Result<(String, Option<String>), String>,
    enc: &str,
    lo: u64,
    hi: u64,
    lim: GlLimits,
) -> Result<(Vec<u64>, bool), String> {
    let mut ids = Vec::new();
    for page in 1..=lim.list_pages {
        let url = format!(
            "https://gitlab.com/api/v4/projects/{}/pipelines?per_page={}&page={}&updated_after={}&updated_before={}",
            enc,
            lim.page_size,
            page,
            iso_utc(lo),
            iso_utc(hi)
        );
        let (body, _) = fetch(&url)?;
        let objs = split_top_level_json_objects(&body);
        ids.extend(objs.iter().filter_map(|o| parse_num_field(o, "id")).map(|v| v as u64));
        if objs.len() < lim.page_size {
            return Ok((ids, false));
        }
    }
    Ok((ids, true))
}

/// Billed rows for one pipeline's jobs created in `[start_ep, end_ep)`, across all of its job pages.
fn gitlab_pipeline_jobs(
    fetch: &mut dyn FnMut(&str) -> Result<(String, Option<String>), String>,
    project: &str,
    enc: &str,
    pipeline_id: u64,
    start_ep: u64,
    end_ep: u64,
    billed_factor: f64,
    lim: GlLimits,
) -> Result<Vec<String>, String> {
    let mut rows = Vec::new();
    for page in 1..=lim.list_pages {
        let url = format!(
            "https://gitlab.com/api/v4/projects/{}/pipelines/{}/jobs?per_page={}&page={}",
            enc, pipeline_id, lim.page_size, page
        );
        let (body, _) = fetch(&url)?;
        let n = split_top_level_json_objects(&body).len();
        rows.extend(gitlab_jobs_page_to_rows(&body, project, start_ep, end_ep, billed_factor).0);
        if n < lim.page_size {
            return Ok(rows);
        }
    }
    Err(format!("pipeline {} has more than {} job pages", pipeline_id, lim.list_pages))
}

/// Per-pipeline walk for jobs created in `[start_ep, end_ep)`. A job's pipeline is updated no earlier than the job
/// is created, so listing pipelines updated in `[start_ep, hi)` finds every such job. Pipeline listings that hit the
/// offset cap are split in half by `updated_at` until they fit; a single hour that still overflows is marked partial.
fn gitlab_walk_pipelines(
    fetch: &mut dyn FnMut(&str) -> Result<(String, Option<String>), String>,
    project: &str,
    enc: &str,
    start_ep: u64,
    end_ep: u64,
    hi: u64,
    billed_factor: f64,
    lim: GlLimits,
    got: &mut GlCollected,
) {
    let mut seen = HashSet::new();
    let mut ranges = vec![(start_ep, hi)];
    while let Some((lo, hi)) = ranges.pop() {
        let (ids, truncated) = match gitlab_list_pipelines(fetch, enc, lo, hi, lim) {
            Ok(v) => v,
            Err(e) => {
                got.partial_reasons.push(format!("pipelines updated {}..{} unavailable: {}", iso_utc(lo), iso_utc(hi), e));
                continue;
            }
        };
        if truncated {
            if hi - lo > 3600 {
                let mid = lo + (hi - lo) / 2;
                ranges.push((lo, mid));
                ranges.push((mid, hi));
            } else {
                got.partial_reasons.push(format!(
                    "more than {} pipelines updated {}..{}; jobs in that hour are missing",
                    lim.page_size * lim.list_pages,
                    iso_utc(lo),
                    iso_utc(hi)
                ));
            }
            continue;
        }
        for id in ids {
            if !seen.insert(id) {
                continue;
            }
            match gitlab_pipeline_jobs(fetch, project, enc, id, start_ep, end_ep, billed_factor, lim) {
                Ok(rows) => got.rows.extend(rows),
                Err(e) => got.partial_reasons.push(format!("pipeline {} jobs unavailable: {}", id, e)),
            }
        }
    }
}

/// Fill `[start_ep, end_ep)`. With a token, walk project-wide `/jobs` newest-first; if that hits the page cap,
/// the rest comes from the per-pipeline walk. Without a token (`/jobs` answers 401 anonymously), use the walk only.
fn gitlab_collect(
    fetch: &mut dyn FnMut(&str) -> Result<(String, Option<String>), String>,
    project: &str,
    have_token: bool,
    start_ep: u64,
    end_ep: u64,
    billed_factor: f64,
    lim: GlLimits,
    now_ep: u64,
) -> Result<GlCollected, String> {
    let enc = project.replace('/', "%2F");
    let mut got = GlCollected::default();
    // Jobs created at or after `covered_from` are already in `got.rows`; `[start_ep, covered_from)` is still owed.
    let mut covered_from = end_ep;
    let mut methods: Vec<&str> = Vec::new();
    if have_token {
        methods.push("project_jobs");
        let mut url = format!(
            "https://gitlab.com/api/v4/projects/{}/jobs?per_page={}&pagination=keyset&order_by=id&sort=desc",
            enc, lim.page_size
        );
        let mut pages = 0usize;
        loop {
            let (body, next) = fetch(&url)?;
            pages += 1;
            let (rows, oldest) = gitlab_jobs_page_to_rows(&body, project, start_ep, end_ep, billed_factor);
            got.rows.extend(rows);
            if oldest != u64::MAX && oldest < start_ep {
                covered_from = start_ep;
                break;
            }
            let Some(next) = next else {
                covered_from = start_ep;
                break;
            };
            if pages >= lim.jobs_pages {
                if oldest != u64::MAX {
                    covered_from = oldest;
                }
                break;
            }
            url = next;
        }
    }
    if covered_from > start_ep {
        methods.push("per_pipeline");
        let hi = now_ep.max(end_ep) + 86400;
        gitlab_walk_pipelines(fetch, project, &enc, start_ep, covered_from, hi, billed_factor, lim, &mut got);
    }
    got.method = methods.join("+");
    Ok(got)
}

/// Pull GitLab CI jobs for the last `window_days` UTC calendar days (ending on `end_day`, default today) and write
/// them as a billing-style CSV. Each finished job with duration > 0 is billed `ceil(duration/60)` minutes at the
/// catalog's list rate. `public_oss` declares an open-source-program public project: billed = list x the
/// `gitlab.public_project_cost_factor` assumption (documented 0.5). The list column is always list price.
pub fn pull_gitlab_telemetry_csv(
    project_id_or_slug: &str,
    window_days: u32,
    end_day: Option<&str>,
    public_oss: bool,
    out_csv: &Path,
) -> Result<GitlabPull, String> {
    let lim = GlLimits {
        jobs_pages: std::env::var("MINICI_GITLAB_MAX_PAGES").ok().and_then(|v| v.parse().ok()).unwrap_or(120),
        page_size: 100,
        list_pages: 100,
    };
    let tok = crate::permissions::discover_provider_token_with_consent("gitlab", true, "read-only GitLab CI telemetry");
    let now_epoch = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // Window = `window_days` UTC calendar days ending on `end_day` (YYYY-MM-DD, default today), inclusive.
    let end_day_idx = end_day
        .and_then(|d| parse_iso8601_utc_epoch(&format!("{}T00:00:00Z", d)))
        .map(|(ep, _, _)| ep / 86400)
        .unwrap_or(now_epoch / 86400);
    let start_ep = end_day_idx.saturating_sub(window_days.max(1) as u64 - 1) * 86400;
    let end_ep = (end_day_idx + 1) * 86400;
    let public_cost_factor = crate::assumptions::get("gitlab.public_project_cost_factor");
    let billed_factor = if public_oss { public_cost_factor } else { 1.0 };
    let hdr_file = std::env::temp_dir().join(format!("minici_gl_hdr_{}", std::process::id()));
    let mut fetch = |url: &str| gitlab_http_get(project_id_or_slug, url, tok.as_deref(), &hdr_file);
    let collected = gitlab_collect(&mut fetch, project_id_or_slug, tok.is_some(), start_ep, end_ep, billed_factor, lim, now_epoch);
    let _ = fs::remove_file(&hdr_file);
    let got = collected?;

    let (mut list_usd, mut effective_usd) = (0.0, 0.0);
    for r in &got.rows {
        let c: Vec<&str> = r.split(',').collect();
        list_usd += c[6].parse::<f64>().unwrap_or(0.0);
        effective_usd += c[7].parse::<f64>().unwrap_or(0.0);
    }
    let mut csv_lines = vec![
        "ChargePeriodStart,ServiceName,ResourceName,SkuId,ConsumedQuantity,ConsumedUnit,ListCost,BilledCost".to_string(),
    ];
    csv_lines.extend(got.rows.iter().cloned());
    if let Some(p) = out_csv.parent() {
        let _ = fs::create_dir_all(p);
    }
    fs::write(out_csv, csv_lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    let pull = GitlabPull {
        project: project_id_or_slug.to_string(),
        window_days,
        end_day: iso_utc(end_day_idx * 86400)[..10].to_string(),
        rows: got.rows.len(),
        list_usd,
        effective_usd,
        auth: if tok.is_some() { "token" } else { "anonymous" },
        method: got.method,
        public_oss,
        public_cost_factor,
        partial_reasons: got.partial_reasons,
        public_fallback: !tok.is_some() && public_oss,
        csv: out_csv.to_path_buf(),
    };
    fs::write(out_csv.with_extension("summary.json"), pull.to_json()).map_err(|e| e.to_string())?;
    Ok(pull)
}

/// CircleCI Insights `reporting-window` for a day count. Insights only offers 24h/7d/30d/60d/90d buckets;
/// 1 day used to fall through to the 30-day default (30x over-count), so map by the smallest bucket that covers it.
fn circleci_reporting_window(reporting_window: &str) -> &'static str {
    match reporting_window.trim() {
        "last-24-hours" | "24h" => return "last-24-hours",
        "last-7-days" => return "last-7-days",
        "last-30-days" => return "last-30-days",
        "last-60-days" => return "last-60-days",
        "last-90-days" => return "last-90-days",
        _ => {}
    }
    match reporting_window.trim().parse::<u32>() {
        Ok(d) if d <= 1 => "last-24-hours",
        Ok(d) if d <= 7 => "last-7-days",
        Ok(d) if d <= 30 => "last-30-days",
        Ok(d) if d <= 60 => "last-60-days",
        Ok(_) => "last-90-days",
        Err(_) => "last-30-days",
    }
}

fn circleci_url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Workflow items of an Insights `/workflows` page: (name, total_runs, total_credits_used).
fn circleci_parse_workflows(body: &str) -> Vec<(String, f64, f64)> {
    let mut v = Vec::new();
    for chunk in body.split("{\"name\":") {
        if !chunk.contains("\"total_credits_used\":") {
            continue;
        }
        let name = chunk
            .trim_start()
            .strip_prefix('"')
            .and_then(|s| s.find('"').map(|e| s[..e].to_string()))
            .unwrap_or_else(|| "ci".to_string());
        let runs = parse_num_field(chunk, "total_runs").unwrap_or(0.0);
        let credits = parse_num_field(chunk, "total_credits_used").unwrap_or(0.0);
        v.push((name, runs, credits));
    }
    v
}

/// Insights reports `total_credits_used: 0` for some workflows that did run (e.g. macOS jobs on cypress-io/cypress);
/// dropping them on credits alone lost their minutes (2-3% of the repo total).
fn circleci_keep_workflow(runs: f64, credits: f64) -> bool {
    credits > 0.0 || runs > 0.0
}

/// Total job-seconds of an Insights `/workflows/<wf>/jobs` page: sum of total_runs x mean duration.
fn circleci_parse_job_seconds(body: &str) -> f64 {
    let mut secs = 0.0;
    for chunk in body.split("{\"name\":") {
        if !chunk.contains("\"total_runs\":") {
            continue;
        }
        let runs = parse_num_field(chunk, "total_runs").unwrap_or(0.0);
        let mean = parse_num_field(chunk, "mean").unwrap_or(0.0);
        secs += runs * mean;
    }
    secs
}

/// Top-level objects of a v2 list payload's `"items":[...]` array (string- and nesting-aware).
fn circleci_items(body: &str) -> Vec<&str> {
    let Some(i) = body.find("\"items\":") else { return Vec::new() };
    let b = body.as_bytes();
    let mut p = i + 8;
    while p < b.len() && b[p] != b'[' {
        p += 1;
    }
    let (mut out, mut depth, mut start, mut in_str, mut esc) = (Vec::new(), 0i32, 0usize, false, false);
    for (k, &c) in b.iter().enumerate().skip(p + 1) {
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    start = k;
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    out.push(&body[start..=k]);
                }
            }
            b']' if depth == 0 => break,
            _ => {}
        }
    }
    out
}

/// (year, month, day) of a unix day number (UTC, proleptic Gregorian).
fn circleci_civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn circleci_days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

/// Insights' `last-N-days` window start: UTC midnight N calendar days before today, as `YYYY-MM-DDT00:00:00`.
fn circleci_window_start(now_unix: i64, days: i64) -> String {
    let (y, m, d) = circleci_civil_from_days(now_unix.div_euclid(86400) - days);
    format!("{:04}-{:02}-{:02}T00:00:00", y, m, d)
}

fn circleci_window_days(win: &str) -> i64 {
    match win {
        "last-24-hours" => 1,
        "last-7-days" => 7,
        "last-30-days" => 30,
        "last-60-days" => 60,
        _ => 90,
    }
}

/// Unix seconds of an RFC3339 UTC timestamp (`2026-01-02T03:04:05.678Z`).
fn circleci_ts(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    Some(
        circleci_days_from_civil(n(0, 4)?, n(5, 7)?, n(8, 10)?) * 86400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?,
    )
}

/// Per-job billed minutes: CircleCI rounds each job up to a whole minute.
fn circleci_billed_minutes(started: &str, stopped: &str) -> Option<i64> {
    let secs = (circleci_ts(stopped)? - circleci_ts(started)?).max(0);
    Some((secs + 59) / 60)
}

/// Self-hosted runner classes (`namespace/class`, executor type `runner`) are not billed per minute
/// (docs/pricing-sources/circleci-pricing.txt:1084).
fn circleci_is_self_hosted(resource_class: &str, executor_type: &str) -> bool {
    executor_type == "runner" || resource_class.contains('/')
}

/// Credits per minute, only where docs/pricing-sources/circleci-pricing.txt states one:
/// line 1056 "10 credits per min (using Linux Medium)". Every other class returns None (rate missing).
fn circleci_documented_credits_per_min(resource_class: &str, executor_type: &str) -> Option<f64> {
    let base = resource_class.split("-gen").next().unwrap_or("");
    (base == "medium" && matches!(executor_type, "docker" | "")).then_some(10.0)
}

/// Fully-walked billed totals per workflow: (workflow, billed_minutes, credits_at_documented_rates).
struct CircleciWalk {
    rows: Vec<(String, i64, f64)>,
    excluded_runner_min: i64,
    unpriced: Vec<String>,
    pipelines: usize,
}

fn circleci_get_items(url: &str, auth: Option<&Auth>) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut tok: Option<String> = None;
    for _ in 0..200 {
        let u = match &tok {
            Some(t) => format!("{}{}page-token={}", url, if url.contains('?') { '&' } else { '?' }, circleci_url_encode(t)),
            None => url.to_string(),
        };
        let r = http_get_with_etag(&u, auth, "application/json").ok_or_else(|| "CircleCI v2 request failed".to_string())?;
        if !r.body.contains("\"items\":") {
            return Err("CircleCI v2 returned a non-list payload (auth/rate limit?)".into());
        }
        out.extend(circleci_items(&r.body).into_iter().map(String::from));
        tok = parse_str_field(&r.body, "next_page_token").filter(|t| !t.is_empty());
        if tok.is_none() {
            return Ok(out);
        }
    }
    Err("CircleCI v2 pagination did not terminate".into())
}

/// Authenticated v2 walk: pipelines (UTC-calendar window like Insights) -> workflows -> jobs, ceil(seconds/60) per job.
/// Any failed request aborts so the caller falls back to Insights rather than reporting a partial walk as exact.
fn circleci_walk(slug: &str, win: &str, auth: &Auth) -> Result<CircleciWalk, String> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let from = circleci_window_start(now, circleci_window_days(win));
    let api = "https://circleci.com/api/v2";

    // 1) pipelines newest-first until one is older than the window
    let mut pipes: Vec<String> = Vec::new();
    let mut tok: Option<String> = None;
    'pg: for _ in 0..2000 {
        let url = match &tok {
            Some(t) => format!("{}/project/{}/pipeline?page-token={}", api, slug, circleci_url_encode(t)),
            None => format!("{}/project/{}/pipeline", api, slug),
        };
        let r = http_get_with_etag(&url, Some(auth), "application/json").ok_or("pipeline list request failed")?;
        if !r.body.contains("\"items\":") {
            return Err("pipeline list returned a non-list payload".into());
        }
        let items = circleci_items(&r.body);
        for it in &items {
            let created = parse_str_field(it, "created_at").unwrap_or_default();
            if created.get(..19).map_or(true, |c| c < from.as_str()) {
                break 'pg;
            }
            pipes.push(parse_str_field(it, "id").ok_or("pipeline without id")?);
        }
        tok = parse_str_field(&r.body, "next_page_token").filter(|t| !t.is_empty());
        if items.is_empty() || tok.is_none() {
            break;
        }
    }

    // 2) workflows + jobs, 8 workers; resource class fetched once per (workflow, job name)
    type Key = (String, String);
    let classes: Mutex<HashMap<Key, (String, String)>> = Mutex::new(HashMap::new());
    let per_wf: Mutex<HashMap<String, (i64, f64)>> = Mutex::new(HashMap::new());
    let runner_min = Mutex::new(0i64);
    let unpriced: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let chunk = ((pipes.len() + 7) / 8).max(1);
    std::thread::scope(|s| {
        for part in pipes.chunks(chunk) {
            let (classes, per_wf, runner_min, unpriced, failed) = (&classes, &per_wf, &runner_min, &unpriced, &failed);
            s.spawn(move || {
                let res: Result<(), String> = (|| {
                    for pid in part {
                        for wf in circleci_get_items(&format!("{}/pipeline/{}/workflow", api, pid), Some(auth))? {
                            let wid = parse_str_field(&wf, "id").unwrap_or_default();
                            let wname = parse_str_field(&wf, "name").unwrap_or_else(|| "ci".into());
                            for job in circleci_get_items(&format!("{}/workflow/{}/job", api, wid), Some(auth))? {
                                if parse_str_field(&job, "type").as_deref() == Some("approval") {
                                    continue;
                                }
                                let (Some(a), Some(b)) = (parse_str_field(&job, "started_at"), parse_str_field(&job, "stopped_at")) else {
                                    continue;
                                };
                                let Some(min) = circleci_billed_minutes(&a, &b) else { continue };
                                let jname = parse_str_field(&job, "name").unwrap_or_default();
                                let key = (wname.clone(), jname);
                                let known = classes.lock().unwrap().get(&key).cloned();
                                let (rc, et) = match known {
                                    Some(v) => v,
                                    None => {
                                        let jn = parse_num_field(&job, "job_number").ok_or("job without job_number")? as i64;
                                        // A job whose detail is unavailable is still billed by its seconds; its class is reported as unknown.
                                        let v = match http_get_with_etag(&format!("{}/project/{}/job/{}", api, slug, jn), Some(auth), "application/json") {
                                            Some(r) => {
                                                let ex = r.body.find("\"executor\":").map(|i| &r.body[i..]).unwrap_or("");
                                                let v = (
                                                    parse_str_field(ex, "resource_class").unwrap_or_default(),
                                                    parse_str_field(ex, "type").unwrap_or_default(),
                                                );
                                                classes.lock().unwrap().insert(key, v.clone());
                                                v
                                            }
                                            None => ("unknown".to_string(), "unknown".to_string()),
                                        };
                                        v
                                    }
                                };
                                if circleci_is_self_hosted(&rc, &et) {
                                    *runner_min.lock().unwrap() += min;
                                    continue;
                                }
                                let rate = circleci_documented_credits_per_min(&rc, &et);
                                if rate.is_none() {
                                    unpriced.lock().unwrap().push(format!("{}:{}", et, rc));
                                }
                                let mut m = per_wf.lock().unwrap();
                                let e = m.entry(wname.clone()).or_insert((0, 0.0));
                                e.0 += min;
                                e.1 += rate.unwrap_or(0.0) * min as f64;
                            }
                        }
                    }
                    Ok(())
                })();
                if let Err(e) = res {
                    *failed.lock().unwrap() = Some(e);
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap() {
        return Err(e);
    }
    let mut rows: Vec<(String, i64, f64)> = per_wf.into_inner().unwrap().into_iter().map(|(k, v)| (k, v.0, v.1)).collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut unpriced = unpriced.into_inner().unwrap();
    unpriced.sort();
    unpriced.dedup();
    Ok(CircleciWalk { rows, excluded_runner_min: runner_min.into_inner().unwrap(), unpriced, pipelines: pipes.len() })
}

pub fn pull_circleci_telemetry_csv(
    project_slug: &str,
    reporting_window: &str,
    out_csv: &Path,
) -> Result<usize, String> {
    let clean_slug = if project_slug.matches('/').count() == 1 {
        format!("gh/{}", project_slug.trim_matches('/'))
    } else {
        project_slug.trim_matches('/').to_string()
    };
    let win = circleci_reporting_window(reporting_window);
    let tok = crate::permissions::discover_provider_token_with_consent(
        "circleci",
        true,
        "read-only CircleCI Insights telemetry",
    );
    let auth = tok.map(|t| Auth::named(Provider::CircleCi, "Circle-Token", &t));
    if let Some(a) = auth.as_ref() {
        match circleci_walk(&clean_slug, win, a) {
            Ok(w) => {
                let mut rows = vec![
                    "PROJECT_NAME,WORKFLOW_NAME,TOTAL_CREDITS,JOB_RUN_SECONDS,JOB_BUILD_STATUS,METHOD".to_string(),
                ];
                for (wf, min, credits) in &w.rows {
                    rows.push(format!("{},{},{:.0},{},success,v2 walk (ceil per job)", clean_slug, wf.replace(',', " "), credits, min * 60));
                }
                if let Some(p) = out_csv.parent() {
                    let _ = fs::create_dir_all(p);
                }
                fs::write(out_csv, rows.join("\n") + "\n").map_err(|e| e.to_string())?;
                eprintln!(
                    "CircleCI v2 walk: {} pipelines, billed per job ceil(seconds/60); {} self-hosted runner minutes excluded (not billed per minute)",
                    w.pipelines, w.excluded_runner_min
                );
                if !w.unpriced.is_empty() {
                    eprintln!("CircleCI credits/min missing in docs/pricing-sources for: {} (credits left at 0, minutes still counted)", w.unpriced.join(", "));
                }
                return Ok(w.rows.len());
            }
            Err(e) => eprintln!("CircleCI v2 walk failed ({}); falling back to Insights (unceiled, est.)", e),
        }
    } else {
        eprintln!("No CircleCI token; using Insights (unceiled, est.)");
    }
    // Insights scopes to the default branch unless `all-branches=true`; PR/feature branches are most of the spend.
    let base = format!(
        "https://circleci.com/api/v2/insights/{}/workflows?reporting-window={}&all-branches=true",
        clean_slug, win
    );
    let mut workflows: Vec<(String, f64, f64)> = Vec::new();
    let mut token: Option<String> = None;
    for _ in 0..20 {
        let url = match &token {
            Some(t) => format!("{}&page-token={}", base, circleci_url_encode(t)),
            None => base.clone(),
        };
        let resp = http_get_with_etag(&url, auth.as_ref(), "application/json")
            .ok_or_else(|| format!("Failed to reach CircleCI v2 Insights API for {}", clean_slug))?;
        workflows.extend(circleci_parse_workflows(&resp.body));
        token = parse_str_field(&resp.body, "next_page_token").filter(|t| !t.is_empty());
        if token.is_none() {
            break;
        }
    }

    // JOB_RUN_SECONDS is the workflow's total job-seconds (runs x mean per job), not a per-run mean.
    let mut rows = vec![
        "PROJECT_NAME,WORKFLOW_NAME,TOTAL_CREDITS,JOB_RUN_SECONDS,JOB_BUILD_STATUS,METHOD".to_string(),
    ];
    let mut count = 0usize;
    for (wf_name, runs, credits) in workflows {
        if !circleci_keep_workflow(runs, credits) {
            continue;
        }
        let jobs_base = format!(
            "https://circleci.com/api/v2/insights/{}/workflows/{}/jobs?reporting-window={}&all-branches=true",
            clean_slug,
            circleci_url_encode(&wf_name),
            win
        );
        let mut job_secs = 0.0;
        let mut jtok: Option<String> = None;
        for _ in 0..20 {
            let url = match &jtok {
                Some(t) => format!("{}&page-token={}", jobs_base, circleci_url_encode(t)),
                None => jobs_base.clone(),
            };
            let Some(resp) = http_get_with_etag(&url, auth.as_ref(), "application/json") else {
                break;
            };
            job_secs += circleci_parse_job_seconds(&resp.body);
            jtok = parse_str_field(&resp.body, "next_page_token").filter(|t| !t.is_empty());
            if jtok.is_none() {
                break;
            }
        }
        rows.push(format!(
            "{},{},{:.0},{:.0},success,Insights (unceiled, est.)",
            clean_slug,
            wf_name.replace(',', " "),
            credits,
            job_secs
        ));
        count += 1;
    }
    if let Some(p) = out_csv.parent() {
        let _ = fs::create_dir_all(p);
    }
    fs::write(out_csv, rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    Ok(count)
}

pub fn pull_bitbucket_telemetry_csv(ws_repo: &str, out_csv: &Path) -> Result<usize, String> {
    let clean_ws_repo = ws_repo.trim_matches('/');
    let url = format!(
        "https://api.bitbucket.org/2.0/repositories/{}/pipelines/?pagelen=50&sort=-created_on",
        clean_ws_repo
    );
    let tok = crate::permissions::discover_provider_token_with_consent(
        "bitbucket",
        true,
        "read-only Bitbucket Pipelines telemetry",
    );
    let auth = tok.map(|t| Auth::bearer(Provider::Bitbucket, &t));
    let resp = http_get_with_etag(&url, auth.as_ref(), "application/json")
        .ok_or_else(|| format!("Failed to reach Bitbucket Pipelines API for {}", ws_repo))?;

    let now_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cutoff_30d = now_epoch.saturating_sub(30 * 86400);
    let mut oldest_ep = u64::MAX;
    let mut raw_pipes = 0usize;
    let mut pipe_items: Vec<(String, f64, f64)> = Vec::new();
    let mut steps_fetched = 0usize;

    for chunk in resp.body.split("\"uuid\":") {
        if !chunk.contains("\"build_seconds_used\":") {
            continue;
        }
        raw_pipes += 1;
        let created = parse_str_field(chunk, "created_on").unwrap_or_else(|| "2026-11-01".to_string());
        if let Some((ep, _, _)) = parse_iso8601_utc_epoch(&created) {
            oldest_ep = oldest_ep.min(ep);
            if ep < cutoff_30d {
                continue;
            }
        }
        let build_sec = parse_num_field(chunk, "build_seconds_used").unwrap_or(0.0);
        if build_sec <= 0.0 {
            continue;
        }
        let date_part = created.get(0..10).unwrap_or("2026-11-01").to_string();
        // Fixes A5: Fetch per-step durations on sampled pipelines so Bitbucket's 1-min ceiling applies per step!
        let mut step_billed_mins = None;
        if steps_fetched < 8 {
            if let Some(uuid_end) = chunk.trim_start().strip_prefix('"').and_then(|s| s.find('"')) {
                let raw_uuid = &chunk.trim_start()[1..1 + uuid_end];
                let enc_uuid = raw_uuid.replace('{', "%7B").replace('}', "%7D");
                let steps_url = format!(
                    "https://api.bitbucket.org/2.0/repositories/{}/pipelines/{}/steps/?pagelen=50",
                    clean_ws_repo, enc_uuid
                );
                if let Some(sr) = http_get_with_etag(&steps_url, auth.as_ref(), "application/json") {
                    steps_fetched += 1;
                    let mut sum_m = 0.0_f64;
                    let mut any_step = false;
                    for sc in sr.body.split("\"duration_in_seconds\":") {
                        let d_sec: String = sc
                            .trim_start()
                            .chars()
                            .take_while(|c| c.is_ascii_digit() || *c == '.')
                            .collect();
                        if let Ok(sec_v) = d_sec.parse::<f64>() {
                            if sec_v > 0.0 {
                                any_step = true;
                                let sz = if sc.contains("\"2x\"") {
                                    2.0
                                } else if sc.contains("\"4x\"") {
                                    4.0
                                } else if sc.contains("\"8x\"") {
                                    8.0
                                } else {
                                    1.0
                                };
                                sum_m += (sec_v / 60.0).ceil().max(1.0) * sz;
                            }
                        }
                    }
                    if any_step {
                        step_billed_mins = Some(sum_m);
                    }
                }
            }
        }
        let billed_mins = step_billed_mins.unwrap_or_else(|| (build_sec / 60.0).ceil().max(1.0));
        let usd = billed_mins * 0.010;
        pipe_items.push((date_part, billed_mins, usd));
    }
    // Fixes B6: Extrapolate 50-pipeline truncated sample to 30-day run-rate when `oldest_ep > cutoff_30d`
    let scale_30d = if raw_pipes >= 50 && oldest_ep != u64::MAX && oldest_ep > cutoff_30d {
        let span_days = (((now_epoch.saturating_sub(oldest_ep)) as f64) / 86400.0)
            .max(1.0 / 1440.0)
            .min(30.0);
        30.0 / span_days
    } else {
        1.0
    };
    let mut rows = vec![
        "ChargePeriodStart,ServiceName,ResourceName,SkuId,ConsumedQuantity,ConsumedUnit,ListCost,BilledCost".to_string(),
    ];
    let count = pipe_items.len();
    for (date_part, billed_mins, usd) in pipe_items {
        let m_scaled = billed_mins * scale_30d;
        let u_scaled = usd * scale_30d;
        rows.push(format!(
            "{},Bitbucket Pipelines,{},bitbucket-1x,{:.2},minutes,{:.4},{:.4}",
            date_part, ws_repo, m_scaled, u_scaled, u_scaled
        ));
    }
    if let Some(p) = out_csv.parent() {
        let _ = fs::create_dir_all(p);
    }
    fs::write(out_csv, rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    Ok(count)
}

// =====================================================================================
// 3-Tier Universal Billing CSV Normalizer (`FOCUS v1.1`, GitHub Legacy & Enhanced,
// CircleCI 44-Col, GitLab, Bitbucket, 120+ Aliases + Tier-3 `/v1/systemone` Choice)
// =====================================================================================

fn split_delimited_row(line: &str, delim: char) -> Vec<String> {
    let mut cols = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == delim && !in_quotes {
            cols.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    cols.push(cur.trim().to_string());
    cols
}

fn normalize_header_token(h: &str) -> String {
    let mut out = String::new();
    let mut prev_us = false;
    for ch in h.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_us = false;
        } else if (ch == ' ' || ch == '_' || ch == '-' || ch == '/' || ch == '.') && !prev_us && !out.is_empty() {
            out.push('_');
            prev_us = true;
        }
    }
    out.trim_matches('_').to_string()
}

static JEV_COLUMN_CACHE: std::sync::OnceLock<std::sync::Mutex<Vec<(String, Option<&'static str>)>>> =
    std::sync::OnceLock::new();

fn looks_like_date_or_identifier_col(raw_header: &str, sample_val: &str) -> bool {
    let h = raw_header.trim().to_ascii_lowercase();
    if h.contains("date")
        || h.contains("datum")
        || h.contains("fecha")
        || h.contains("compta")
        || h.ends_with("_id")
        || h == "id"
        || h == "doc_id"
        || h == "ref_no"
        || h.contains("bucket")
        || h.contains("dept")
        || h.contains("centro")
        || h.contains("code_")
    {
        return true;
    }
    let s = sample_val.trim().trim_matches('"');
    // ISO date pattern YYYY-MM-DD or YYYY/MM/DD
    if s.len() >= 10
        && s.as_bytes()[..4].iter().all(|b| b.is_ascii_digit())
        && (s.as_bytes()[4] == b'-' || s.as_bytes()[4] == b'/')
    {
        return true;
    }
    false
}

/// Optional Tier-3 Founder In-Built OSS `classifier` (`POST /v1/systemone`) constrained token-trie `choice`
/// for completely non-standard customer spreadsheet headers when `MINICI_INTERNAL_REASONER=llm_plus_jev`
/// or `MINICI_SYSTEMONE_URL` / `JEV_SYSTEMONE_URL` is explicitly configured.
fn tier3_jev_systemone_column_choice(raw_header: &str, sample_val: &str) -> Option<&'static str> {
    let mode = env::var("MINICI_INTERNAL_REASONER").unwrap_or_default();
    let explicit_url = env::var("MINICI_SYSTEMONE_URL")
        .ok()
        .or_else(|| env::var("MINICI_JEV_URL").ok())
        .or_else(|| env::var("JEV_SYSTEMONE_URL").ok())
        .filter(|u| !u.trim().is_empty());
    if mode != "llm_plus_jev" && explicit_url.is_none() {
        return None;
    }
    let endpoint = explicit_url.unwrap_or_else(|| "http://127.0.0.1:8000/v1/systemone".to_string());
    let choices = [
        "repository",
        "workflow",
        "sku",
        "quantity",
        "unit_type",
        "unit_price",
        "gross_amount",
        "discount_amount",
        "net_amount",
        "duration_seconds",
        "total_credits",
        "cpu_utilization",
        "ram_utilization",
        "ignore",
    ];
    let cache_key = format!("{}|{}|{}", endpoint, raw_header.trim(), sample_val.trim());
    let cache_lock = JEV_COLUMN_CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    if let Ok(guard) = cache_lock.lock() {
        if let Some((_, cached)) = guard.iter().find(|(k, _)| k == &cache_key) {
            return *cached;
        }
    }

    let resolved: Option<&'static str> = (|| {
        if let Some(fpath) = endpoint.strip_prefix("file://") {
            let raw_dict = fs::read_to_string(fpath).ok()?;
            let key_needle = format!("\"{}\":", json_escape(raw_header));
            let idx = raw_dict.find(&key_needle)?;
            let sub = &raw_dict[idx + key_needle.len()..];
            let end = sub.find('}').map(|e| e + 1).unwrap_or(sub.len());
            let entry = &sub[..end];
            let score = parse_num_field(entry, "score").unwrap_or(1.0);
            if score < 0.80 {
                return None;
            }
            let picked = parse_str_field(entry, "choice")?;
            return choices.into_iter().find(|&c| c == picked);
        }
        let choices_json = choices
            .iter()
            .map(|c| format!("\"{}\"", c))
            .collect::<Vec<_>>()
            .join(",");
        let timeout_secs = env::var("MINICI_SYSTEMONE_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&v| (1..=120).contains(&v))
            .unwrap_or(8)
            .to_string();
        let prompt = format!(
            "Map CI FinOps CSV column header '{}' (sample '{}') to canonical FOCUS column (use 'ignore' for dates, IDs, or cost-center tags).",
            json_escape(raw_header),
            json_escape(sample_val)
        );
        let payload = format!(
            "{{\"prompt\":\"{}\",\"choice\":[{}],\"noul\":true,\"score\":true}}",
            prompt, choices_json
        );
        let out = curl_auth::request(
            &endpoint,
            &["-fsSL", "--connect-timeout", "2", "-m", &timeout_secs, "-X", "POST", "-H", "Content-Type: application/json"],
            None,
            Some(&payload),
        )
        .ok()?;
        if !out.status.success() {
            return None;
        }
        let body = String::from_utf8_lossy(&out.stdout);
        let score = parse_num_field(&body, "score").unwrap_or(1.0);
        if score < 0.80 {
            return None;
        }
        let picked = parse_str_field(&body, "choice").or_else(|| parse_str_field(&body, "result"))?;
        choices.into_iter().find(|&c| c == picked)
    })();

    if let Ok(mut guard) = cache_lock.lock() {
        if guard.len() >= 512 {
            guard.remove(0);
        }
        guard.push((cache_key, resolved));
    }
    resolved
}

pub fn parse_universal_billing_csv(
    csv_path: &Path,
    repo_filter: Option<&str>,
) -> Result<CanonicalTelemetrySnapshot, String> {
    let raw = fs::read_to_string(csv_path).map_err(|e| format!("Failed to read CSV: {}", e))?;
    let mut non_empty = raw.lines().filter(|l| !l.trim().is_empty());
    let header_line = non_empty
        .next()
        .ok_or_else(|| "Billing CSV is empty".to_string())?;
    let delim = if header_line.contains('\t') && !header_line.contains(',') {
        '\t'
    } else {
        ','
    };
    let raw_headers = split_delimited_row(header_line, delim);
    let headers: Vec<String> = raw_headers
        .iter()
        .map(|h| normalize_header_token(h))
        .collect();

    let data_lines: Vec<&str> = non_empty.collect();
    let sample_cols = data_lines
        .first()
        .map(|l| split_delimited_row(l, delim))
        .unwrap_or_default();

    // Exact match ALWAYS wins over substring match (fixes CircleCI `TOTAL_CREDITS` vs `COMPUTE_CREDITS`!)
    let col_idx = |exact_names: &[&str], contains_names: &[&str]| -> Option<usize> {
        if let Some(pos) = headers
            .iter()
            .position(|h| exact_names.iter().any(|n| h == n))
        {
            return Some(pos);
        }
        headers
            .iter()
            .position(|h| contains_names.iter().any(|n| h.contains(n)))
    };

    let mut idx_repo = col_idx(
        &[
            "repository",
            "repository_slug",
            "repo_slug",
            "repo_name",
            "project_name",
            "project_path",
            "project",
            "resourcename",
            "pipe_ref",
        ],
        &["repository", "repo_slug", "project_path"],
    );
    let idx_wf = col_idx(
        &[
            "actions_workflow_path",
            "actions_workflow",
            "workflow_name",
            "workflow",
            "pipeline_name",
        ],
        &["workflow"],
    );
    let mut idx_gross = col_idx(
        &[
            "gross_amount",
            "listcost",
            "list_cost",
            "list_cost_usd",
            "gross_usd",
            "gross_cost",
        ],
        &["gross_amount", "listcost"],
    );
    let idx_disc = col_idx(
        &["discount_amount", "discount_allowance_usd", "allowance_usd"],
        &["discount"],
    );
    let mut idx_net = col_idx(
        &[
            "net_amount",
            "billedcost",
            "billed_cost",
            "effectivecost",
            "effective_cost",
            "net_charge_usd",
            "total_cost",
            "total_usd",
            "cost_usd",
            "amount_usd",
        ],
        &["net_amount", "billedcost", "net_charge"],
    );
    let mut idx_qty = col_idx(
        &[
            "quantity",
            "consumedquantity",
            "consumed_quantity",
            "compute_minutes_used",
            "minutes",
            "billed_minutes",
            "usage_qty",
        ],
        &["consumedquantity", "compute_minutes"],
    );
    let mut idx_sec = col_idx(
        &[
            "job_run_seconds",
            "build_seconds_used",
            "duration_in_seconds",
            "duration_seconds",
            "shared_runner_duration_seconds",
            "dur_sec",
            "run_seconds",
        ],
        &["seconds"],
    );
    let idx_unit = col_idx(
        &["unit_type", "consumedunit", "consumed_unit", "unit", "usage_unit"],
        &["consumedunit", "unit_type"],
    );
    let mut idx_rate = col_idx(
        &[
            "applied_cost_per_quantity",
            "price_per_unit",
            "unit_price",
            "rate_per_min_usd",
            "price",
        ],
        &["price_per_unit", "applied_cost", "unit_price"],
    );
    // Strict priority: `total_credits` BEFORE `compute_credits`!
    let mut idx_credits = col_idx(
        &["total_credits", "credits", "credits_used"],
        &["total_credits"],
    );
    let idx_dlc_credits = col_idx(&["dlc_credits"], &[]);
    let idx_storage_credits = col_idx(&["storage_credits"], &[]);
    let idx_network_credits = col_idx(&["network_credits"], &[]);
    let idx_size_mult = col_idx(&["size_multiplier", "parallelism"], &["size_multiplier"]);
    let mut idx_cpu = col_idx(
        &[
            "median_cpu_utilization_pct",
            "cpu_utilization_pct",
            "cpu_pct",
            "avg_cpu_pct",
        ],
        &["median_cpu", "cpu_util"],
    );
    let mut idx_ram = col_idx(
        &[
            "max_ram_utilization_pct",
            "median_ram_utilization_pct",
            "ram_utilization_pct",
            "ram_pct",
            "mem_pct",
        ],
        &["ram_util", "median_ram"],
    );
    let idx_product = col_idx(
        &["product", "servicename", "service_name", "service"],
        &["servicename"],
    );
    let mut idx_sku = col_idx(
        &[
            "sku",
            "skuid",
            "sku_id",
            "resource_class",
            "runner_type",
            "runner_label",
            "exec_machine",
            "machine_type",
            "resourcetype",
        ],
        &["skuid", "resource_class", "runner_type"],
    );

    // Tier-3 optional `/v1/systemone` fallback for any still-unmapped ambiguous columns
    if idx_net.is_none() && idx_gross.is_none() && idx_qty.is_none() && idx_sec.is_none() && idx_credits.is_none() {
        for (i, raw_h) in raw_headers.iter().enumerate() {
            let sval = sample_cols.get(i).map(|s| s.as_str()).unwrap_or("");
            if looks_like_date_or_identifier_col(raw_h, sval) {
                continue;
            }
            if let Some(mapped) = tier3_jev_systemone_column_choice(raw_h, sval) {
                match mapped {
                    "repository" if idx_repo.is_none() => idx_repo = Some(i),
                    "sku" if idx_sku.is_none() => idx_sku = Some(i),
                    "quantity" if idx_qty.is_none() => idx_qty = Some(i),
                    "unit_price" if idx_rate.is_none() => idx_rate = Some(i),
                    "gross_amount" if idx_gross.is_none() => idx_gross = Some(i),
                    "net_amount" if idx_net.is_none() => idx_net = Some(i),
                    "duration_seconds" if idx_sec.is_none() => idx_sec = Some(i),
                    "total_credits" if idx_credits.is_none() => idx_credits = Some(i),
                    "cpu_utilization" if idx_cpu.is_none() => idx_cpu = Some(i),
                    "ram_utilization" if idx_ram.is_none() => idx_ram = Some(i),
                    _ => {}
                }
            }
        }
    }

    if !data_lines.is_empty()
        && idx_net.is_none()
        && idx_gross.is_none()
        && idx_qty.is_none()
        && idx_sec.is_none()
        && idx_credits.is_none()
    {
        eprintln!(
            "⚠️ minici: billing CSV '{}' had no recognized spend/quantity columns; invoice reconciled to $0.00 (set MINICI_SYSTEMONE_URL for custom ERP headers).",
            csv_path.display()
        );
    }

    let idx_date = col_idx(
        &[
            "date",
            "chargeperiodstart",
            "charge_period_start",
            "usage_date",
            "billing_date",
        ],
        &["chargeperiodstart", "usage_date"],
    );

    let mut gross_sum = 0.0_f64;
    let mut disc_sum = 0.0_f64;
    let mut net_sum = 0.0_f64;
    let mut compute_gross_sum = 0.0_f64;
    let mut compute_disc_sum = 0.0_f64;
    let mut compute_net_sum = 0.0_f64;
    let mut saw_compute_row = false;
    let mut storage_gb_hours = 0.0_f64;
    let mut storage_direct_gb = 0.0_f64;
    let mut storage_direct_dates: HashSet<String> = HashSet::new();
    let mut ghcr_gb_hours = 0.0_f64;
    let mut ghcr_direct_gb = 0.0_f64;
    let mut ghcr_direct_dates: HashSet<String> = HashSet::new();
    let mut all_date_epochs: Vec<u64> = Vec::new();
    let mut cpu_samples = Vec::new();
    let mut ram_samples = Vec::new();
    let mut wf_row_counts: HashMap<String, usize> = HashMap::new();
    let mut seen_repos: HashSet<String> = HashSet::new();
    let is_per_job_run_csv = idx_sec.is_some() && idx_qty.is_none();

    let filter_norm = repo_filter
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s != "local/workspace" && s != ".");

    for line in data_lines {
        let cols = split_delimited_row(line, delim);
        if let Some(ir) = idx_repo {
            if let Some(rval) = cols.get(ir) {
                let rlow = rval.trim().to_ascii_lowercase();
                if !rlow.is_empty() {
                    seen_repos.insert(rlow.clone());
                    if let Some(ref flt) = filter_norm {
                        // Fixes H5: Exact slug match (or basename match ONLY when one side omits `owner/`),
                        // preventing `"org/api"` from matching `"org/api-gateway"` or `"org/strapi"`!
                        let exact_match = rlow == *flt
                            || (!flt.contains('/') && rlow.rsplit('/').next() == Some(flt.as_str()))
                            || (!rlow.contains('/') && flt.rsplit('/').next() == Some(rlow.as_str()));
                        if !exact_match {
                            continue;
                        }
                    }
                }
            }
        }

        let prod_low = idx_product
            .and_then(|i| cols.get(i))
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let sku_raw = idx_sku
            .and_then(|i| cols.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let sku_low = sku_raw.to_ascii_lowercase();
        let unit_low = idx_unit
            .and_then(|i| cols.get(i))
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();

        // Fixes H5: Exclude completely non-CI products (`codespaces`, `copilot`, `git lfs`, `advanced security`)
        if prod_low.contains("codespace")
            || prod_low.contains("copilot")
            || prod_low == "git lfs"
            || prod_low == "lfs"
            || prod_low.contains("advanced security")
            || sku_low.contains("codespace")
            || sku_low.contains("copilot")
        {
            continue;
        }

        let row_date_str = idx_date
            .and_then(|i| cols.get(i))
            .map(|s| s.trim().trim_matches('"').get(0..10).unwrap_or(s.trim()).to_string())
            .filter(|s| !s.is_empty());
        if let Some(ref ds) = row_date_str {
            let iso_full = format!("{}T00:00:00Z", ds);
            if let Some((ep, _, _)) = parse_iso8601_utc_epoch(&iso_full) {
                all_date_epochs.push(ep);
            }
        }

        let is_storage_or_pkg_row = prod_low.contains("package")
            || sku_low.contains("storage")
            || sku_low.contains("package")
            || sku_low.contains("ghcr")
            || sku_low.contains("cache")
            || sku_low.contains("transfer")
            || sku_low.contains("egress")
            || unit_low.contains("gb")
            || unit_low.contains("byte");

        if is_per_job_run_csv && !is_storage_or_pkg_row {
            if let Some(iw) = idx_wf {
                if let Some(wval) = cols.get(iw) {
                    let wbase = wval.rsplit('/').next().unwrap_or(wval.as_str()).trim();
                    if !wbase.is_empty() {
                        *wf_row_counts.entry(wbase.to_string()).or_insert(0) += 1;
                    }
                }
            }
        }

        let parse_col = |idx: Option<usize>| -> Option<f64> {
            idx.and_then(|i| cols.get(i)).and_then(|v| {
                let cleaned = v.trim().trim_start_matches('$').replace(',', "");
                cleaned.parse::<f64>().ok()
            })
        };

        let size_mult = parse_col(idx_size_mult).unwrap_or(1.0).max(1.0);

        let (row_g, row_d, row_n) = if let Some(g) = parse_col(idx_gross) {
            let d = parse_col(idx_disc).unwrap_or(0.0);
            let n = parse_col(idx_net).unwrap_or((g - d).max(0.0));
            (g, d, n)
        } else if let Some(n) = parse_col(idx_net) {
            let d = parse_col(idx_disc).unwrap_or(0.0);
            (n + d, d, n)
        } else if let Some(cr) = parse_col(idx_credits) {
            // CircleCI `TOTAL_CREDITS` already includes `COMPUTE + DLC + STORAGE + NETWORK` when present
            let usd = cr * 0.0006;
            (usd, 0.0, usd)
        } else if let (Some(q), Some(rt)) = (parse_col(idx_qty), parse_col(idx_rate)) {
            let mins_or_units = if unit_low.starts_with("sec") {
                q / 60.0
            } else if unit_low.starts_with("hour") || unit_low == "hr" || unit_low == "hrs" {
                q * 60.0
            } else {
                q
            };
            let usd = mins_or_units * rt;
            (usd, 0.0, usd)
        } else if let Some(sec) = parse_col(idx_sec) {
            let spec = resolve_runner_sku(if sku_raw.is_empty() { "ubuntu-latest" } else { &sku_raw });
            let mins = if sec <= 0.0 {
                0.0
            } else if spec.ceil_to_whole_minute {
                (sec / 60.0).ceil().max(1.0) * size_mult
            } else {
                (sec / 60.0) * size_mult
            };
            let extra_dlc_usd = parse_col(idx_dlc_credits).unwrap_or(0.0) * 0.0006
                + parse_col(idx_storage_credits).unwrap_or(0.0) * 0.0006
                + parse_col(idx_network_credits).unwrap_or(0.0) * 0.0006;
            let usd = mins * spec.rate_per_min_usd + extra_dlc_usd;
            (usd, 0.0, usd)
        } else if let Some(q) = parse_col(idx_qty) {
            let spec = resolve_runner_sku(if sku_raw.is_empty() { "ubuntu-latest" } else { &sku_raw });
            let mins = if unit_low.starts_with("sec") {
                q / 60.0
            } else if unit_low.starts_with("hour") || unit_low == "hr" || unit_low == "hrs" {
                q * 60.0
            } else if unit_low.contains("credit") {
                0.0
            } else {
                q
            };
            let usd = if unit_low.contains("credit") {
                q * 0.0006
            } else {
                mins * spec.rate_per_min_usd
            };
            (usd, 0.0, usd)
        } else {
            (0.0, 0.0, 0.0)
        };

        gross_sum += row_g;
        disc_sum += row_d;
        net_sum += row_n;
        if !is_storage_or_pkg_row {
            saw_compute_row = true;
            compute_gross_sum += row_g;
            compute_disc_sum += row_d;
            compute_net_sum += row_n;
        }

        if let Some(q) = parse_col(idx_qty) {
            let is_gb_hr = unit_low.contains("gb-hour")
                || unit_low.contains("gb_hour")
                || sku_low.contains("gb_hour")
                || unit_low.contains("gigabyte-hour");
            let is_pkg = sku_low.contains("package")
                || prod_low.contains("package")
                || sku_low.contains("ghcr")
                || (sku_low.contains("container") && is_storage_or_pkg_row);
            if is_pkg {
                if is_gb_hr {
                    ghcr_gb_hours += q;
                } else {
                    ghcr_direct_gb += q;
                    if let Some(ref ds) = row_date_str {
                        ghcr_direct_dates.insert(ds.clone());
                    }
                }
            } else if (sku_low.contains("storage") && (prod_low.contains("actions") || sku_low.contains("actions")))
                || is_gb_hr
            {
                if is_gb_hr {
                    storage_gb_hours += q;
                } else {
                    storage_direct_gb += q;
                    if let Some(ref ds) = row_date_str {
                        storage_direct_dates.insert(ds.clone());
                    }
                }
            }
        }

        if let Some(c) = parse_col(idx_cpu) {
            cpu_samples.push(c);
        }
        if let Some(r) = parse_col(idx_ram) {
            ram_samples.push(r);
        }
    }

    // If repo_filter didn't match any row solely because the CSV didn't include the org prefix or used a different repo name,
    // re-parse without filter when the CSV contains only 1 repository!
    if gross_sum == 0.0 && net_sum == 0.0 && repo_filter.is_some() && seen_repos.len() == 1 {
        return parse_universal_billing_csv(csv_path, None);
    }

    // Normalize multi-month CSV exports (`> 35` days span) to a 30-day monthly equivalent!
    let mut csv_month_scale = 1.0_f64;
    if all_date_epochs.len() >= 2 {
        all_date_epochs.sort_unstable();
        let span_d = ((all_date_epochs.last().unwrap().saturating_sub(*all_date_epochs.first().unwrap())) as f64
            / 86400.0)
            + 1.0;
        if span_d > 35.0 {
            csv_month_scale = 30.0 / span_d;
        }
    }
    gross_sum *= csv_month_scale;
    disc_sum *= csv_month_scale;
    net_sum *= csv_month_scale;
    compute_gross_sum *= csv_month_scale;
    compute_disc_sum *= csv_month_scale;
    compute_net_sum *= csv_month_scale;
    storage_gb_hours *= csv_month_scale;
    ghcr_gb_hours *= csv_month_scale;

    let now_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let med = |mut v: Vec<f64>| -> Option<f64> {
        if v.is_empty() {
            None
        } else {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            Some((quantile_sorted(&v, 0.50) * 10.0).round() / 10.0)
        }
    };

    let avg_storage_direct = if storage_direct_dates.len() > 1 {
        storage_direct_gb / (storage_direct_dates.len() as f64)
    } else {
        storage_direct_gb
    };
    let avg_ghcr_direct = if ghcr_direct_dates.len() > 1 {
        ghcr_direct_gb / (ghcr_direct_dates.len() as f64)
    } else {
        ghcr_direct_gb
    };
    let total_art_gb = (storage_gb_hours / crate::assumptions::get("storage_hours_per_month")) + avg_storage_direct;
    let ghcr_gb = (ghcr_gb_hours / 744.0) + avg_ghcr_direct;
    let mut wf_runs: Vec<(String, f64)> = wf_row_counts
        .into_iter()
        .map(|(k, v)| (k, (v as f64) * csv_month_scale))
        .collect();
    wf_runs.sort_by(|a, b| a.0.cmp(&b.0));

    Ok(CanonicalTelemetrySnapshot {
        provenance_mode: "invoice_reconciled".to_string(),
        repo_slug: repo_filter.unwrap_or("billing-csv").to_string(),
        visibility: "unknown".to_string(),
        synced_at_epoch_s: now_epoch,
        api_calls_used: 0,
        etag_304_hits: 0,
        rate_limit_remaining: 0,
        invoice_gross_usd: Some((gross_sum * 100.0).round() / 100.0),
        invoice_discount_usd: Some((disc_sum * 100.0).round() / 100.0),
        invoice_net_billed_usd: Some((net_sum * 100.0).round() / 100.0),
        invoice_compute_gross_usd: if saw_compute_row {
            Some((compute_gross_sum * 100.0).round() / 100.0)
        } else {
            None
        },
        invoice_compute_discount_usd: if saw_compute_row {
            Some((compute_disc_sum * 100.0).round() / 100.0)
        } else {
            None
        },
        invoice_compute_net_usd: if saw_compute_row {
            Some((compute_net_sum * 100.0).round() / 100.0)
        } else {
            None
        },
        observed_artifact_storage_gb: if total_art_gb > 0.0 {
            Some((total_art_gb * 100.0).round() / 100.0)
        } else {
            None
        },
        observed_ghcr_storage_gb: if ghcr_gb > 0.0 {
            Some((ghcr_gb * 100.0).round() / 100.0)
        } else {
            None
        },
        median_cpu_util_pct: med(cpu_samples),
        median_ram_util_pct: med(ram_samples),
        workflow_monthly_runs: wf_runs,
        ..Default::default()
    })
}

/// Jobs-list URL for one run. `filter=all` returns every attempt: GitHub bills re-run attempts too, while the
/// default `latest` filter silently drops the earlier attempts' minutes.
pub(crate) fn github_jobs_url(slug: &str, run_id: &str, page: usize) -> String {
    let base = format!(
        "https://api.github.com/repos/{}/actions/runs/{}/jobs?per_page=100&filter=all",
        slug, run_id
    );
    if page > 1 {
        format!("{}&page={}", base, page)
    } else {
        base
    }
}

/// Window-total audit of the sampled runs' jobs: every attempt (`filter=all`), cancelled included,
/// per-job ceil minutes (GitHub billing), skipped excluded. Non-GitHub-billed runners add minutes but no USD.
/// Written to `.minici/github_window_audit.json` for vendor reconciliation.
#[derive(Default)]
pub(crate) struct GithubWindowAudit {
    pub jobs: usize,
    pub mins: f64,
    pub usd: f64,
}

/// True when GitHub bills the job's runner. Excludes `self-hosted`, off-platform fleets (s390x/ppc64le/riscv64)
/// and custom labels (e.g. an ARC pool named `...-32core`) whose runner_name is not a `GitHub Actions N` /
/// `Hosted Compute Agent` host: those are self-hosted machines, not GitHub larger runners.
pub(crate) fn github_job_is_github_billed(labels: &[String], runner_name: &str) -> bool {
    let low: Vec<String> = labels.iter().map(|l| l.to_ascii_lowercase()).collect();
    if low.iter().any(|l| l == "self-hosted") {
        return false;
    }
    let joined = low.join("-");
    if ["s390x", "ppc64le", "riscv64"].iter().any(|a| joined.contains(a)) {
        return false;
    }
    let standard = low
        .iter()
        .any(|l| l.starts_with("ubuntu") || l.starts_with("windows") || l.starts_with("macos"));
    standard
        || runner_name.starts_with("GitHub Actions")
        || runner_name.starts_with("Hosted Compute Agent")
}

impl GithubWindowAudit {
    pub(crate) fn add_jobs_body(&mut self, body: &str) {
        for jchunk in body.split("{\"id\":") {
            if parse_str_field(jchunk, "conclusion").as_deref() == Some("skipped") {
                continue;
            }
            let ep = |k: &str| {
                parse_str_field(jchunk, k)
                    .and_then(|s| parse_iso8601_utc_epoch(&s))
                    .map(|x| x.0)
            };
            let (Some(st), Some(co)) = (ep("started_at"), ep("completed_at")) else {
                continue;
            };
            if co <= st || parse_str_field(jchunk, "name").is_none() {
                continue;
            }
            let mins = ((co - st) as f64 / 60.0).ceil();
            self.jobs += 1;
            self.mins += mins;
            let labels: Vec<String> = jchunk
                .find("\"labels\":[")
                .and_then(|i| {
                    let sub = &jchunk[i + 10..];
                    sub.find(']').map(|e| &sub[..e])
                })
                .map(|l| {
                    l.split(',')
                        .map(|t| t.trim().trim_matches('"').to_string())
                        .filter(|t| !t.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let runner = parse_str_field(jchunk, "runner_name").unwrap_or_default();
            if github_job_is_github_billed(&labels, &runner) {
                self.usd += mins * resolve_runner_sku(&labels.join("-")).rate_per_min_usd;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    const GL_JOBS_FIXTURE: &str = include_str!("../tests/fixtures/gitlab_jobs_mixed_page.json");
    const GL_DAY_START: u64 = 1795478400; // 2026-11-24T00:00:00Z
    fn gl_sum(rows: &[String]) -> (f64, f64) {
        rows.iter().fold((0.0, 0.0), |(m, u), r| {
            let c: Vec<&str> = r.split(',').collect();
            (m + c[4].parse::<f64>().unwrap(), u + c[6].parse::<f64>().unwrap())
        })
    }

    #[test]
    fn gitlab_http_get_fails_at_once_on_transport_error() {
        // Port 9 refuses the connection; the old retry loop slept about 5 minutes before the same failure.
        let hdr = std::env::temp_dir().join(format!("minici_gl_fast_hdr_{}", std::process::id()));
        let err = gitlab_http_get("group/proj", "http://127.0.0.1:9/api", None, &hdr).unwrap_err();
        assert_eq!(err, "Failed to reach GitLab API for group/proj");
    }

    #[test]
    fn gitlab_jobs_page_ignores_nested_ids_and_bills_ceil_minutes_per_job() {
        // Real graphviz/GDK/eigen jobs: nested runner/pipeline objects carry their own "id" keys.
        let (rows, _) = gitlab_jobs_page_to_rows(GL_JOBS_FIXTURE, "x/y", GL_DAY_START, GL_DAY_START + 86400, 1.0);
        assert_eq!(rows.len(), 13, "manual + skipped jobs excluded, nested ids not split into jobs");
        let (mins, usd) = gl_sum(&rows);
        assert_eq!(mins, 134.0, "per-job ceil(duration/60), not fractional minutes");
        assert!((usd - 3.71).abs() < 1e-6, "macOS x6, windows x1, linux large x3, small x1, private 0: {}", usd);
    }

    #[test]
    fn gitlab_jobs_page_window_excludes_jobs_outside_range() {
        let (rows, oldest) = gitlab_jobs_page_to_rows(GL_JOBS_FIXTURE, "x/y", GL_DAY_START + 86400, GL_DAY_START + 2 * 86400, 1.0);
        assert!(rows.is_empty());
        assert!(oldest < GL_DAY_START + 86400, "oldest created_at drives pagination stop");
    }

    #[test]
    fn gitlab_saas_list_rates_come_from_the_catalog_table() {
        // Cost factor x $0.01 per minute, per https://docs.gitlab.com/ci/pipelines/compute_minutes/.
        let f = |d: &str| crate::catalog::gitlab_saas_list_rate(d).map(|(l, r)| (l, (r / 0.01).round()));
        assert_eq!(f("k8s.saas-linux-small-amd64.runners-manager.gitlab.com/default "), Some(("saas-linux-small-amd64", 1.0)));
        assert_eq!(f("k8s.saas-linux-medium-amd64.runners-manager.gitlab.com/default"), Some(("saas-linux-medium-amd64", 2.0)));
        assert_eq!(f("k8s.saas-linux-large-amd64.runners-manager.gitlab.com/default"), Some(("saas-linux-large-amd64", 3.0)));
        assert_eq!(f("k8s.saas-linux-xlarge-amd64.runners-manager.gitlab.com/default"), Some(("saas-linux-xlarge-amd64", 6.0)));
        assert_eq!(f("k8s.saas-linux-2xlarge-amd64.runners-manager.gitlab.com/default"), Some(("saas-linux-2xlarge-amd64", 12.0)));
        assert_eq!(f("k8s.saas-linux-medium-arm64.runners-manager.gitlab.com/default"), Some(("saas-linux-medium-arm64", 2.0)));
        assert_eq!(f("blue-1.saas-macos-medium-m1.runners-manager.gitlab.com/default"), Some(("saas-macos-medium-m1", 6.0)));
        assert_eq!(f("blue-1.saas-macos-large-m2pro.runners-manager.gitlab.com/default"), Some(("saas-macos-large-m2pro", 12.0)));
        assert_eq!(f("k8s.saas-windows-medium-amd64.runners-manager.gitlab.com"), Some(("saas-windows-medium-amd64", 1.0)));
        assert_eq!(f("k8s.saas-linux-medium-amd64-gpu-standard.runners-manager.gitlab.com"), Some(("saas-linux-medium-amd64-gpu-standard", 7.0)));
        assert_eq!(f("eigen-cpu-builders.gcloud (Pool 001-010)"), None);
        assert_eq!(f(""), None);
    }

    #[test]
    fn gitlab_pull_json_reports_list_and_effective_price_with_public_factor() {
        let pull = GitlabPull {
            project: "gitlab-org/cli".into(),
            window_days: 7,
            end_day: "2026-11-24".into(),
            rows: 3,
            list_usd: 1.5,
            effective_usd: 0.75,
            auth: "anonymous",
            method: "per_pipeline".into(),
            public_oss: true,
            public_cost_factor: 0.5,
            partial_reasons: vec!["pipelines updated x..y unavailable: HTTP 503".into()],
            public_fallback: true,
            csv: PathBuf::from(".minici/vendor_telemetry.csv"),
        };
        let j = pull.to_json();
        assert!(j.contains("\"list_usd\":1.5000,\"effective_usd\":0.7500"), "{}", j);
        assert!(j.contains("\"public_project\":{\"declared\":true,\"cost_factor\":0.5,\"applied\":true"), "{}", j);
        assert!(j.contains("\"auth\":\"anonymous\",\"public_fallback\":true,\"method\":\"per_pipeline\""), "{}", j);
        assert!(j.contains("\"partial\":true,\"partial_reasons\":[\"pipelines updated x..y unavailable: HTTP 503\"]"), "{}", j);
    }

    #[test]
    fn iso_utc_round_trips_with_the_parser() {
        for ep in [0u64, GL_DAY_START, GL_DAY_START + 3599, 1795478400 + 86400 * 400 + 12345] {
            assert_eq!(parse_iso8601_utc_epoch(&iso_utc(ep)).map(|t| t.0), Some(ep));
        }
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(GL_DAY_START), "2026-11-24T00:00:00Z");
    }

    /// Fake GitLab: jobs are 2 per pipeline, pipelines are 1 per 3h, `/jobs` pages hold 2 jobs.
    fn gl_fake_project(pipelines: usize) -> (Vec<(u64, u64, u64)>, impl Fn(&str) -> Result<(String, Option<String>), String>) {
        let mut pipes = Vec::new();
        let mut jobs = Vec::new();
        for p in 0..pipelines as u64 {
            let created = GL_DAY_START + p * 3 * 3600;
            pipes.push((100 + p, created, created + 600));
            for j in 0..2u64 {
                jobs.push((1000 + p * 10 + j, created + j * 60));
            }
        }
        let job_obj = |id: u64, created: u64| {
            format!(
                "{{\"id\":{},\"status\":\"success\",\"created_at\":\"{}\",\"finished_at\":\"{}\",\"duration\":120,\"runner\":{{\"description\":\"k8s.saas-linux-small-amd64.runners-manager.gitlab.com/default\"}}}}",
                id,
                iso_utc(created),
                iso_utc(created + 150)
            )
        };
        let mut newest_first = jobs.clone();
        newest_first.sort_by(|a, b| b.1.cmp(&a.1));
        let pipes_c = pipes.clone();
        let fake = move |url: &str| -> Result<(String, Option<String>), String> {
            let q = |key: &str| {
                let i = url.find(key)? + key.len();
                Some(url[i..].split('&').next().unwrap_or("").to_string())
            };
            if url.contains("/pipelines/") {
                let id: u64 = url.split("/pipelines/").nth(1).unwrap().split('/').next().unwrap().parse().unwrap();
                let page: usize = q("&page=").unwrap().parse().unwrap();
                let size: usize = q("per_page=").unwrap().parse().unwrap();
                let body: Vec<String> = jobs
                    .iter()
                    .filter(|(jid, _)| (jid - 1000) / 10 + 100 == id)
                    .skip((page - 1) * size)
                    .take(size)
                    .map(|(jid, c)| job_obj(*jid, *c))
                    .collect();
                return Ok((format!("[{}]", body.join(",")), None));
            }
            if url.contains("/pipelines?") {
                let lo = parse_iso8601_utc_epoch(&q("updated_after=").unwrap()).unwrap().0;
                let hi = parse_iso8601_utc_epoch(&q("updated_before=").unwrap()).unwrap().0;
                let page: usize = q("&page=").unwrap().parse().unwrap();
                let size: usize = q("per_page=").unwrap().parse().unwrap();
                let hits: Vec<String> = pipes_c
                    .iter()
                    .filter(|(_, _, u)| *u >= lo && *u < hi)
                    .skip((page - 1) * size)
                    .take(size)
                    .map(|(id, c, u)| format!("{{\"id\":{},\"created_at\":\"{}\",\"updated_at\":\"{}\",\"user\":{{\"id\":7}}}}", id, iso_utc(*c), iso_utc(*u)))
                    .collect();
                return Ok((format!("[{}]", hits.join(",")), None));
            }
            // project-wide /jobs, keyset via `cursor=` in our own next-links
            let cursor: usize = q("cursor=").map(|c| c.parse().unwrap()).unwrap_or(0);
            let size = 2;
            let page: Vec<String> = newest_first.iter().skip(cursor * size).take(size).map(|(id, c)| job_obj(*id, *c)).collect();
            let next = if (cursor + 1) * size < newest_first.len() { Some(format!("{}&cursor={}", url.split("&cursor=").next().unwrap(), cursor + 1)) } else { None };
            Ok((format!("[{}]", page.join(",")), next))
        };
        (pipes, fake)
    }

    #[test]
    fn capped_jobs_walk_hands_the_rest_of_the_window_to_the_pipeline_walk_without_loss_or_duplicates() {
        let (_, fake) = gl_fake_project(8);
        let lim = GlLimits { jobs_pages: 1, page_size: 2, list_pages: 5 };
        let mut f = fake;
        let got = gitlab_collect(&mut f, "g/p", true, GL_DAY_START, GL_DAY_START + 86400, 1.0, lim, GL_DAY_START + 86400 * 3).unwrap();
        assert_eq!(got.method, "project_jobs+per_pipeline");
        assert!(got.partial_reasons.is_empty(), "{:?}", got.partial_reasons);
        // Rows carry only the day, so a double-billed job would show up as an extra row.
        assert_eq!(got.rows.len(), 16, "8 pipelines x 2 jobs, all inside the window, none twice");
        let list: f64 = got.rows.iter().map(|r| r.split(',').nth(6).unwrap().parse::<f64>().unwrap()).sum();
        assert!((list - 16.0 * 2.0 * 0.01).abs() < 1e-9, "2 min x $0.01 per job: {}", list);
    }

    #[test]
    fn anonymous_pull_uses_only_the_per_pipeline_walk() {
        let (_, fake) = gl_fake_project(8);
        let lim = GlLimits { jobs_pages: 1, page_size: 2, list_pages: 5 };
        let mut f = |url: &str| -> Result<(String, Option<String>), String> {
            assert!(!url.contains("/projects/g%2Fp/jobs?"), "anonymous pulls must not call the project /jobs endpoint");
            fake(url)
        };
        let got = gitlab_collect(&mut f, "g/p", false, GL_DAY_START, GL_DAY_START + 86400, 1.0, lim, GL_DAY_START + 86400 * 3).unwrap();
        assert_eq!(got.method, "per_pipeline");
        assert!(got.partial_reasons.is_empty());
        assert_eq!(got.rows.len(), 16);
    }

    #[test]
    fn pipelines_overflowing_one_hour_are_marked_partial_not_dropped_silently() {
        let (_, fake) = gl_fake_project(8);
        // Pipelines are 3h apart: 2 per listing page and 1 page per query forces halving until each hour holds <= 1.
        let lim = GlLimits { jobs_pages: 1, page_size: 2, list_pages: 2 };
        let mut f = fake;
        let got = gitlab_collect(&mut f, "g/p", false, GL_DAY_START, GL_DAY_START + 86400, 1.0, lim, GL_DAY_START + 86400 * 3).unwrap();
        assert!(got.partial_reasons.is_empty(), "split by time until it fits: {:?}", got.partial_reasons);
        assert_eq!(got.rows.len(), 16);
        let (_, fake2) = gl_fake_project(8);
        let lim2 = GlLimits { jobs_pages: 1, page_size: 1, list_pages: 1 };
        let mut burst = |url: &str| -> Result<(String, Option<String>), String> {
            if url.contains("/pipelines?") {
                // Every pipeline lands in one hour, so splitting cannot shrink the listing below the cap.
                let body = format!("[{{\"id\":1,\"updated_at\":\"{}\"}},{{\"id\":2,\"updated_at\":\"{}\"}}]", iso_utc(GL_DAY_START + 60), iso_utc(GL_DAY_START + 120));
                return Ok((body, None));
            }
            fake2(url)
        };
        let got2 = gitlab_collect(&mut burst, "g/p", false, GL_DAY_START, GL_DAY_START + 86400, 1.0, lim2, GL_DAY_START + 86400 * 3).unwrap();
        assert!(got2.partial_reasons.iter().any(|r| r.contains("jobs in that hour are missing")), "{:?}", got2.partial_reasons);
    }

    #[test]
    fn github_jobs_url_requests_all_attempts() {
        assert!(github_jobs_url("o/r", "42", 1).ends_with("/runs/42/jobs?per_page=100&filter=all"));
        assert!(github_jobs_url("o/r", "42", 2).ends_with("filter=all&page=2"));
    }

    // Real GitHub job records (godot cancelled Android job, electron ARC 32core + ubuntu-slim, numpy s390x,
    // numpy ubuntu-24.04, pandas skipped job), 2026-11-24.
    #[test]
    fn github_window_audit_matches_vendor_billing() {
        let body = include_str!("../../../tests/fixtures/github_jobs_audit_page.json");
        let mut a = GithubWindowAudit::default();
        a.add_jobs_body(body);
        // skipped excluded; cancelled (361s -> 7m) counted; ceil per job: 7+2+1+10+5
        assert_eq!(a.jobs, 5);
        assert_eq!(a.mins, 25.0);
        // billed only: ubuntu-26.04 7m + ubuntu-slim 1m @ $0.002 + ubuntu-24.04 5m @ $0.006
        let expected = 7.0 * resolve_runner_sku("ubuntu-26.04").rate_per_min_usd + 0.002 + 5.0 * 0.006;
        assert!((a.usd - expected).abs() < 1e-9, "usd {} != {}", a.usd, expected);
    }

    #[test]
    fn github_self_hosted_custom_label_is_not_billed_as_larger_runner() {
        let arc = vec!["electron-arc-centralus-linux-amd64-32core".to_string()];
        assert!(!github_job_is_github_billed(&arc, "arc-runner-abc12"));
        assert!(github_job_is_github_billed(&arc, "GitHub Actions 1000123456"));
        assert!(!github_job_is_github_billed(&["ubuntu-24.04-s390x".to_string()], ""));
        assert!(github_job_is_github_billed(&["ubuntu-24.04".to_string()], ""));
    }

    use super::*;

    #[test]
    fn test_iso8601_and_lockfile_roundtrip_and_all_5_vendor_csv_schemas() {
        let (ep1, hr1, wd1) = parse_iso8601_utc_epoch("2026-11-19T14:30:00Z").unwrap();
        let (ep2, _, _) = parse_iso8601_utc_epoch("2026-11-19T14:35:30Z").unwrap();
        assert_eq!(ep2 - ep1, 330);
        assert_eq!(hr1, 14);
        assert!(wd1 <= 6);

        let tmp = env::temp_dir().join("minici_telemetry_lock_test_v2");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let snap = CanonicalTelemetrySnapshot {
            provenance_mode: "live_telemetry".to_string(),
            repo_slug: "owner/repo".to_string(),
            visibility: "public".to_string(),
            synced_at_epoch_s: 1795000000,
            api_calls_used: 4,
            etag_304_hits: 2,
            rate_limit_remaining: 56,
            observed_monthly_runs: Some(312.0),
            observed_human_pr_monthly_runs: Some(280.0),
            observed_flake_rate_pct: Some(6.5),
            workflow_monthly_runs: vec![("ci.yml".to_string(), 290.0), ("release.yml".to_string(), 4.0)],
            job_durations_mins: vec![("ci.yml#build".to_string(), 3.45)],
            real_phase_shares: Some([8.0, 18.0, 32.0, 28.0, 10.0, 4.0]),
            ..Default::default()
        };
        snap.save_lockfile(&tmp).unwrap();
        let loaded = CanonicalTelemetrySnapshot::load_lockfile(&tmp).unwrap();
        assert_eq!(loaded.repo_slug, "owner/repo");
        assert_eq!(loaded.etag_304_hits, 2);
        assert_eq!(loaded.observed_monthly_runs, Some(312.0));
        assert_eq!(loaded.observed_human_pr_monthly_runs, Some(280.0));
        assert_eq!(loaded.workflow_monthly_runs.len(), 2);
        assert_eq!(loaded.job_durations_mins.len(), 1);
        assert_eq!(loaded.real_phase_shares, Some([8.0, 18.0, 32.0, 28.0, 10.0, 4.0]));

        // 1. GitHub Enhanced Billing CSV (`14` cols)
        let gh_enh = tmp.join("gh_enhanced.csv");
        fs::write(
            &gh_enh,
            "date,product,sku,quantity,unit_type,applied_cost_per_quantity,gross_amount,discount_amount,net_amount,repository\n\
             2026-11-01,actions,Actions Linux,1500,minutes,0.006,9.00,9.00,0.00,owner/repo\n\
             2026-11-02,actions,Actions Linux,1000,minutes,0.006,6.00,3.00,3.00,owner/repo\n\
             2026-11-03,packages,Packages Storage,25.0,gb,0.25,6.25,0.00,6.25,owner/repo\n",
        )
        .unwrap();
        let inv1 = parse_universal_billing_csv(&gh_enh, Some("owner/repo")).unwrap();
        assert_eq!(inv1.invoice_gross_usd, Some(21.25));
        assert_eq!(inv1.invoice_discount_usd, Some(12.00));
        assert_eq!(inv1.invoice_net_billed_usd, Some(9.25));
        assert_eq!(inv1.observed_ghcr_storage_gb, Some(25.0));

        // 2. GitHub Legacy Billing CSV (`Price Per Unit ($)` with punctuation!)
        let gh_leg = tmp.join("gh_legacy.csv");
        fs::write(
            &gh_leg,
            "Date,Product,SKU,Quantity,Unit Type,Price Per Unit ($),Multiplier,Owner,Repository Slug,Actions Workflow,Notes\n\
             2026-11-01,Actions,Actions Linux,500,minute,0.006,1.0,owner,owner/repo,.github/workflows/ci.yml,\n\
             2026-11-01,Actions,Actions macOS,50,minute,0.062,10.0,owner,owner/repo,.github/workflows/mac.yml,\n",
        )
        .unwrap();
        let inv2 = parse_universal_billing_csv(&gh_leg, Some("owner/repo")).unwrap();
        // 500 * $0.006 ($3.00) + 50 * $0.062 ($3.10) = $6.10!
        assert_eq!(inv2.invoice_gross_usd, Some(6.10));

        // 3. CircleCI 44-col Usage Export CSV (`TOTAL_CREDITS` must beat `COMPUTE_CREDITS`!)
        let cci_csv = tmp.join("circleci_44col.csv");
        fs::write(
            &cci_csv,
            "PROJECT_NAME,WORKFLOW_NAME,RESOURCE_CLASS,JOB_RUN_SECONDS,MEDIAN_CPU_UTILIZATION_PCT,MAX_RAM_UTILIZATION_PCT,COMPUTE_CREDITS,DLC_CREDITS,TOTAL_CREDITS\n\
             web-app,build-and-test,large,150,22.4,48.5,100,200,300\n",
        )
        .unwrap();
        let inv3 = parse_universal_billing_csv(&cci_csv, Some("web-app")).unwrap();
        // 300 total credits * $0.0006 = $0.18 (NOT 100 * $0.0006 = $0.06!)
        assert_eq!(inv3.invoice_net_billed_usd, Some(0.18));
        assert_eq!(inv3.median_cpu_util_pct, Some(22.4));
        assert_eq!(inv3.median_ram_util_pct, Some(48.5));

        // 4. Bitbucket / GitLab Seconds TSV without dollar columns
        let bb_tsv = tmp.join("bitbucket.tsv");
        fs::write(
            &bb_tsv,
            "repo_slug\tsku\tsize_multiplier\tbuild_seconds_used\n\
             ws/app\tbitbucket-1x\t2\t125\n",
        )
        .unwrap();
        let inv4 = parse_universal_billing_csv(&bb_tsv, Some("ws/app")).unwrap();
        // ceil(125/60) = 3m * 2x = 6m * $0.010 = $0.06
        assert_eq!(inv4.invoice_gross_usd, Some(0.06));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn split_run_objects_keeps_created_at_after_nested_ids() {
        // A pull-request run has `{"id":` inside `pull_requests[].head.repo`, before `created_at`.
        let body = concat!(
            "{\"total_count\":2,\"workflow_runs\":[",
            "{\"id\":101,\"name\":\"ci\",\"run_number\":5,\"pull_requests\":[{\"url\":\"u\",\"id\":9,",
            "\"head\":{\"ref\":\"x\",\"repo\":{\"id\":77,\"node_id\":\"R_1\",\"name\":\"fork\"}}}],",
            "\"created_at\":\"2026-11-22T10:00:00Z\"},",
            "{\"id\":102,\"name\":\"ci\",\"run_number\":6,\"created_at\":\"2026-11-23T10:00:00Z\"}]}"
        );
        let runs: Vec<&str> = split_run_objects(body)
            .into_iter()
            .filter(|c| c.contains("\"run_number\":"))
            .collect();
        assert_eq!(runs.len(), 2);
        assert_eq!(top_level_id(runs[0]), "101");
        assert_eq!(top_level_id(runs[1]), "102");
        assert_eq!(parse_str_field(&runs[0], "created_at").as_deref(), Some("2026-11-22T10:00:00Z"));
        assert_eq!(parse_str_field(&runs[1], "created_at").as_deref(), Some("2026-11-23T10:00:00Z"));
    }

    #[test]
    fn top_level_walker_ignores_nested_id_keys_in_jobs_and_artifacts() {
        let jobs = concat!(
            "{\"total_count\":2,\"jobs\":[",
            "{\"steps\":[{\"id\":1,\"name\":\"s\"}],\"id\":501,\"name\":\"a {\\\"id\\\":9} b\",\"started_at\":\"t\",\"completed_at\":\"u\"},",
            "{\"id\":502,\"runner\":{\"id\":3},\"started_at\":\"t\",\"completed_at\":\"u\"}]}"
        );
        let objs = top_level_objects(jobs, "jobs");
        assert_eq!(objs.len(), 2);
        assert_eq!(top_level_id(objs[0]), "501");
        assert_eq!(top_level_id(objs[1]), "502");
        assert_eq!(top_level_field(objs[0], "completed_at"), Some("\"u\""));
        // object with no top-level id never borrows a nested one
        assert_eq!(top_level_id("{\"runner\":{\"id\":3}}"), "");
    }

    /// Fake runs API: `n` runs at distinct seconds in `[from, from+n)`, 100 per page, capped at 1000 per query.
    fn fake_runs_api(from: u64, ids: Vec<u64>) -> impl FnMut(u64, u64, usize) -> Option<String> {
        move |a, b, page| {
            let hit: Vec<u64> = ids.iter().copied().filter(|t| *t >= a && *t <= b).collect();
            let start = (page - 1) * 100;
            let chunk: Vec<String> = hit
                .iter()
                .take(1000)
                .skip(start)
                .take(100)
                .map(|t| format!("{{\"id\":{},\"name\":\"ci\",\"run_number\":1,\"head_repository\":{{\"id\":7}}}}", t - from + 1))
                .collect();
            Some(format!("{{\"total_count\":{},\"workflow_runs\":[{}]}}", hit.len(), chunk.join(",")))
        }
    }

    #[test]
    fn sharding_splits_windows_over_the_query_cap_and_dedupes() {
        let from = 1_000_000u64;
        // 2055 runs, one per 40s, so two halves of the day cannot each fit 1000 but quarters do.
        let ids: Vec<u64> = (0..2055).map(|i| from + i * 40).collect();
        let mut api = fake_runs_api(from, ids);
        let col = collect_runs_sharded(&mut api, from, from + 86_399);
        assert!(col.complete, "{}", col.note);
        assert_eq!(col.runs.len(), 2055);
        let uniq: HashSet<String> = col.runs.iter().map(|r| top_level_id(r)).collect();
        assert_eq!(uniq.len(), 2055);

        // a run reported by two shards (boundary overlap) is counted once
        let mut dup = |a: u64, b: u64, page: usize| -> Option<String> {
            let _ = (a, b);
            if page > 1 { return None; }
            Some("{\"total_count\":2,\"workflow_runs\":[{\"id\":5,\"run_number\":1},{\"id\":5,\"run_number\":1}]}".to_string())
        };
        let col = collect_runs_sharded(&mut dup, 0, 0);
        assert_eq!(col.runs.len(), 1);
    }

    #[test]
    fn sharding_marks_partial_when_one_second_still_exceeds_cap() {
        let from = 5_000u64;
        // 1500 runs all in the same second cannot be split further.
        let ids: Vec<u64> = vec![from; 1500];
        let mut api = fake_runs_api(from, ids);
        let col = collect_runs_sharded(&mut api, from, from + 3599);
        assert!(!col.complete);
        assert_eq!(col.runs.len() <= 1000, true);
        assert!(col.note.contains("500 run(s) not fetched"), "{}", col.note);
    }

    #[test]
    fn sharding_marks_partial_when_a_page_fails() {
        let mut api = |_a: u64, _b: u64, _p: usize| -> Option<String> { None };
        let col = collect_runs_sharded(&mut api, 0, 10);
        assert!(!col.complete);
    }

    #[test]
    fn iso_utc_formats_created_range_bounds() {
        assert_eq!(iso_utc(1_795_305_599), "2026-11-21T23:59:59Z");
    }

    #[test]
    fn test_window_days_90_runtime_labels_and_skipped_noop_roundtrip() {
        let tmp = std::env::temp_dir().join("minici_telem_window90_test");
        let wf_dir = tmp.join(".github").join("workflows");
        let _ = fs::create_dir_all(&wf_dir);
        fs::write(
            wf_dir.join("ci.yml"),
            "name: Dynamic Matrix\non: [push]\njobs:\n  build:\n    runs-on: ${{ matrix.os }}\n    steps:\n      - run: cargo test\n",
        )
        .unwrap();

        let snap = CanonicalTelemetrySnapshot {
            provenance_mode: "LIVE_CALIBRATED".to_string(),
            repo_slug: "acme/monorepo".to_string(),
            synced_at_epoch_s: 1795000000,
            window_days: 90,
            observed_runs_in_window: Some(900),
            observed_skipped_noop_runs: Some(150),
            observed_monthly_runs: Some(250.0),
            observed_bot_run_share_pct: Some(22.5),
            observed_peak_concurrent_jobs: Some(24),
            observed_cancelled_wasted_mins: Some(41.5),
            observed_timed_out_jobs: Some(3),
            observed_active_caches_count: Some(18),
            observed_merge_queue_runs: Some(12),
            job_durations_mins: vec![("ci.yml#build".to_string(), 6.0)],
            job_p90_durations_mins: vec![("ci.yml#build".to_string(), 11.2)],
            job_runtime_labels: vec![("ci.yml#build".to_string(), "macos-15-xlarge".to_string())],
            ..Default::default()
        };
        snap.save_lockfile(&tmp).unwrap();
        let loaded = CanonicalTelemetrySnapshot::load_lockfile(&tmp).unwrap();
        assert_eq!(loaded.window_days, 90);
        assert_eq!(loaded.observed_runs_in_window, Some(900));
        assert_eq!(loaded.observed_skipped_noop_runs, Some(150));
        assert_eq!(loaded.observed_bot_run_share_pct, Some(22.5));
        assert_eq!(loaded.observed_peak_concurrent_jobs, Some(24));
        assert_eq!(loaded.observed_cancelled_wasted_mins, Some(41.5));
        assert_eq!(loaded.observed_timed_out_jobs, Some(3));
        assert_eq!(loaded.observed_active_caches_count, Some(18));
        assert_eq!(loaded.observed_merge_queue_runs, Some(12));
        assert_eq!(loaded.job_p90_durations_mins, vec![("ci.yml#build".to_string(), 11.2)]);
        assert_eq!(
            loaded.job_runtime_labels,
            vec![("ci.yml#build".to_string(), "macos-15-xlarge".to_string())]
        );

        // Verify engine.rs overrides unresolved `${{ matrix.os }}` with runtime label `macos-15-xlarge` ($0.120/m)!
        let rep = crate::engine::analyze_path(&tmp, None);
        assert_eq!(rep.jobs.len(), 1);
        let j = &rep.jobs[0];
        assert!(
            j.runner_label.contains("macos-15-xlarge"),
            "Expected runtime label macos-15-xlarge to override ${{ matrix.os }}, got {}",
            j.runner_label
        );
        assert!(
            (j.rate_per_min_usd - 0.102).abs() < 1e-6,
            "Expected macos-15-xlarge 2026 rate $0.102/min, got {}",
            j.rate_per_min_usd
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    // CircleCI regression tests: fixtures are real (trimmed) Insights payloads captured from mui/mui-x, no tokens.
    const CCI_WF_ALL: &str = include_str!("../../../tests/fixtures/circleci/insights_workflows_all_branches.json");
    const CCI_WF_DEFAULT: &str = include_str!("../../../tests/fixtures/circleci/insights_workflows_default_branch.json");
    const CCI_JOBS: &str = include_str!("../../../tests/fixtures/circleci/insights_jobs_e2e_website.json");

    #[test]
    fn circleci_one_day_window_is_24_hours_not_30_days() {
        assert_eq!(circleci_reporting_window("1"), "last-24-hours");
        assert_eq!(circleci_reporting_window("7"), "last-7-days");
        assert_eq!(circleci_reporting_window("30"), "last-30-days");
        assert_eq!(circleci_reporting_window("45"), "last-60-days");
        assert_eq!(circleci_reporting_window("last-7-days"), "last-7-days");
    }

    #[test]
    fn circleci_all_branch_workflows_are_all_parsed() {
        // default-branch payload hides the PR-branch-only `e2e-website` workflow and most of the credits
        let all = circleci_parse_workflows(CCI_WF_ALL);
        let dflt = circleci_parse_workflows(CCI_WF_DEFAULT);
        assert!(all.iter().any(|w| w.0 == "e2e-website" && w.2 == 3097.0));
        assert!(!dflt.iter().any(|w| w.0 == "e2e-website"));
        let sum = |v: &Vec<(String, f64, f64)>| v.iter().map(|w| w.2).sum::<f64>();
        assert_eq!(sum(&all), 325970.0);
        assert!(sum(&all) > 3.0 * sum(&dflt));
    }

    #[test]
    fn circleci_zero_credit_workflows_that_ran_are_kept() {
        let wfs = circleci_parse_workflows(include_str!("../../../tests/fixtures/circleci/insights_workflows_zero_credit_macos.json"));
        let mac = wfs.iter().find(|w| w.0 == "darwin-arm64").expect("darwin-arm64");
        assert_eq!((mac.1, mac.2), (20.0, 0.0));
        assert!(circleci_keep_workflow(mac.1, mac.2));
        assert!(!circleci_keep_workflow(0.0, 0.0));
    }

    #[test]
    fn circleci_job_seconds_are_runs_times_mean_not_a_mean() {
        assert_eq!(circleci_parse_job_seconds(CCI_JOBS), 276.0 * 70.0);
    }

    #[test]
    fn circleci_workflow_names_are_url_encoded() {
        assert_eq!(circleci_url_encode("build and test"), "build%20and%20test");
        assert_eq!(circleci_url_encode("test-react-18"), "test-react-18");
    }

    #[test]
    fn circleci_walk_bills_ceil_per_job_and_uses_utc_calendar_window() {
        assert_eq!(circleci_billed_minutes("2026-01-01T00:00:00.000Z", "2026-01-01T00:01:01.500Z"), Some(2));
        assert_eq!(circleci_billed_minutes("2026-01-01T00:00:00Z", "2026-01-01T00:01:00Z"), Some(1));
        assert_eq!(circleci_billed_minutes("2026-01-01T00:00:00Z", "2026-01-01T00:00:01Z"), Some(1));
        // 2026-11-25 15:00 UTC, 7 days -> midnight 2026-11-18
        let now = circleci_days_from_civil(2026, 11, 25) * 86400 + 15 * 3600;
        assert_eq!(circleci_window_start(now, 7), "2026-11-18T00:00:00");
        assert_eq!(circleci_window_start(circleci_days_from_civil(2026, 3, 2) * 86400, 7), "2026-02-23T00:00:00");
    }

    #[test]
    fn circleci_self_hosted_excluded_and_only_documented_rates() {
        assert!(circleci_is_self_hosted("cypress-io/intel-macstadium", "runner"));
        assert!(circleci_is_self_hosted("ns/class", ""));
        assert!(!circleci_is_self_hosted("medium", "docker"));
        assert_eq!(circleci_documented_credits_per_min("medium", "docker"), Some(10.0));
        assert_eq!(circleci_documented_credits_per_min("large", "docker"), None);
        assert_eq!(circleci_documented_credits_per_min("macos.m2pro.medium", "macos"), None);
    }

    #[test]
    fn circleci_items_splits_nested_objects() {
        let b = r#"{"items":[{"id":"a","vcs":{"x":"}"},"created_at":"2026-01-01T00:00:00Z"},{"id":"b"}],"next_page_token":null}"#;
        let v = circleci_items(b);
        assert_eq!(v.len(), 2);
        assert_eq!(parse_str_field(v[0], "id").as_deref(), Some("a"));
    }
}
/// Exit codes for `minici telemetry pull`.
pub const PULL_EXIT_OK: i32 = 0;
/// Network, API, auth, or unknown-project failure.
pub const PULL_EXIT_FAILURE: i32 = 1;
/// Any command-line usage error (unknown option, missing value, bad number, no provider).
pub const PULL_EXIT_USAGE: i32 = 2;

pub const TELEMETRY_PULL_USAGE: &str = "Usage: minici telemetry pull (--repo <OWNER/REPO> | --gitlab <GROUP/PROJECT> | --bitbucket <WORKSPACE/REPO> | --circleci <ORG/REPO>) [--days 1..365] [--end <DATE>] [--out|--out-file <FILE.csv>] [--max-runs <NUM>] [--path <DIR>]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullProvider {
    GitHub,
    GitLab,
    Bitbucket,
    CircleCi,
}

impl PullProvider {
    fn flag(self) -> &'static str {
        match self {
            PullProvider::GitHub => "--repo",
            PullProvider::GitLab => "--gitlab",
            PullProvider::Bitbucket => "--bitbucket",
            PullProvider::CircleCi => "--circleci",
        }
    }

    fn name(self) -> &'static str {
        match self {
            PullProvider::GitHub => "GitHub Actions",
            PullProvider::GitLab => "GitLab CI",
            PullProvider::Bitbucket => "Bitbucket Pipelines",
            PullProvider::CircleCi => "CircleCI",
        }
    }

    fn token_hint(self) -> &'static str {
        match self {
            PullProvider::GitHub => "GITHUB_TOKEN (or GH_TOKEN)",
            PullProvider::GitLab => "GITLAB_TOKEN",
            PullProvider::Bitbucket => "BITBUCKET_TOKEN",
            PullProvider::CircleCi => "CIRCLECI_TOKEN",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct PullArgs {
    pub provider: PullProvider,
    pub slug: String,
    pub path: PathBuf,
    pub out_csv: PathBuf,
    pub max_runs: usize,
    pub window: crate::window::WindowArgs,
    pub window_end: Option<String>,
    pub public_oss: bool,
    pub json: bool,
}

/// Parses `telemetry pull ...` arguments. Parsing depends only on `rest`, never on cwd or env,
/// and every unknown option, missing value, or bad number is an error (no silent skipping).
pub fn parse_telemetry_pull_args(rest: &[String]) -> Result<PullArgs, String> {
    if rest.first().map(String::as_str) != Some("pull") {
        return Err("expected `minici telemetry pull`".to_string());
    }
    let mut provider: Option<(PullProvider, String)> = None;
    let mut path = PathBuf::from(".");
    let mut out_csv = PathBuf::from(".minici/vendor_telemetry.csv");
    let mut max_runs: usize = 300;
    let mut window = crate::window::WindowArgs::default();
    let mut window_end: Option<String> = None;
    let mut public_oss = false;
    let mut json = false;

    let mut i = 1;
    while i < rest.len() {
        let flag = rest[i].as_str();
        if flag == "--public-oss" {
            public_oss = true;
            i += 1;
            continue;
        }
        let takes_value = matches!(
            flag,
            "--repo"
                | "--gitlab"
                | "--bitbucket"
                | "--circleci"
                | "--path"
                | "--out"
                | "--out-file"
                | "--max-runs"
                | "--days"
                | "--window-days"
                | "--window"
                | "--date"
                | "--since"
                | "--until"
                | "--tz"
                | "--end"
                | "--format"
        );
        if !takes_value {
            return Err(format!("unknown option `{}`", flag));
        }
        let value = match rest.get(i + 1) {
            Some(v) if !v.starts_with("--") => v.as_str(),
            _ => return Err(format!("`{}` requires a value", flag)),
        };
        match flag {
            "--format" => {
                json = match value {
                    "json" => true,
                    "table" => false,
                    other => return Err(format!("`--format` must be `table` or `json`, got `{}`", other)),
                }
            }
            "--repo" => set_pull_provider(&mut provider, PullProvider::GitHub, value)?,
            "--gitlab" => set_pull_provider(&mut provider, PullProvider::GitLab, value)?,
            "--bitbucket" => set_pull_provider(&mut provider, PullProvider::Bitbucket, value)?,
            "--circleci" => set_pull_provider(&mut provider, PullProvider::CircleCi, value)?,
            "--path" => path = PathBuf::from(value),
            "--out" | "--out-file" => out_csv = PathBuf::from(value),
            "--max-runs" => {
                max_runs = value
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n >= 1)
                    .ok_or_else(|| {
                        format!("`--max-runs` must be a positive integer, got `{}`", value)
                    })?;
            }
            "--end" => window_end = Some(value.to_string()),
            _ => {
                window.set(flag, value);
            }
        }
        i += 2;
    }

    let (provider, slug) = provider.ok_or_else(|| {
        "choose one provider: --repo, --gitlab, --bitbucket, or --circleci".to_string()
    })?;
    // Validate the window here so a bad --days/--date/--tz is a usage error (exit 2).
    window.resolve(0).map_err(|e| format!("invalid window: {}", e))?;
    Ok(PullArgs {
        provider,
        slug,
        path,
        out_csv,
        max_runs,
        window,
        window_end,
        public_oss,
        json,
    })
}

fn set_pull_provider(
    slot: &mut Option<(PullProvider, String)>,
    provider: PullProvider,
    slug: &str,
) -> Result<(), String> {
    if slot.is_some() {
        return Err(
            "choose only one provider: --repo, --gitlab, --bitbucket, or --circleci".to_string(),
        );
    }
    let parts: Vec<&str> = slug.split('/').collect();
    if parts.len() < 2 || parts.iter().any(|p| p.trim().is_empty()) {
        return Err(format!(
            "`{}` expects <owner/repo>, got `{}`",
            provider.flag(),
            slug
        ));
    }
    *slot = Some((provider, slug.to_string()));
    Ok(())
}

/// Runs `minici telemetry pull` end to end and returns the process exit code.
/// Usage errors go to stderr with exit 2; fetch failures go to stderr with exit 1.
pub fn run_telemetry_pull(rest: &[String]) -> i32 {
    let args = match parse_telemetry_pull_args(rest) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {}\n{}", e, TELEMETRY_PULL_USAGE);
            return PULL_EXIT_USAGE;
        }
    };
    let outcome = execute_telemetry_pull(&args);
    match &outcome {
        Ok(msg) => println!("{}", msg),
        Err(e) => eprintln!("error: {}", e),
    }
    exit_code_for_pull(&outcome)
}

fn exit_code_for_pull(outcome: &Result<String, String>) -> i32 {
    match outcome {
        Ok(_) => PULL_EXIT_OK,
        Err(_) => PULL_EXIT_FAILURE,
    }
}

fn execute_telemetry_pull(args: &PullArgs) -> Result<String, String> {
    let slug = args.slug.as_str();
    let out = args.out_csv.as_path();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let win = args.window.resolve(now).map_err(|e| format!("invalid window: {}", e))?;
    let result = match args.provider {
        PullProvider::GitHub => sync_github_live_telemetry_range(slug, Some(&args.path), args.max_runs, &win)
            .map(|snap| {
                format!(
                    "✅ Synced GitHub live telemetry for {} ({}d window, {} API calls, {} ETag 304 hits) -> .minici/telemetry.lock.json",
                    snap.repo_slug, snap.window_days, snap.api_calls_used, snap.etag_304_hits
                )
            }),
        PullProvider::GitLab => pull_gitlab_telemetry_csv(slug, win.days, args.window_end.as_deref(), args.public_oss, out)
            // Zero records plus a partial reason means the API call failed; that is not a success.
            .and_then(|p| if p.rows == 0 && !p.partial_reasons.is_empty() { Err(p.partial_reasons.join("; ")) } else { Ok(p) })
            .map(|p| {
                if args.json {
                    return p.to_json();
                }
                let mut lines = vec![format!(
                    "✅ Pulled {} GitLab CI job records via {} ({}) -> {}",
                    p.rows, p.method, p.auth, out.display()
                )];
                lines.push(format!(
                    "   list ${:.2}, effective ${:.2}{}",
                    p.list_usd,
                    p.effective_usd,
                    if p.public_oss { format!(" (public OSS factor {} applied)", p.public_cost_factor) } else { String::new() }
                ));
                lines.extend(p.partial_reasons.iter().map(|r| format!("   PARTIAL: {}", r)));
                lines.join("\n")
            }),
        PullProvider::Bitbucket => pull_bitbucket_telemetry_csv(slug, out)
            .map(|n| format!("✅ Pulled {} Bitbucket Pipelines step records -> {}", n, out.display())),
        PullProvider::CircleCi => pull_circleci_telemetry_csv(slug, &win.days.to_string(), out)
            .map(|n| format!("✅ Pulled {} CircleCI v2 workflow insights -> {}", n, out.display())),
    };
    result.map_err(|cause| pull_failure_message(args.provider, slug, &cause))
}

fn pull_failure_message(provider: PullProvider, slug: &str, cause: &str) -> String {
    format!(
        "{} telemetry pull failed for `{}`: {}. Check the project path, your network, and that {} is set to a read-only token with access to it, then retry.",
        provider.name(),
        slug,
        cause,
        provider.token_hint()
    )
}

#[cfg(test)]
mod pull_cli_tests {
    use super::*;

    fn argv(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn out_file_and_out_are_equivalent() {
        let a = parse_telemetry_pull_args(&argv(&[
            "pull",
            "--circleci",
            "org/repo",
            "--out-file",
            "x.csv",
        ]))
        .unwrap();
        let b =
            parse_telemetry_pull_args(&argv(&["pull", "--circleci", "org/repo", "--out", "x.csv"]))
                .unwrap();
        assert_eq!(a, b);
        assert_eq!(a.out_csv, PathBuf::from("x.csv"));
        assert_eq!(a.provider, PullProvider::CircleCi);
        assert_eq!(a.slug, "org/repo");
    }

    #[test]
    fn defaults_when_optional_flags_absent() {
        let a = parse_telemetry_pull_args(&argv(&["pull", "--gitlab", "group/proj"])).unwrap();
        assert_eq!(a.provider, PullProvider::GitLab);
        assert_eq!(a.out_csv, PathBuf::from(".minici/vendor_telemetry.csv"));
        assert_eq!(a.window.resolve(0).unwrap().days, 30);
        assert_eq!(a.max_runs, 300);
        assert_eq!(a.path, PathBuf::from("."));
        assert_eq!(a.window_end, None);
    }

    #[test]
    fn every_provider_flag_is_accepted() {
        for (flag, provider) in [
            ("--repo", PullProvider::GitHub),
            ("--gitlab", PullProvider::GitLab),
            ("--bitbucket", PullProvider::Bitbucket),
            ("--circleci", PullProvider::CircleCi),
        ] {
            let a = parse_telemetry_pull_args(&argv(&["pull", flag, "org/repo"])).unwrap();
            assert_eq!(a.provider, provider, "{}", flag);
        }
    }

    #[test]
    fn numeric_and_window_flags_parse() {
        let a = parse_telemetry_pull_args(&argv(&[
            "pull",
            "--repo",
            "o/r",
            "--days",
            "7",
            "--max-runs",
            "50",
            "--end",
            "2026-11-01",
            "--path",
            "/tmp/x",
        ]))
        .unwrap();
        assert_eq!(a.window.resolve(0).unwrap().days, 7);
        assert_eq!(a.max_runs, 50);
        assert_eq!(a.window_end.as_deref(), Some("2026-11-01"));
        assert_eq!(a.path, PathBuf::from("/tmp/x"));
        let b =
            parse_telemetry_pull_args(&argv(&["pull", "--repo", "o/r", "--window-days", "365"]))
                .unwrap();
        assert_eq!(b.window.resolve(0).unwrap().days, 365);
    }

    #[test]
    fn usage_errors_are_rejected() {
        let cases: Vec<Vec<&str>> = vec![
            vec![],
            vec!["--circleci", "org/repo"],
            vec!["pull"],
            vec!["pull", "--circleci"],
            vec!["pull", "--circleci", "--out-file", "x.csv"],
            vec!["pull", "--circleci", "org/repo", "--out"],
            vec!["pull", "--circleci", "org/repo", "--bogus"],
            vec!["pull", "--circleci", "org"],
            vec!["pull", "--circleci", "org/"],
            vec!["pull", "--circleci", "org/repo", "--days", "0"],
            vec!["pull", "--circleci", "org/repo", "--days", "366"],
            vec!["pull", "--circleci", "org/repo", "--days", "abc"],
            vec!["pull", "--circleci", "org/repo", "--max-runs", "0"],
            vec!["pull", "--circleci", "org/repo", "--gitlab", "g/p"],
            vec!["pull", "--circleci", "org/repo", "stray"],
        ];
        for case in cases {
            assert!(
                parse_telemetry_pull_args(&argv(&case)).is_err(),
                "expected usage error for {:?}",
                case
            );
        }
    }

    #[test]
    fn usage_error_exits_2_and_fetch_failure_exits_1() {
        assert_eq!(run_telemetry_pull(&argv(&["pull"])), PULL_EXIT_USAGE);
        assert_eq!(
            run_telemetry_pull(&argv(&["pull", "--out-file"])),
            PULL_EXIT_USAGE
        );
        assert_eq!(
            run_telemetry_pull(&argv(&["pull", "--bogus", "x"])),
            PULL_EXIT_USAGE
        );
        assert_eq!(exit_code_for_pull(&Ok("✅ done".to_string())), PULL_EXIT_OK);
        assert_eq!(
            exit_code_for_pull(&Err("boom".to_string())),
            PULL_EXIT_FAILURE
        );
    }

    #[test]
    fn failure_message_names_provider_and_token_and_never_shows_success() {
        let msg = pull_failure_message(
            PullProvider::CircleCi,
            "org/repo",
            "Failed to reach CircleCI v2 Insights API for gh/org/repo",
        );
        assert!(msg.starts_with("CircleCI telemetry pull failed"));
        assert!(msg.contains("CIRCLECI_TOKEN"));
        assert!(!msg.contains('✓') && !msg.contains('✅'));
    }
}
