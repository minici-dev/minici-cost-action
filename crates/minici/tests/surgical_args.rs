use std::process::{Command, Output};

fn minici(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_minici")).args(args).output().expect("run minici")
}

// Bad input to shrink/migrate must exit 2 with a message, never succeed silently.
#[test]
fn surgical_subcommands_reject_bad_args() {
    let repo = env!("CARGO_MANIFEST_DIR");
    for args in [
        vec!["migrate", "--to", "bogus-target", "--path", repo],
        vec!["migrate", "--bogus", "--path", repo],
        vec!["shrink", "--path", "/no/such/dir"],
        vec!["migrate", "--format", "yaml", "--path", repo],
        vec!["migrate", "--to"],
    ] {
        let out = minici(&args);
        assert_eq!(out.status.code(), Some(2), "args: {:?}", args);
    }
    // The value of a legacy assumption flag must not be read as the migration target.
    let ok = minici(&["migrate", "--prs-per-week", "5", "--path", repo, "--to", "gitlab-ci"]);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
}
