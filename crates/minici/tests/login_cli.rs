// `minici login status` must never save the word "status" as a license key.
use std::fs;
use std::process::Command;

#[test]
fn login_status_does_not_save_status_as_key() {
    let home = std::env::temp_dir().join(format!("minici_login_home_{}", std::process::id()));
    let _ = fs::create_dir_all(&home);
    let _ = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["login", "status"])
        .env("HOME", &home)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run minici");
    let creds = home.join(".minici/credentials.json");
    if creds.exists() {
        let body = fs::read_to_string(&creds).unwrap();
        assert!(!body.contains("\"key\": \"status\"") && !body.contains("\"key\":\"status\""), "saved `status` as key: {body}");
    }
    let _ = fs::remove_dir_all(&home);
}
