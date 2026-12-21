// `minici share` must refuse a missing path before any upload is attempted.
use std::process::Command;

#[test]
fn share_missing_path_exits_2_without_upload() {
    let out = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["share", "/definitely/not/here/minici"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run minici");
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("does not exist") && !err.contains("Could not upload"), "{err}");
}
