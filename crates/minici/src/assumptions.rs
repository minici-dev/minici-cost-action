//! Single mechanism for every tunable cost assumption (see `docs/ASSUMPTIONS.md`).
//!
//! Precedence, highest first:
//! 1. `--assume key=value` (repeatable), legacy `--prs-per-week` / `--pushes-per-pr` / `--dev-hourly-rate`,
//!    or the MCP `assumptions` object of the current request
//! 2. `MINICI_ASSUME_<KEY>` environment variable
//! 3. `minici-usage.yml` in the analysed repo (`key: value` lines)
//! 4. Built-in default from [`SPECS`]

use crate::catalog::ARTIFACT_STORAGE_VENDOR_USD_PER_GB_MO;
use std::sync::{Mutex, MutexGuard};

pub struct Spec {
    pub key: &'static str,
    pub default: f64,
    pub unit: &'static str,
    pub source: &'static str,
}

pub const SPECS: &[Spec] = &[
    Spec { key: "prs_per_week", default: 25.0, unit: "PRs/week", source: "engine.rs UsageConfig::default" },
    Spec { key: "pushes_per_pr", default: 4.0, unit: "pushes/PR", source: "engine.rs UsageConfig::default" },
    Spec { key: "dev_hourly_rate_usd", default: 65.0, unit: "USD/hour", source: "engine.rs UsageConfig::default" },
    Spec { key: "artifact_gb_per_run", default: 0.25, unit: "GB/run", source: "engine.rs UsageConfig::default" },
    Spec { key: "artifact_retention_days", default: 30.0, unit: "days", source: "engine.rs UsageConfig::default" },
    Spec { key: "weeks_per_month", default: 4.33, unit: "weeks/month", source: "engine.rs pr_monthly_runs" },
    Spec { key: "hours_per_month", default: 730.0, unit: "hours/month", source: "catalog.rs AWS on-demand monthly cost" },
    Spec { key: "days_per_month", default: 30.0, unit: "days/month", source: "engine.rs cron and retention extrapolation" },
    Spec { key: "fleet_hours_per_month", default: 720.0, unit: "hours/month", source: "engine.rs self-hosted fleet sizing" },
    Spec { key: "storage_hours_per_month", default: 744.0, unit: "hours/month", source: "telemetry.rs GB-hours to GB" },
    Spec { key: "cron_unparsed_runs_per_month", default: 30.0, unit: "runs/month", source: "engine.rs cron fallback" },
    Spec { key: "analysis_window_days", default: 30.0, unit: "days", source: "main.rs / telemetry.rs live window" },
    Spec { key: "artifact_storage_s3_usd_per_gb_mo", default: 0.023, unit: "USD/GB-month", source: "catalog.rs ARTIFACT_STORAGE_S3_USD_PER_GB_MO" },
    Spec { key: "artifact_storage_s3_ia_usd_per_gb_mo", default: 0.018, unit: "USD/GB-month", source: "catalog.rs ARTIFACT_STORAGE_S3_INTELLIGENT_USD_PER_GB_MO" },
    Spec { key: "aws_internet_egress_usd_per_gb", default: 0.090, unit: "USD/GB", source: "catalog.rs AWS_INTERNET_EGRESS_USD_PER_GB" },
    Spec { key: "aws_cross_az_usd_per_gb", default: 0.010, unit: "USD/GB", source: "catalog.rs AWS_CROSS_AZ_USD_PER_GB" },
    Spec { key: "aws_cross_region_usd_per_gb", default: 0.020, unit: "USD/GB", source: "catalog.rs AWS_CROSS_REGION_USD_PER_GB" },
    Spec { key: "aws_vpc_endpoint_usd_per_gb", default: 0.010, unit: "USD/GB", source: "catalog.rs AWS_VPC_ENDPOINT_USD_PER_GB" },
    Spec { key: "self_hosted_vps_base_monthly_usd", default: 30.0, unit: "USD/month", source: "catalog.rs SELF_HOSTED_VPS_BASE_MONTHLY_USD" },
    Spec { key: "self_hosted_breakeven_mins", default: 5000.0, unit: "minutes/month", source: "catalog.rs SELF_HOSTED_BREAKEVEN_MINS_PER_MONTH" },
    Spec { key: "self_hosted_spot_breakeven_mins", default: 22000.0, unit: "minutes/month", source: "catalog.rs SELF_HOSTED_C5_4XLARGE_SPOT_BREAKEVEN_MINS" },
    Spec { key: "dev_mins_per_dev_month", default: 1600.0, unit: "billed min/dev/month", source: "engine.rs dev count from minutes" },
    Spec { key: "mac_mins_per_lane_month", default: 8500.0, unit: "minutes/month", source: "engine.rs macOS lane sizing" },
    Spec { key: "paid_mins_per_lane_month", default: 7500.0, unit: "minutes/month", source: "engine.rs paid lane sizing" },
    Spec { key: "mac_mins_per_mini_month", default: 9000.0, unit: "minutes/month", source: "engine.rs Mac mini sizing" },
    Spec { key: "mac_lane_usd", default: 28.0, unit: "USD/lane", source: "engine.rs macOS lane price" },
    Spec { key: "runner_vcpu_usd_per_min", default: 0.0020, unit: "USD/vCPU-min", source: "catalog.rs third-party runner rate" },
    Spec { key: "runner_arm_vcpu_usd_per_min", default: 0.0015, unit: "USD/vCPU-min", source: "catalog.rs third-party Arm runner rate" },
    Spec { key: "free_tier_mins_scale", default: 1.0, unit: "x", source: "catalog.rs free_tier_mins_per_month / paid_team_included_mins" },
    Spec { key: "vendor_rate_scale", default: 1.0, unit: "x", source: "catalog.rs resolve_runner_sku per-minute SKU rates" },
    Spec { key: "gitlab.public_project_cost_factor", default: 0.5, unit: "x", source: "docs.gitlab.com/ci/pipelines/compute_minutes public projects in the GitLab for Open Source program" },
    Spec {
        key: "artifact_storage_usd_per_gb_mo",
        default: ARTIFACT_STORAGE_VENDOR_USD_PER_GB_MO,
        unit: "USD/GB-month",
        source: "catalog.rs ARTIFACT_STORAGE_VENDOR_USD_PER_GB_MO",
    },
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Origin {
    Default,
    Flag,
    Env,
    File,
}

impl Origin {
    fn tag(self) -> &'static str {
        match self {
            Origin::Default => "default",
            Origin::Flag => "flag",
            Origin::Env => "env",
            Origin::File => "file",
        }
    }
}

type Layer = Vec<(String, f64)>;

// Later entries win, so a scoped push can be undone by truncating.
static FLAGS: Mutex<Layer> = Mutex::new(Vec::new());
static FILE: Mutex<Layer> = Mutex::new(Vec::new());

fn lock(m: &'static Mutex<Layer>) -> MutexGuard<'static, Layer> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn spec(key: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.key == key)
}

fn find(layer: &[(String, f64)], key: &str) -> Option<f64> {
    layer.iter().rev().find(|(k, _)| k == key).map(|(_, v)| *v)
}

/// Parses a finite, non-negative number; anything else is rejected.
pub fn parse_value(raw: &str) -> Option<f64> {
    raw.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

fn env_value(key: &str) -> Option<f64> {
    std::env::var(format!("MINICI_ASSUME_{}", key.to_ascii_uppercase()))
        .ok()
        .and_then(|raw| parse_value(&raw))
}

/// Pure precedence rule, so tests can supply every layer explicitly.
fn resolve_with(key: &str, flags: &[(String, f64)], env: Option<f64>, file: &[(String, f64)]) -> (f64, Origin) {
    if let Some(v) = find(flags, key) {
        return (v, Origin::Flag);
    }
    if let Some(v) = env {
        return (v, Origin::Env);
    }
    if let Some(v) = find(file, key) {
        return (v, Origin::File);
    }
    (spec(key).map_or(0.0, |s| s.default), Origin::Default)
}

fn resolve_now(key: &str) -> (f64, Origin) {
    let (flags, file) = (lock(&FLAGS).clone(), lock(&FILE).clone());
    resolve_with(key, &flags, env_value(key), &file)
}

/// Effective value of an assumption.
pub fn get(key: &str) -> f64 {
    resolve_now(key).0
}

/// True when the key was set by a flag, MCP request, or env var (beats the repo file).
pub fn is_explicit(key: &str) -> bool {
    find(&lock(&FLAGS), key).is_some() || env_value(key).is_some()
}

/// Applies one `key=value` from `--assume`.
pub fn set_flag(pair: &str) -> Result<(), String> {
    let (k, v) = pair
        .split_once('=')
        .ok_or_else(|| format!("expected key=value, got '{}'", pair))?;
    let key = k.trim();
    if spec(key).is_none() {
        return Err(format!("unknown assumption '{}' (see list_assumptions)", key));
    }
    let val = parse_value(v).ok_or_else(|| format!("'{}' must be a finite number >= 0", v.trim()))?;
    lock(&FLAGS).push((key.to_string(), val));
    Ok(())
}

/// Replaces the repo-file layer (`minici-usage.yml`) for the analysis that follows.
pub fn set_file_layer(layer: Layer) {
    *lock(&FILE) = layer;
}

/// Parses `key: value` lines (the `minici-usage.yml` format), keeping only known numeric keys.
pub fn parse_file(raw: &str) -> Layer {
    raw.lines()
        .filter_map(|line| {
            let t = line.split('#').next()?.trim();
            let (k, v) = t.split_once(':')?;
            let key = k.trim();
            spec(key)?;
            let val = parse_value(v.trim().trim_matches(['"', '\'']))?;
            Some((key.to_string(), val))
        })
        .collect()
}

/// Flat `"key": value` pairs of one JSON object field. Values come back as raw text.
fn json_object_pairs(json: &str, field: &str) -> Vec<(String, String)> {
    let Some(start) = json.find(&format!("\"{}\"", field)) else {
        return Vec::new();
    };
    let rest = &json[start..];
    let (Some(open), Some(close)) = (rest.find('{'), rest.find('}')) else {
        return Vec::new();
    };
    if close < open {
        return Vec::new();
    }
    rest[open + 1..close]
        .split(',')
        .filter_map(|pair| {
            let (k, v) = pair.split_once(':')?;
            Some((k.trim().trim_matches('"').to_string(), v.trim().trim_matches('"').to_string()))
        })
        .collect()
}

/// Holds the `assumptions` object of one MCP request; dropping it restores the previous overrides.
/// Scopes must not overlap (MCP serves requests sequentially), because drop truncates to its depth.
pub struct RequestScope(usize);

impl RequestScope {
    pub fn enter(request_json: &str) -> Self {
        let mut flags = lock(&FLAGS);
        let depth = flags.len();
        for (k, v) in json_object_pairs(request_json, "assumptions") {
            if let (Some(_), Some(val)) = (spec(&k), parse_value(&v)) {
                flags.push((k, val));
            }
        }
        RequestScope(depth)
    }
}

impl Drop for RequestScope {
    fn drop(&mut self) {
        lock(&FLAGS).truncate(self.0);
    }
}

/// One compact line listing only assumptions that differ from their defaults.
pub fn footer() -> String {
    let used: Vec<String> = SPECS
        .iter()
        .filter_map(|s| {
            let (v, origin) = resolve_now(s.key);
            (v != s.default).then(|| format!("{}={} ({})", s.key, v, origin.tag()))
        })
        .collect();
    if used.is_empty() {
        "Assumptions used: defaults".to_string()
    } else {
        format!("Assumptions used: {}", used.join(", "))
    }
}

/// JSON for MCP `list_assumptions`: every key with its effective value and where it came from.
pub fn list_json() -> String {
    let items: Vec<String> = SPECS
        .iter()
        .map(|s| {
            let (v, origin) = resolve_now(s.key);
            format!(
                "{{\"key\":\"{}\",\"value\":{},\"default\":{},\"unit\":\"{}\",\"source\":\"{}\",\"origin\":\"{}\"}}",
                s.key,
                v,
                s.default,
                s.unit,
                s.source,
                origin.tag()
            )
        })
        .collect();
    format!("{{\"assumptions\":[{}]}}", items.join(","))
}

// Serialises tests that hold a `RequestScope` or read assumption-scaled rates, since the overrides are process-global.
#[cfg(test)]
pub(crate) static SCOPE_TESTS: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    fn kv(k: &str, v: f64) -> (String, f64) {
        (k.to_string(), v)
    }

    #[test]
    fn precedence_is_flag_env_file_default() {
        let file = [kv("prs_per_week", 10.0)];
        let flags = [kv("prs_per_week", 3.0)];
        assert_eq!(resolve_with("prs_per_week", &flags, Some(7.0), &file), (3.0, Origin::Flag));
        assert_eq!(resolve_with("prs_per_week", &[], Some(7.0), &file), (7.0, Origin::Env));
        assert_eq!(resolve_with("prs_per_week", &[], None, &file), (10.0, Origin::File));
        assert_eq!(resolve_with("prs_per_week", &[], None, &[]), (25.0, Origin::Default));
    }

    #[test]
    fn later_flag_wins_for_same_key() {
        let flags = [kv("pushes_per_pr", 2.0), kv("pushes_per_pr", 6.0)];
        assert_eq!(resolve_with("pushes_per_pr", &flags, None, &[]), (6.0, Origin::Flag));
    }

    #[test]
    fn set_flag_rejects_unknown_keys_and_bad_values() {
        assert!(set_flag("no_such_key=1").is_err());
        assert!(set_flag("prs_per_week=-1").is_err());
        assert!(set_flag("prs_per_week=abc").is_err());
        assert!(set_flag("prs_per_week").is_err());
    }

    #[test]
    fn parse_file_reads_known_keys_only() {
        let got = parse_file("# comment\nprs_per_week: 12  # note\nbogus: 3\nhours_per_month: \"720\"\n");
        assert_eq!(got, vec![kv("prs_per_week", 12.0), kv("hours_per_month", 720.0)]);
    }

    #[test]
    fn request_object_pairs_are_extracted() {
        let req = r#"{"params":{"name":"minici_breakdown","arguments":{"assumptions":{"prs_per_week": 10, "weeks_per_month":"4.0"}}}}"#;
        assert_eq!(
            json_object_pairs(req, "assumptions"),
            vec![
                ("prs_per_week".to_string(), "10".to_string()),
                ("weeks_per_month".to_string(), "4.0".to_string())
            ]
        );
    }

    #[test]
    fn request_scope_applies_then_restores() {
        let _guard = SCOPE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let req = r#"{"params":{"assumptions":{"hours_per_month":600}}}"#;
        {
            let _scope = RequestScope::enter(req);
            assert_eq!(get("hours_per_month"), 600.0);
            assert!(footer().contains("hours_per_month=600 (flag)"));
        }
        assert_eq!(get("hours_per_month"), 730.0);
    }

    #[test]
    fn mcp_tools_list_exposes_assumptions_on_cost_tools() {
        let req = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;
        let out = crate::handle_mcp_jsonrpc_line(req, std::path::Path::new(".")).unwrap();
        // Every MCP tool takes per-call overrides (sync_live and list_assumptions included).
        assert_eq!(out.matches("\"assumptions\":{\"type\":\"object\"").count(), 9);
        assert!(out.contains("\"name\":\"list_assumptions\""));
    }

    #[test]
    fn mcp_list_assumptions_reports_request_override() {
        let _guard = SCOPE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let req = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_assumptions","arguments":{"assumptions":{"weeks_per_month":5}}}}"#;
        let out = crate::handle_mcp_jsonrpc_line(req, std::path::Path::new(".")).unwrap();
        assert!(out.contains("weeks_per_month\\\",\\\"value\\\":5"));
        assert!(out.contains("\\\"origin\\\":\\\"flag\\\""));
    }

    #[test]
    fn list_json_reports_every_key_with_origin() {
        let json = list_json();
        for s in SPECS {
            assert!(json.contains(&format!("\"key\":\"{}\"", s.key)));
        }
        assert!(json.starts_with("{\"assumptions\":[") && json.ends_with("]}"));
    }

    #[test]
    fn vendor_rate_scale_changes_resolved_sku_rate() {
        let _guard = SCOPE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let base = crate::catalog::resolve_runner_sku("ubuntu-latest").rate_per_min_usd;
        let _scope = RequestScope::enter(r#"{"assumptions":{"vendor_rate_scale":2}}"#);
        let scaled = crate::catalog::resolve_runner_sku("ubuntu-latest").rate_per_min_usd;
        assert!((scaled - 2.0 * base).abs() < 1e-9);
    }

    #[test]
    fn days_per_month_changes_cron_extrapolation() {
        let _guard = SCOPE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let yml = "on:\n  schedule:\n    - cron: '0 0 * * *'\n";
        let base = crate::engine::estimate_cron_monthly_runs(yml).unwrap();
        let _scope = RequestScope::enter(r#"{"assumptions":{"days_per_month":31}}"#);
        assert_eq!(crate::engine::estimate_cron_monthly_runs(yml).unwrap(), base / 30.0 * 31.0);
    }
}
