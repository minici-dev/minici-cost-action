//! Post-edit checks for in-place optimizer edits (`MINICI-*`, `--apply`).
//!
//! Each edited file must still parse, keep its top-level keys and job names, keep its comments,
//! and pass the provider's validator. An edit that fails is dropped and the file keeps its
//! original text. A validator that is not installed is reported as not validated, never as passed.

use std::io::Write;
use std::process::{Command, Stdio};

/// Top-level keys an in-place edit may add: `concurrency` (SHRINK-001), `permissions` (SEC-006),
/// and `default` / `variables` for the GitLab GL1 edit (`interruptible`, `timeout`, `GIT_DEPTH`).
const ADDABLE_TOP_KEYS: &[&str] = &["concurrency", "permissions", "default", "variables"];

/// Returns one note per validator that ran or was missing, or the reason the edit must be dropped.
pub fn check_edit(rel_name: &str, before: &str, after: &str) -> Result<Vec<String>, String> {
    // Paths may be absolute, so match on the directory name anywhere in the path.
    let provider_tool = if rel_name.contains(".github/") {
        Some(("actionlint", vec!["-"]))
    } else if rel_name.contains(".circleci/") {
        Some(("circleci", vec!["config", "validate", "-"]))
    } else {
        None
    };
    let mut notes = Vec::new();
    if before.trim().is_empty() {
        // New file (migrate output): no original to compare, so it must parse and report no findings.
        serde_yaml::from_str::<serde_yaml::Value>(after).map_err(|e| format!("edited YAML does not parse: {e}"))?;
        match provider_tool {
            Some((tool, args)) => match run_stdin(tool, &args, after) {
                Some(out) if !out.trim().is_empty() => return Err(format!("{tool} reports findings on the new file")),
                Some(_) => notes.push(format!("{tool}: ok (new file)")),
                None => notes.push(format!("{tool}: not installed; NOT validated")),
            },
            None => notes.push(format!("no stdin validator wired for `{rel_name}`; NOT validated")),
        }
        match run_stdin("yamllint", &["-f", "parsable", "-"], after) {
            Some(out) if broken_yaml_count(&out) > 0 => return Err("yamllint reports syntax or duplicate-key errors on the new file".to_string()),
            Some(_) => notes.push("yamllint: ok (new file, no syntax errors)".to_string()),
            None => notes.push("yamllint: not installed; NOT validated".to_string()),
        }
        return Ok(notes);
    }
    structure_ok(before, after)?;
    match provider_tool {
        Some((tool, args)) => notes.push(run_external(tool, &args, before, after)?),
        None => notes.push(format!("no stdin validator wired for `{rel_name}`; schema check not run (NOT validated)")),
    }
    notes.push(yamllint_errors(before, after)?);
    Ok(notes)
}

/// Style findings (`document-start`, `truthy`, `line-length`) are not gated: the customer's file already
/// has them and a marker comment can lengthen a line. Only new syntax or duplicate-key errors fail the edit.
fn yamllint_errors(before: &str, after: &str) -> Result<String, String> {
    let (Some(b), Some(a)) = (run_stdin("yamllint", &["-f", "parsable", "-"], before), run_stdin("yamllint", &["-f", "parsable", "-"], after)) else {
        return Ok("yamllint: not installed; NOT validated".to_string());
    };
    if broken_yaml_count(&a) > broken_yaml_count(&b) {
        return Err("yamllint reports new syntax or duplicate-key errors on the edited file".to_string());
    }
    Ok("yamllint: ok (no new syntax errors; style findings not gated)".to_string())
}

/// yamllint `[error]` lines for a parse failure or duplicate key, which mean the YAML is broken.
fn broken_yaml_count(yamllint_out: &str) -> usize {
    yamllint_out
        .lines()
        .filter(|l| l.contains("[error]") && (l.ends_with("(syntax)") || l.ends_with("(key-duplicates)")))
        .count()
}

/// Parse both texts; the edited file must keep every top-level key, every job name and every comment.
fn structure_ok(before: &str, after: &str) -> Result<(), String> {
    let b: serde_yaml::Value = serde_yaml::from_str(before).map_err(|e| format!("original does not parse: {e}"))?;
    let a: serde_yaml::Value = serde_yaml::from_str(after).map_err(|e| format!("edited YAML does not parse: {e}"))?;
    let top = |v: &serde_yaml::Value| -> Vec<String> {
        v.as_mapping().map(|m| m.keys().filter_map(|k| k.as_str().map(String::from)).collect()).unwrap_or_default()
    };
    let jobs = |v: &serde_yaml::Value| -> Vec<String> {
        v.get("jobs").and_then(|j| j.as_mapping()).map(|m| m.keys().filter_map(|k| k.as_str().map(String::from)).collect()).unwrap_or_default()
    };
    let (bt, at) = (top(&b), top(&a));
    if let Some(k) = bt.iter().find(|k| !at.contains(k)) {
        return Err(format!("top-level key `{k}` removed"));
    }
    if let Some(k) = at.iter().find(|k| !bt.contains(k) && !ADDABLE_TOP_KEYS.contains(&k.as_str())) {
        return Err(format!("unexpected top-level key `{k}` added"));
    }
    if jobs(&b) != jobs(&a) {
        return Err("job names changed".to_string());
    }
    let comments = |s: &str| s.lines().filter(|l| l.trim_start().starts_with('#')).count();
    if comments(after) < comments(before) {
        return Err(format!("comment lines dropped ({} -> {})", comments(before), comments(after)));
    }
    Ok(())
}

/// Runs a validator on both texts. Fails only when the edit adds findings. Missing tool: a note, not a pass.
fn run_external(tool: &str, args: &[&str], before: &str, after: &str) -> Result<String, String> {
    let (Some(b), Some(a)) = (run_stdin(tool, args, before), run_stdin(tool, args, after)) else {
        return Ok(format!("{tool}: not installed; NOT validated"));
    };
    if new_findings(&b, &a) {
        return Err(format!("{tool} reports new findings on the edited file"));
    }
    Ok(format!("{tool}: ok (no new findings)"))
}

/// True when the edited output has more non-empty lines than the original output.
fn new_findings(before_out: &str, after_out: &str) -> bool {
    let count = |s: &str| s.lines().filter(|l| !l.trim().is_empty()).count();
    count(after_out) > count(before_out)
}

/// Feeds `text` to `tool` on stdin. `None` when the tool cannot be started.
fn run_stdin(tool: &str, args: &[&str], text: &str) -> Option<String> {
    let mut child = Command::new(tool)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    let out = child.wait_with_output().ok()?;
    Some(format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WF: &str = "# CI for the app\non: push\npermissions: {}\njobs:\n  test:\n    # keep this\n    runs-on: ubuntu-latest\n    steps:\n      - run: make\n";

    #[test]
    fn t52_structure_accepts_added_concurrency_and_keeps_comments() {
        let after = WF.replace("jobs:", "concurrency: { group: g }\njobs:");
        assert!(structure_ok(WF, &after).is_ok());
    }

    #[test]
    fn t52_structure_rejects_unparseable_edit() {
        let after = format!("{WF}  bad: [unclosed\n");
        assert!(structure_ok(WF, &after).unwrap_err().contains("does not parse"));
    }

    #[test]
    fn t52_structure_rejects_removed_job_and_removed_comment() {
        let no_job = WF.replace("  test:\n", "  other:\n");
        assert!(structure_ok(WF, &no_job).unwrap_err().contains("job names changed"));
        let no_comment = WF.replace("    # keep this\n", "");
        assert!(structure_ok(WF, &no_comment).unwrap_err().contains("comment lines dropped"));
    }

    #[test]
    fn t52_structure_rejects_unexpected_top_level_key() {
        let after = WF.replace("on: push", "on: push\nenv: {A: b}");
        assert!(structure_ok(WF, &after).unwrap_err().contains("`env` added"));
    }

    #[test]
    fn t52_new_findings_compares_counts_not_line_numbers() {
        assert!(!new_findings("a:1 err\nb:9 err", "a:4 err\nb:12 err"));
        assert!(new_findings("a:1 err", "a:1 err\nb:2 err"));
    }

    #[test]
    fn t52_run_stdin_reports_missing_tool_as_none() {
        assert_eq!(run_stdin("cat", &[], "x").as_deref(), Some("x"));
        assert!(run_stdin("minici-no-such-validator-xyz", &[], "x").is_none());
    }

    #[test]
    fn t52_new_file_must_parse_and_is_not_compared_to_an_empty_original() {
        assert!(check_edit("/tmp/out/.gitlab-ci.yml", "", WF).is_ok());
        assert!(check_edit("/tmp/out/.gitlab-ci.yml", "", "a: [unclosed\n").unwrap_err().contains("does not parse"));
    }

    #[test]
    fn t52_missing_validator_is_not_claimed_as_validated() {
        let note = run_external("minici-no-such-validator-xyz", &[], WF, WF).unwrap();
        assert!(note.contains("NOT validated"));
        assert!(!note.contains(": ok"));
    }
}
