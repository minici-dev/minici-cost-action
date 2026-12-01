//! `minici apply --trial`: push the edited workflows to a draft PR on a trial branch, wait for
//! that CI run, and report pass/fail with measured minutes before and after.
//!
//! Opt-in (needs `--apply` and a write token). It never pushes to a default branch. Without a
//! write token it prints the exact commands and changes nothing.

use std::path::Path;
use std::process::Command;

const TRIAL_PREFIX: &str = "minici/try-";
const DEFAULT_BRANCHES: &[&str] = &["main", "master"];

/// Trial branch for the customer's current commit: `minici/try-<short-sha>`.
pub fn trial_branch(short_sha: &str) -> String {
    format!("{TRIAL_PREFIX}{short_sha}")
}

/// Refuses any target that is a default branch.
pub fn ensure_not_default(branch: &str) -> Result<(), String> {
    if DEFAULT_BRANCHES.contains(&branch) {
        return Err(format!("refusing to push a trial to default branch `{branch}`"));
    }
    Ok(())
}

/// True when a GitHub write token is set. Only the presence is checked; the value is never read out.
pub fn has_write_token() -> bool {
    ["GH_TOKEN", "GITHUB_TOKEN"]
        .iter()
        .any(|k| std::env::var(k).map(|v| !v.trim().is_empty()).unwrap_or(false))
}

/// The exact trial commands, for printing when there is no write token.
pub fn trial_commands(branch: &str, files: &[String]) -> Vec<String> {
    vec![
        format!("git checkout -b {branch}"),
        format!("git add -- {}", files.join(" ")),
        "git commit -m \"minici: trial optimizer edits\"".to_string(),
        format!("git push -u origin {branch}"),
        format!("gh pr create --draft --fill --head {branch}"),
        format!("gh run list --branch {branch} --limit 1 --json databaseId -q '.[0].databaseId'"),
        "gh run watch <run-id> --exit-status".to_string(),
    ]
}

/// Runs the trial in `repo`, or prints the commands when there is no write token.
/// `files` are workflow paths relative to `repo`.
pub fn run_trial(repo: &Path, files: &[String]) -> Result<String, String> {
    let sha = git(repo, &["rev-parse", "--short", "HEAD"])?;
    let base = git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let branch = trial_branch(&sha);
    ensure_not_default(&branch)?;
    if !has_write_token() {
        let cmds = trial_commands(&branch, files).join("\n  ");
        return Ok(format!(
            "Trial not pushed (no write token: set GH_TOKEN, then re-run). Commands to run yourself:\n  {cmds}"
        ));
    }
    git(repo, &["checkout", "-b", &branch])?;
    git(repo, &["add", "--"].iter().copied().chain(files.iter().map(String::as_str)).collect::<Vec<_>>())?;
    git(repo, &["commit", "-m", "minici: trial optimizer edits"])?;
    git(repo, &["push", "-u", "origin", &branch])?;
    gh(repo, &["pr", "create", "--draft", "--fill", "--head", &branch])?;
    let after_id = wait_for_run(repo, &branch)?;
    let watch = Command::new("gh").current_dir(repo).args(["run", "watch", &after_id, "--exit-status"]).status();
    let passed = watch.map(|s| s.success()).unwrap_or(false);
    let before_id = gh(repo, &["run", "list", "--branch", &base, "--limit", "1", "--json", "databaseId", "-q", ".[0].databaseId"])?;
    let before_min = run_minutes(repo, &before_id)?;
    let after_min = run_minutes(repo, &after_id)?;
    Ok(format!(
        "Trial branch `{branch}`: CI {} (run {after_id}). Measured job minutes: before {before_min:.1} (run {before_id} on `{base}`), after {after_min:.1} (run {after_id}).",
        if passed { "PASSED" } else { "FAILED" }
    ))
}

/// Newest run on `branch`. GitHub creates it a few seconds after the push, so poll for it.
fn wait_for_run(repo: &Path, branch: &str) -> Result<String, String> {
    for _ in 0..24 {
        let id = gh(repo, &["run", "list", "--branch", branch, "--limit", "1", "--json", "databaseId", "-q", ".[0].databaseId"])?;
        if !id.is_empty() && id != "null" {
            return Ok(id);
        }
        std::thread::sleep(std::time::Duration::from_secs(5));
    }
    Err(format!("no CI run appeared on `{branch}` after 2 minutes"))
}

/// Sum of job durations in minutes for one run, from GitHub's own timestamps.
fn run_minutes(repo: &Path, run_id: &str) -> Result<f64, String> {
    let jq = "[.jobs[] | select(.completedAt != null) | ((.completedAt | fromdateiso8601) - (.startedAt | fromdateiso8601))] | add // 0 | . / 60";
    gh(repo, &["run", "view", run_id, "--json", "jobs", "-q", jq])?
        .parse::<f64>()
        .map_err(|e| format!("run {run_id}: could not read job minutes: {e}"))
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    run(repo, "git", args)
}

fn gh(repo: &Path, args: &[&str]) -> Result<String, String> {
    run(repo, "gh", args)
}

fn run(repo: &Path, tool: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(tool)
        .current_dir(repo)
        .args(args)
        .output()
        .map_err(|e| format!("`{tool}` not available: {e}"))?;
    if !out.status.success() {
        return Err(format!("`{tool} {}` failed: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t52_trial_branch_uses_short_sha_prefix() {
        assert_eq!(trial_branch("a1b2c3d"), "minici/try-a1b2c3d");
    }

    #[test]
    fn t52_trial_refuses_default_branches() {
        assert!(ensure_not_default("main").is_err());
        assert!(ensure_not_default("master").is_err());
        assert!(ensure_not_default("minici/try-a1b2c3d").is_ok());
    }

    #[test]
    fn t52_trial_commands_never_target_default_branch() {
        let cmds = trial_commands("minici/try-a1b2c3d", &[".github/workflows/ci.yml".to_string()]);
        assert!(cmds.iter().any(|c| c == "git push -u origin minici/try-a1b2c3d"));
        assert!(cmds.iter().all(|c| !c.contains("origin main") && !c.contains("origin master")));
        assert!(cmds.iter().any(|c| c.starts_with("gh pr create --draft")));
    }
}
