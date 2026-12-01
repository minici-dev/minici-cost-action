//! Every workflow written by `--apply` must still parse, keep its jobs, and keep its comments.
//!
//! Runs only when both env vars point at directories (skipped otherwise, so `cargo test` stays offline):
//! - `MINICI_SHOWCASE_ORIGINAL`: copies of the showcase repos before `--apply`
//! - `MINICI_SHOWCASE_PATCHED`: the same repos after `minici accelerate --apply --allow-near` and `shrink --apply`
//!
//! `results/T52.verify.sh` sets both for one showcase repo and also runs `actionlint` / `yamllint`.

use std::fs;
use std::path::{Path, PathBuf};

fn workflow_files(repo: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(repos) = fs::read_dir(repo) else { return out };
    for repo_entry in repos.flatten() {
        let wf_dir = repo_entry.path().join(".github/workflows");
        let Ok(files) = fs::read_dir(&wf_dir) else { continue };
        for f in files.flatten() {
            let p = f.path();
            if matches!(p.extension().and_then(|e| e.to_str()), Some("yml") | Some("yaml")) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn job_names_and_steps(doc: &serde_yaml::Value) -> (Vec<String>, usize) {
    let jobs = doc.get("jobs").and_then(|j| j.as_mapping());
    let mut names: Vec<String> = jobs
        .map(|m| m.keys().map(|k| k.as_str().unwrap_or("").to_string()).collect())
        .unwrap_or_default();
    names.sort();
    let steps = jobs
        .map(|m| m.values().map(|v| v.get("steps").and_then(|s| s.as_sequence()).map_or(0, |s| s.len())).sum())
        .unwrap_or(0);
    (names, steps)
}

#[test]
fn showcase_apply_output_parses_keeps_jobs_steps_and_comments() {
    let (Ok(orig), Ok(patched)) = (std::env::var("MINICI_SHOWCASE_ORIGINAL"), std::env::var("MINICI_SHOWCASE_PATCHED")) else {
        eprintln!("skipped: set MINICI_SHOWCASE_ORIGINAL and MINICI_SHOWCASE_PATCHED to run");
        return;
    };
    let orig_files = workflow_files(Path::new(&orig));
    let patched_files = workflow_files(Path::new(&patched));
    assert!(!patched_files.is_empty(), "no workflow files under {patched}");
    assert_eq!(orig_files.len(), patched_files.len(), "workflow file count changed");

    let mut checked = 0usize;
    for pf in &patched_files {
        let rel = pf.strip_prefix(&patched).unwrap();
        let of = Path::new(&orig).join(rel);
        let patched_text = fs::read_to_string(pf).unwrap();
        let orig_text = fs::read_to_string(&of).unwrap();

        let patched_doc: serde_yaml::Value = serde_yaml::from_str(&patched_text)
            .unwrap_or_else(|e| panic!("{} does not parse: {e}", rel.display()));
        let orig_doc: serde_yaml::Value = serde_yaml::from_str(&orig_text)
            .unwrap_or_else(|e| panic!("original {} does not parse: {e}", rel.display()));

        // Jobs are unchanged. Steps only grow, by exactly the `minici-rust-bootstrap` steps the edits insert.
        let (orig_jobs, orig_steps) = job_names_and_steps(&orig_doc);
        let (patched_jobs, patched_steps) = job_names_and_steps(&patched_doc);
        let bootstrap = patched_text.matches("minici-rust-bootstrap").count();
        assert_eq!(orig_jobs, patched_jobs, "job set changed in {}", rel.display());
        assert_eq!(patched_steps, orig_steps + bootstrap, "step count changed beyond bootstrap steps in {}", rel.display());

        // Comments survive: every original comment line is still present.
        for line in orig_text.lines().filter(|l| l.trim_start().starts_with('#')) {
            assert!(patched_text.contains(line.trim()), "comment lost in {}: {line}", rel.display());
        }
        checked += 1;
    }
    eprintln!("checked {checked} patched workflow file(s)");
}
