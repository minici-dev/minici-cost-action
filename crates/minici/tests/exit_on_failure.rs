// A key that does not verify, and a telemetry pull that cannot fetch, must both fail the command.
use std::fs;
use std::process::Command;

fn temp_home(tag: &str) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("minici_exit_{tag}_{}", std::process::id()));
    let _ = fs::create_dir_all(&home);
    home
}

#[test]
fn unverified_login_key_exits_1_even_with_quiet() {
    let home = temp_home("login");
    let out = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["login", "FAKE-KEY-0000000000", "--api-url", "http://127.0.0.1:9", "--quiet"])
        .env("HOME", &home)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run minici");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
    assert!(stderr.contains("could not verify the key"), "stderr: {stderr}");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn telemetry_pull_that_cannot_fetch_exits_1() {
    let home = temp_home("telemetry");
    let out_csv = home.join("out.csv");
    let out = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["telemetry", "pull", "--repo", "pallets/flask", "--days", "7", "--max-runs", "5", "--out"])
        .arg(&out_csv)
        .env("HOME", &home)
        // curl honors this, so the request fails without any network access
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env("https_proxy", "http://127.0.0.1:9")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run minici");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "stdout+stderr: {stderr}");
    assert!(stderr.contains("telemetry pull --repo failed"), "stderr: {stderr}");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn sync_live_fetch_that_cannot_fetch_exits_1() {
    let home = temp_home("sync");
    let out = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["sync", "--path"])
        .arg(&home)
        .args(["--gitlab", "gitlab-org/gitlab-runner", "--days", "7", "--max-runs", "5"])
        .env("HOME", &home)
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env("https_proxy", "http://127.0.0.1:9")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run minici");
    assert_eq!(out.status.code(), Some(1), "stdout: {}", String::from_utf8_lossy(&out.stdout));
    let _ = fs::remove_dir_all(&home);
}
