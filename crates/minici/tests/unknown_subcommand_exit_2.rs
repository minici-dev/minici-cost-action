// An unknown subcommand or action for a multi-command verb must exit 2, consistent with exit_unknown_command.
use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run minici")
}

#[test]
fn catalog_unknown_action_exits_2() {
    let out = run(&["catalog", "nosuchaction"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(stderr.contains("unknown command `nosuchaction`") || stderr.contains("unknown catalog action"), "stderr: {stderr}");
}

#[test]
fn plugin_unknown_action_exits_2() {
    let out = run(&["plugin", "nosuchaction"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(stderr.contains("unknown plugin action"), "stderr: {stderr}");
}

#[test]
fn comment_unknown_platform_exits_2() {
    let out = run(&["comment", "nosuchplatform", "--path", "."]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(stderr.contains("unknown platform `nosuchplatform`"), "stderr: {stderr}");
}

#[test]
fn permissions_unknown_subcommand_exits_2() {
    let out = run(&["permissions", "nosuchsub"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(stderr.contains("unknown command `nosuchsub`") || stderr.contains("unknown permissions action"), "stderr: {stderr}");
}

#[test]
fn telemetry_unknown_subcommand_exits_2() {
    let out = run(&["telemetry", "nosuchsub"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(stderr.contains("unknown command `nosuchsub`") || stderr.contains("unknown telemetry action"), "stderr: {stderr}");
}
