//! Signed remote CI/CD vendor price catalog (`https://minici.dev/api/catalog/latest`).
//!
//! Resolution order (`resolve_catalog`), first match wins:
//! 1. `--offline` or `MINICI_NO_UPDATE=1`            -> embedded
//! 2. cached envelope younger than 24h that verifies -> remote (no network)
//! 3. fetch with a 2s timeout that verifies          -> remote (cache rewritten)
//! 4. anything else                                  -> embedded
//!
//! The envelope is `{"alg","key_id","catalog_version","fetched_at","payload_hex","signature_hex"}`.
//! `signature_hex` is an Ed25519 signature over the raw bytes of `payload_hex`, made by the worker
//! (`CATALOG_SIGNING_KEY`). The public key below is the only trust anchor.

use crate::catalog::{self, RunnerSkuSpec};
use crate::ed25519;
use std::path::PathBuf;
use std::sync::OnceLock;

pub const CATALOG_URL: &str = "https://minici.dev/api/catalog/latest";
/// Ed25519 public key (32 bytes, hex) that verifies catalog envelopes. Empty means "no trust anchor
/// shipped yet": every remote envelope is rejected and the embedded catalog is used.
pub const CATALOG_PUBLIC_KEY_HEX: &str = "";
pub const CACHE_TTL_SECS: u64 = 24 * 60 * 60;
pub const FETCH_TIMEOUT_SECS: u64 = 2;
/// Version and date of the catalog compiled into the binary (matches `catalog_version` in worker.js).
pub const EMBEDDED_CATALOG_VERSION: &str = "2026.11-v0.9.1";
pub const EMBEDDED_CATALOG_FETCHED_AT: &str = "2026-11-24";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogSource {
    Embedded,
    Remote,
}

impl CatalogSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            CatalogSource::Embedded => "embedded",
            CatalogSource::Remote => "remote",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActiveCatalog {
    pub source: CatalogSource,
    pub catalog_version: String,
    pub fetched_at: String,
    /// `sku_label -> USD per minute`, keyed exactly like `EMBEDDED_SKU_CATALOG[*].sku_label`.
    pub rates: Vec<(String, f64)>,
}

impl ActiveCatalog {
    pub fn embedded() -> Self {
        ActiveCatalog {
            source: CatalogSource::Embedded,
            catalog_version: EMBEDDED_CATALOG_VERSION.to_string(),
            fetched_at: EMBEDDED_CATALOG_FETCHED_AT.to_string(),
            rates: Vec::new(),
        }
    }
}

/// Pull a top-level `"key":"value"` string out of a flat JSON object.
fn json_str(obj: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":", key);
    let idx = obj.find(&needle)?;
    let rest = obj[idx + needle.len()..].trim_start().strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

/// Parse the `"rates":{"sku":0.008,...}` object of a catalog payload. Values are numbers only, so
/// the object ends at the first `}`.
pub fn rates_from_payload(payload: &str) -> Vec<(String, f64)> {
    let needle = "\"rates\":{";
    let Some(start) = payload.find(needle) else {
        return Vec::new();
    };
    let body = &payload[start + needle.len()..];
    let body = &body[..body.find('}').unwrap_or(body.len())];
    body.split(',')
        .filter_map(|pair| {
            let (k, v) = pair.split_once(':')?;
            let usd: f64 = v.trim().parse().ok()?;
            let key = k.trim().trim_matches('"');
            (!key.is_empty() && usd.is_finite() && usd >= 0.0).then(|| (key.to_string(), usd))
        })
        .collect()
}

/// Verify an envelope against `public_key_hex`. Returns the catalog only if the signature is valid.
pub fn parse_envelope(envelope: &str, public_key_hex: &str) -> Option<ActiveCatalog> {
    let key: [u8; 32] = ed25519::hex_decode(public_key_hex)?.try_into().ok()?;
    if public_key_hex.is_empty() {
        return None;
    }
    let payload = ed25519::hex_decode(&json_str(envelope, "payload_hex")?)?;
    let sig: [u8; 64] = ed25519::hex_decode(&json_str(envelope, "signature_hex")?)?
        .try_into()
        .ok()?;
    if !ed25519::verify(&key, &payload, &sig) {
        return None;
    }
    let payload_text = String::from_utf8(payload).ok()?;
    Some(ActiveCatalog {
        source: CatalogSource::Remote,
        catalog_version: json_str(envelope, "catalog_version")?,
        fetched_at: json_str(envelope, "fetched_at")?,
        rates: rates_from_payload(&payload_text),
    })
}

/// Pure resolution: no I/O. `cache` is `(envelope, age_secs)`; `fetch` is only called when needed.
/// Returns the active catalog plus the freshly fetched envelope that should be written to cache.
pub fn resolve_catalog(
    offline: bool,
    cache: Option<(String, u64)>,
    fetch: impl FnOnce() -> Option<String>,
    public_key_hex: &str,
) -> (ActiveCatalog, Option<String>) {
    if offline {
        return (ActiveCatalog::embedded(), None);
    }
    // No trust anchor shipped: nothing could verify, so do not spend the fetch budget on it.
    if public_key_hex.is_empty() {
        return (ActiveCatalog::embedded(), None);
    }
    if let Some((envelope, age)) = cache {
        if age < CACHE_TTL_SECS {
            if let Some(cat) = parse_envelope(&envelope, public_key_hex) {
                return (cat, None);
            }
        }
    }
    if let Some(envelope) = fetch() {
        if let Some(cat) = parse_envelope(&envelope, public_key_hex) {
            return (cat, Some(envelope));
        }
    }
    (ActiveCatalog::embedded(), None)
}

pub fn cache_path() -> PathBuf {
    let base = std::env::var("HOME")
        .map(|h| PathBuf::from(h).join(".cache"))
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("minici").join("catalog.json")
}

fn read_cache() -> Option<(String, u64)> {
    let path = cache_path();
    let meta = std::fs::metadata(&path).ok()?;
    let age = meta.modified().ok()?.elapsed().map(|d| d.as_secs()).unwrap_or(u64::MAX);
    Some((std::fs::read_to_string(&path).ok()?, age))
}

fn fetch_envelope() -> Option<String> {
    // curl has no std equivalent; `--max-time` enforces the 2s budget for the whole transfer.
    let out = std::process::Command::new("curl")
        .args(["-fsS", "--max-time", &FETCH_TIMEOUT_SECS.to_string(), CATALOG_URL])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn write_cache(envelope: &str) {
    let path = cache_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Write-then-rename so a crash never leaves a half-written cache file.
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, envelope).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

static ACTIVE: OnceLock<ActiveCatalog> = OnceLock::new();

/// Resolve the catalog once per process. Call early (before breakdown pricing) with the CLI's
/// `--offline` flag. Later calls are no-ops.
pub fn init(offline_flag: bool) -> &'static ActiveCatalog {
    ACTIVE.get_or_init(|| {
        let no_update = std::env::var("MINICI_NO_UPDATE").map(|v| v == "1").unwrap_or(false);
        let (cat, fresh) = resolve_catalog(
            offline_flag || no_update,
            read_cache(),
            fetch_envelope,
            CATALOG_PUBLIC_KEY_HEX,
        );
        if let Some(envelope) = fresh {
            write_cache(&envelope);
        }
        cat
    })
}

/// Active catalog; embedded when `init` has not run (library and test callers).
pub fn active() -> &'static ActiveCatalog {
    ACTIVE.get_or_init(ActiveCatalog::embedded)
}

/// Remote USD/min rate for an embedded `sku_label`, only when the spec still matches its template
/// (same vCPUs, OS and arch). Rescaled specs keep their computed rate.
pub fn remote_rate_for(spec: &RunnerSkuSpec) -> Option<f64> {
    remote_rate_in(active(), spec)
}

pub fn remote_rate_in(cat: &ActiveCatalog, spec: &RunnerSkuSpec) -> Option<f64> {
    if cat.source != CatalogSource::Remote {
        return None;
    }
    let template = catalog::EMBEDDED_SKU_CATALOG
        .iter()
        .find(|e| e.sku_label == spec.sku_label)?;
    if template.vcpus != spec.vcpus || template.os != spec.os || template.arch != spec.arch {
        return None;
    }
    cat.rates.iter().find(|(k, _)| k == spec.sku_label).map(|(_, v)| *v)
}

/// Insert `catalog_version`, `catalog_source` and `fetched_at` as leading keys of a JSON object.
/// Non-object output is returned unchanged.
pub fn inject_metadata(json: &str, cat: &ActiveCatalog) -> String {
    let trimmed = json.trim_start();
    let Some(rest) = trimmed.strip_prefix('{') else {
        return json.to_string();
    };
    let meta = format!(
        "\"catalog_version\":\"{}\",\"catalog_source\":\"{}\",\"fetched_at\":\"{}\"",
        cat.catalog_version,
        cat.source.as_str(),
        cat.fetched_at
    );
    if rest.trim_start().starts_with('}') {
        format!("{{{}{}", meta, rest.trim_start())
    } else {
        format!("{{{},{}", meta, rest)
    }
}

/// Paid cloud price route (self-hosted cloud machines), `GET {api}/v1/cloud/price`.
pub const CLOUD_PRICE_PATH: &str = "/v1/cloud/price";
pub const CLOUD_PRICE_TIMEOUT_SECS: u64 = 2;
pub const LIVE_PRICE_SOURCE: &str = "live";
pub const CACHED_PRICE_SOURCE: &str = "cached";

/// Label for a machine price that is an embedded constant, dated with the embedded catalog.
pub fn static_price_source() -> String {
    format!("est. (static {})", EMBEDDED_CATALOG_FETCHED_AT)
}

/// `price_source` for a `CloudInstanceQuote.source`: live lookups and the route are `live`, the local
/// hot cache is `cached`, everything else is an embedded constant and labelled as a static estimate.
pub fn price_source_for(quote_source: &str) -> String {
    match quote_source {
        "live_cloud_route" | "live_cloud_graphql" | "live_cloud_iac" => LIVE_PRICE_SOURCE.to_string(),
        "hot_cache" => CACHED_PRICE_SOURCE.to_string(),
        _ => static_price_source(),
    }
}

/// Extract `"usd_per_hour":<number>` from a `/v1/cloud/price` response body.
pub fn parse_cloud_price_body(body: &str) -> Option<f64> {
    let needle = "\"usd_per_hour\":";
    let rest = body[body.find(needle)? + needle.len()..].trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-')))
        .unwrap_or(rest.len());
    let usd: f64 = rest[..end].parse().ok()?;
    (usd.is_finite() && usd > 0.0).then_some(usd)
}

/// Live USD/hour when entitled and the route answered in time (`fetch` is only called when entitled).
/// `None` means the caller keeps the embedded estimate.
pub fn live_cloud_price(entitled: bool, fetch: impl FnOnce() -> Option<String>) -> Option<f64> {
    if !entitled {
        return None;
    }
    fetch().as_deref().and_then(parse_cloud_price_body)
}

/// `GET {api_url}/v1/cloud/price` with a 2s budget. The key is sent to curl on stdin (a config
/// header), never on argv, and is never printed. `None` on any failure.
pub fn fetch_cloud_price(api_url: &str, key: &str, provider: &str, region: &str, instance_type: &str) -> Option<String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let url = format!("{}{}?provider={}&region={}&instance_type={}", api_url, CLOUD_PRICE_PATH, provider, region, instance_type);
    let mut child = Command::new("curl")
        .args(["-fsS", "--max-time", &CLOUD_PRICE_TIMEOUT_SECS.to_string(), "-K", "-", &url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child
        .stdin
        .take()?
        .write_all(format!("header = \"Authorization: Bearer {}\"\n", key).as_bytes())
        .ok()?;
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUBLIC_KEY_HEX: &str = include_str!("../../../tests/fixtures/catalog/public_key.hex");
    const GOOD: &str = include_str!("../../../tests/fixtures/catalog/envelope_good.json");
    const TAMPERED_PAYLOAD: &str = include_str!("../../../tests/fixtures/catalog/envelope_tampered_payload.json");
    const BAD_SIGNATURE: &str = include_str!("../../../tests/fixtures/catalog/envelope_bad_signature.json");

    fn never_fetch() -> Option<String> {
        panic!("fetch must not run");
    }

    #[test]
    fn valid_envelope_verifies_and_exposes_rates() {
        let cat = parse_envelope(GOOD, PUBLIC_KEY_HEX.trim()).expect("good envelope verifies");
        assert_eq!(cat.source, CatalogSource::Remote);
        assert_eq!(cat.catalog_version, "2026.11.25-fixture1");
        assert!(cat.rates.iter().any(|(k, v)| k == "ubuntu-latest" && (*v - 0.008).abs() < 1e-12));
    }

    #[test]
    fn tampered_payload_and_bad_signature_are_rejected() {
        assert!(parse_envelope(TAMPERED_PAYLOAD, PUBLIC_KEY_HEX.trim()).is_none());
        assert!(parse_envelope(BAD_SIGNATURE, PUBLIC_KEY_HEX.trim()).is_none());
    }

    #[test]
    fn wrong_key_and_empty_trust_anchor_are_rejected() {
        assert!(parse_envelope(GOOD, &"00".repeat(32)).is_none());
        assert!(parse_envelope(GOOD, CATALOG_PUBLIC_KEY_HEX).is_none());
    }

    #[test]
    fn fallback_offline_uses_embedded_without_fetching() {
        let (cat, fresh) = resolve_catalog(true, Some((GOOD.to_string(), 0)), never_fetch, PUBLIC_KEY_HEX.trim());
        assert_eq!(cat.source, CatalogSource::Embedded);
        assert!(fresh.is_none());
    }

    #[test]
    fn fallback_without_trust_anchor_never_fetches() {
        let (cat, fresh) = resolve_catalog(false, None, never_fetch, CATALOG_PUBLIC_KEY_HEX);
        assert_eq!(cat.source, CatalogSource::Embedded);
        assert!(fresh.is_none());
    }

    #[test]
    fn fallback_fresh_valid_cache_is_used_without_fetching() {
        let (cat, fresh) = resolve_catalog(false, Some((GOOD.to_string(), 3600)), never_fetch, PUBLIC_KEY_HEX.trim());
        assert_eq!(cat.source, CatalogSource::Remote);
        assert!(fresh.is_none());
    }

    #[test]
    fn fallback_stale_cache_triggers_fetch_and_caches_result() {
        let (cat, fresh) = resolve_catalog(
            false,
            Some((GOOD.to_string(), CACHE_TTL_SECS + 1)),
            || Some(GOOD.to_string()),
            PUBLIC_KEY_HEX.trim(),
        );
        assert_eq!(cat.source, CatalogSource::Remote);
        assert_eq!(fresh.as_deref(), Some(GOOD));
    }

    #[test]
    fn fallback_invalid_fetch_or_no_network_ends_at_embedded() {
        let (cat, _) = resolve_catalog(false, None, || Some(TAMPERED_PAYLOAD.to_string()), PUBLIC_KEY_HEX.trim());
        assert_eq!(cat.source, CatalogSource::Embedded);
        let (cat, _) = resolve_catalog(false, Some((BAD_SIGNATURE.to_string(), 0)), || None, PUBLIC_KEY_HEX.trim());
        assert_eq!(cat.source, CatalogSource::Embedded);
    }

    #[test]
    fn remote_rate_applies_only_to_matching_template() {
        let cat = parse_envelope(GOOD, PUBLIC_KEY_HEX.trim()).unwrap();
        let template = catalog::EMBEDDED_SKU_CATALOG
            .iter()
            .find(|s| s.sku_label == "ubuntu-latest")
            .unwrap()
            .clone();
        assert_eq!(remote_rate_in(&cat, &template), Some(0.008));
        let mut rescaled = template.clone();
        rescaled.vcpus += 4;
        assert_eq!(remote_rate_in(&cat, &rescaled), None);
        assert_eq!(remote_rate_in(&ActiveCatalog::embedded(), &template), None);
    }

    #[test]
    fn static_estimates_are_labelled_with_the_embedded_date() {
        assert_eq!(static_price_source(), "est. (static 2026-11-24)");
        assert_eq!(price_source_for("embedded_seed"), "est. (static 2026-11-24)");
        assert_eq!(price_source_for("cloud_instances_seed_150"), "est. (static 2026-11-24)");
        assert_eq!(price_source_for("live_cloud_route"), "live");
        assert_eq!(price_source_for("live_cloud_graphql"), "live");
        assert_eq!(price_source_for("hot_cache"), "cached");
    }

    #[test]
    fn route_body_yields_usd_per_hour_only_when_positive_and_finite() {
        assert_eq!(parse_cloud_price_body(r#"{"provider":"aws","usd_per_hour":0.34,"cache":"miss"}"#), Some(0.34));
        assert_eq!(parse_cloud_price_body(r#"{"usd_per_hour": 1.2e-1}"#), Some(0.12));
        assert_eq!(parse_cloud_price_body(r#"{"usd_per_hour":0}"#), None);
        assert_eq!(parse_cloud_price_body(r#"{"error":"instance_price_not_found"}"#), None);
        assert_eq!(parse_cloud_price_body(r#"{"usd_per_hour":"abc"}"#), None);
    }

    #[test]
    fn not_entitled_never_calls_the_route_and_keeps_the_static_estimate() {
        assert_eq!(live_cloud_price(false, || panic!("route must not be called without an entitlement")), None);
    }

    #[test]
    fn entitled_route_answer_is_used_and_any_failure_falls_back() {
        let ok = live_cloud_price(true, || Some(r#"{"usd_per_hour":0.34}"#.to_string()));
        assert_eq!(ok, Some(0.34));
        assert_eq!(live_cloud_price(true, || None), None, "timeout or no network");
        assert_eq!(live_cloud_price(true, || Some(r#"{"error":"upstream_pricing_error"}"#.to_string())), None);
    }

    #[test]
    fn metadata_is_injected_as_leading_keys() {
        let cat = ActiveCatalog::embedded();
        let out = inject_metadata("{\n  \"a\": 1\n}", &cat);
        assert!(out.starts_with("{\"catalog_version\":\"2026.11-v0.9.1\",\"catalog_source\":\"embedded\",\"fetched_at\":\"2026-11-24\","));
        assert!(out.ends_with("\"a\": 1\n}"));
        assert_eq!(inject_metadata("{}", &cat).matches('}').count(), 1);
        assert_eq!(inject_metadata("[1]", &cat), "[1]");
    }
}
