// `minici <verb> --help` must show that verb's usage, and an unknown verb must exit 2 even with --help.
use std::process::Command;

const VERBS: &[&str] = &[
    "anomalies", "why", "breakdown", "diff", "comment", "permissions", "sync", "shrink", "migrate",
    "accelerate", "ask", "cloud-price", "telemetry", "catalog", "self-update", "upgrade", "init-hooks",
    "mcp", "login", "share", "cloud-sync", "launch-pack", "doctor", "plugin", "guard", "tia", "flaky",
    "triage", "bisector",
];

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_minici")).args(args).output().expect("run minici")
}

#[test]
fn every_verb_has_its_own_help() {
    for verb in VERBS {
        let out = run(&[verb, "--help"]);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "`{verb} --help` exited {:?}", out.status.code());
        assert!(stdout.contains("Usage: minici"), "`{verb} --help` printed no usage: {stdout}");
    }
}

#[test]
fn unknown_verb_with_help_exits_2() {
    let out = run(&["nosuch", "--help"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown command `nosuch`"));
}
