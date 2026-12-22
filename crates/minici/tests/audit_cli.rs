// CLI error handling: bad input must fail loudly (exit 2), never silently fall back.
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn minici(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_minici")).args(args).output().expect("run minici")
}

fn repo_with_workflow(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("minici_audit_cli_{}_{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".github/workflows")).unwrap();
    fs::write(
        dir.join(".github/workflows/ci.yml"),
        "name: ci\non: [push]\njobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n      - run: make test\n",
    )
    .unwrap();
    dir
}

#[test]
fn breakdown_missing_path_exits_2() {
    let out = minici(&["breakdown", "--path", "/definitely/not/here/minici"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not exist"));
}

#[test]
fn shrink_missing_path_exits_2_and_writes_nothing() {
    let out = minici(&["shrink", "--path", "/definitely/not/here/minici", "--apply"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn breakdown_unknown_format_exits_2() {
    let dir = repo_with_workflow("bad_format");
    let out = minici(&["breakdown", "--path", dir.to_str().unwrap(), "--format", "bogus"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown --format"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn shrink_unknown_format_exits_2() {
    let dir = repo_with_workflow("bad_shrink_format");
    let out = minici(&["shrink", "--path", dir.to_str().unwrap(), "--format", "bogus"]);
    assert_eq!(out.status.code(), Some(2));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn migrate_unknown_target_exits_2_and_writes_nothing() {
    let dir = repo_with_workflow("bad_target");
    let before = fs::read_to_string(dir.join(".github/workflows/ci.yml")).unwrap();
    let out = minici(&["migrate", "--path", dir.to_str().unwrap(), "--to", "not-a-platform", "--apply"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown migrate target"));
    assert_eq!(fs::read_to_string(dir.join(".github/workflows/ci.yml")).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn valid_breakdown_still_succeeds() {
    let dir = repo_with_workflow("good_breakdown");
    let out = minici(&["breakdown", "--path", dir.to_str().unwrap(), "--format", "json"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(serde_free_json_has_key(&out.stdout, "cost_components"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn valid_migrate_target_is_accepted() {
    let dir = repo_with_workflow("good_target");
    let out = minici(&["migrate", "--path", dir.to_str().unwrap(), "--to", "github-arm64"]);
    assert_eq!(out.status.code(), Some(0));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn shrink_typo_flag_warns_and_does_not_apply() {
    let dir = repo_with_workflow("typo_flag");
    let before = fs::read_to_string(dir.join(".github/workflows/ci.yml")).unwrap();
    let out = minici(&["shrink", "--path", dir.to_str().unwrap(), "--aply"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown flag `--aply`"));
    assert_eq!(fs::read_to_string(dir.join(".github/workflows/ci.yml")).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn breakdown_unknown_tier_exits_2() {
    let dir = repo_with_workflow("bad_tier");
    let out = minici(&["breakdown", "--path", dir.to_str().unwrap(), "--tier", "bogus"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown --tier"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn diff_missing_head_path_exits_2() {
    let dir = repo_with_workflow("diff_head");
    let out = minici(&["diff", "--head-path", "/definitely/not/here/minici", "--base-path", dir.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not exist"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn diff_missing_base_path_exits_2() {
    let dir = repo_with_workflow("diff_base");
    let out = minici(&["diff", "--path", dir.to_str().unwrap(), "--base-path", "/definitely/not/here/minici"]);
    assert_eq!(out.status.code(), Some(2));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn why_missing_path_exits_2() {
    let out = minici(&["why", "--path", "/definitely/not/here/minici"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn ask_missing_compare_path_exits_2() {
    let dir = repo_with_workflow("ask_cmp");
    let out = minici(&["ask", "which job", "--repo", dir.to_str().unwrap(), "--compare-to", "/definitely/not/here/minici"]);
    assert_eq!(out.status.code(), Some(2));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn valid_tier_is_accepted() {
    let dir = repo_with_workflow("good_tier");
    let out = minici(&["breakdown", "--path", dir.to_str().unwrap(), "--tier", "paid", "--format", "json"]);
    assert_eq!(out.status.code(), Some(0));
    let _ = fs::remove_dir_all(&dir);
}

fn serde_free_json_has_key(stdout: &[u8], key: &str) -> bool {
    String::from_utf8_lossy(stdout).contains(&format!("\"{key}\""))
}

#[test]
fn cloud_price_unknown_instance_exits_2_without_quote() {
    let out = minici(&["cloud-price", "zz9-plural-unknown.99xlarge", "--format", "json"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown aws instance"));
}

#[test]
fn cloud_price_known_instance_still_quotes() {
    let out = minici(&["cloud-price", "c7g.xlarge", "--format", "json"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"instance_type\""));
}

#[test]
fn cloud_price_provider_and_type_flags_are_honored() {
    let out = minici(&["cloud-price", "--provider", "gcp", "--type", "n2-standard-4", "--format", "json"]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"cloud\":\"gcp\""), "{stdout}");
    assert!(stdout.contains("\"instance_type\":\"n2-standard-4\""), "{stdout}");
}

#[test]
fn cloud_price_provider_prefixes_the_type_it_was_given() {
    // c7g.xlarge is an AWS type; under --provider gcp it must be priced as a gcp type, not aws.
    let out = minici(&["cloud-price", "--provider", "gcp", "--type", "c7g.xlarge", "--format", "json"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"cloud\":\"gcp\""));
}

#[test]
fn cloud_price_unknown_provider_exits_2() {
    let out = minici(&["cloud-price", "--provider", "oracle", "--type", "c7g.xlarge"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown --provider"));
}

#[test]
fn cloud_price_provider_conflicting_with_type_prefix_exits_2() {
    let out = minici(&["cloud-price", "--provider", "azure", "--type", "aws-c7g.xlarge"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not belong"));
}

#[test]
fn sync_missing_billing_csv_exits_2() {
    let out = minici(&["sync", "--billing-csv", "/definitely/not/here/billing.csv"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--billing-csv"));
}

#[test]
fn cloud_sync_enforce_policy_without_key_exits_2() {
    let home = std::env::temp_dir().join(format!("minici_audit_home_{}", std::process::id()));
    let _ = fs::create_dir_all(&home);
    let out = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["cloud-sync", "--enforce-policy", "--path", "."])
        .env_remove("MINICI_KEY")
        .env_remove("MINICI_CLOUD_KEY")
        .env("HOME", &home)
        .output()
        .expect("run minici");
    let _ = fs::remove_dir_all(&home);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--enforce-policy needs a key"));
}

#[test]
fn unknown_flag_warns_for_every_flag_parsing_verb() {
    for verb in [
        "anomalies", "breakdown", "comment", "permissions", "sync", "ask", "cloud-price", "telemetry",
        "login", "share", "cloud-sync", "launch-pack", "diff",
    ] {
        let out = minici(&[verb, "--bogus-flag"]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(&format!("unknown flag `--bogus-flag` ignored for `{verb}`")),
            "{verb}: {stderr}"
        );
    }
}

#[test]
fn documented_flag_does_not_warn() {
    let out = minici(&["cloud-price", "--region", "us-east-1", "--format", "json"]);
    assert!(!String::from_utf8_lossy(&out.stderr).contains("unknown flag"));
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn plugin_install_does_not_report_success_without_a_binary() {
    let home = std::env::temp_dir().join(format!("minici_plugin_install_{}", std::process::id()));
    fs::create_dir_all(&home).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["plugin", "install", "yaml-fixer"])
        .env("HOME", &home)
        .env("PATH", "/usr/bin:/bin")
        .current_dir(&home)
        .output()
        .expect("run minici");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("does not download binaries"), "stderr: {err}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("registered successfully"));
}

#[test]
fn unknown_verb_exits_2_instead_of_succeeding() {
    let out = minici(&["nosuchverb"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown command `nosuchverb`"));
}
