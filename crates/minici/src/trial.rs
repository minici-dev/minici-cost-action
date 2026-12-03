//! `minici apply`: write the optimizer edits, and with `--trial` push them to a throwaway branch,
//! open a draft PR/MR, wait for its CI run and compare billed minutes with the default branch.
//!
//! Safety: the default branch is never written. The trial branch is created before any edit, a
//! dirty default branch is refused, and only edited files are committed. Without a provider CLI
//! or an explicit write token the trial prints the commands it would run and stops
//! (`trial not started`, exit 0).

use crate::optimizer::{self, MigrateOptions, OptimizationReceipt};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const CO_AUTHOR: &str = "Co-Authored-By: WOZCODE <contact@withwoz.com>";
const PR_FOOTER: &str = "🧙 Built with [WOZCODE](https://wozcode.com)";

#[derive(Debug, Clone)]
pub struct TrialOpts {
    pub path: PathBuf,
    /// `shrink` | `accelerate` | `migrate`
    pub op: String,
    pub target: String,
    pub allow_near: bool,
    pub trial: bool,
    pub timeout: Duration,
    pub runs: usize,
    pub poll: Duration,
}

/// Where the provider CLI and token come from. Tests set `from_env: false` and pass both
/// explicitly so they never depend on the ambient environment.
#[derive(Debug, Clone, Default)]
pub struct TrialCli {
    pub bin: Option<String>,
    pub token: Option<String>,
    pub from_env: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Provider {
    GitHub,
    GitLab,
}

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Provider::GitHub => "github",
            Provider::GitLab => "gitlab",
        }
    }

    fn cli(self) -> &'static str {
        match self {
            Provider::GitHub => "gh",
            Provider::GitLab => "glab",
        }
    }

    /// Env vars the CLI reads for its token. Only the names are ever printed.
    fn token_env(self) -> &'static [&'static str] {
        match self {
            Provider::GitHub => &["GH_TOKEN", "GITHUB_TOKEN"],
            Provider::GitLab => &["GITLAB_TOKEN"],
        }
    }

    fn token_names(self) -> &'static str {
        match self {
            Provider::GitHub => "MINICI_GITHUB_TOKEN, GITHUB_TOKEN or GH_TOKEN",
            Provider::GitLab => "MINICI_GITLAB_TOKEN or GITLAB_TOKEN",
        }
    }
}

fn die(msg: &str) -> ! {
    eprintln!("minici apply: {}", msg);
    std::process::exit(2)
}

fn flag_value(rest: &[String], i: &mut usize, flag: &str) -> String {
    *i += 1;
    match rest.get(*i) {
        Some(v) => v.clone(),
        None => die(&format!("{} needs a value", flag)),
    }
}

/// `45m`, `90s`, `2h`, or a bare number of minutes.
pub fn parse_duration(raw: &str) -> Option<Duration> {
    let s = raw.trim();
    let last = s.chars().last()?;
    let (digits, unit) = match last {
        's' => (&s[..s.len() - 1], 1),
        'm' => (&s[..s.len() - 1], 60),
        'h' => (&s[..s.len() - 1], 3600),
        c if c.is_ascii_digit() => (s, 60),
        _ => return None,
    };
    let n: u64 = digits.parse().ok()?;
    Some(Duration::from_secs(n * unit))
}

/// `minici apply [--op shrink|accelerate|migrate] [--to TARGET] [--allow-near] [--path P]
/// [--trial] [--trial-timeout 45m] [--runs N] [--poll-secs N]`
pub fn run_apply_command(rest: &[String]) {
    let mut opts = TrialOpts {
        path: PathBuf::from("."),
        op: "shrink".to_string(),
        target: String::new(),
        allow_near: false,
        trial: false,
        timeout: parse_duration("45m").unwrap_or_default(),
        runs: 10,
        poll: Duration::from_secs(30),
    };
    let mut target: Option<String> = None;
    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--path" | "--repo" => opts.path = PathBuf::from(flag_value(rest, &mut i, "--path")),
            "--op" | "--mode" => opts.op = flag_value(rest, &mut i, "--op"),
            "--to" | "--target" => target = Some(flag_value(rest, &mut i, "--to")),
            "--allow-near" => opts.allow_near = true,
            "--trial" => opts.trial = true,
            "--trial-timeout" => {
                let v = flag_value(rest, &mut i, "--trial-timeout");
                opts.timeout = parse_duration(&v)
                    .unwrap_or_else(|| die("--trial-timeout wants e.g. 45m, 90s, 2h"));
            }
            "--runs" => {
                let v = flag_value(rest, &mut i, "--runs");
                opts.runs = v.parse().unwrap_or_else(|_| die("--runs wants a number"));
            }
            "--poll-secs" => {
                let v = flag_value(rest, &mut i, "--poll-secs");
                opts.poll = Duration::from_secs(
                    v.parse()
                        .unwrap_or_else(|_| die("--poll-secs wants a number")),
                );
            }
            other => die(&format!("unknown flag '{}'", other)),
        }
        i += 1;
    }
    if !matches!(opts.op.as_str(), "shrink" | "accelerate" | "migrate") {
        die("--op must be shrink, accelerate or migrate");
    }
    opts.target = target.unwrap_or_else(|| {
        if opts.op == "accelerate" {
            "rust-everywhere".to_string()
        } else {
            "arm64".to_string()
        }
    });

    if !opts.trial {
        let receipt = run_edits(&opts);
        println!("{}", receipt.render_table());
        return;
    }
    let cli = TrialCli {
        from_env: true,
        ..Default::default()
    };
    std::process::exit(run_trial(&opts, &cli));
}

/// Apply the optimizer edits to the working tree (the same call `shrink|accelerate|migrate --apply` makes).
fn run_edits(opts: &TrialOpts) -> OptimizationReceipt {
    let accelerate = opts.op == "accelerate";
    optimizer::run_surgical_optimizer_with_opts(
        &opts.path,
        &opts.op,
        &opts.target,
        true,
        MigrateOptions {
            rust_tools: accelerate,
            rust_everywhere: accelerate,
            allow_near: opts.allow_near,
            ..Default::default()
        },
    )
}

/// Runs the trial and returns the process exit code: 0 PASS, 1 FAIL or refused, 2 timeout.
pub fn run_trial(opts: &TrialOpts, cli: &TrialCli) -> i32 {
    let repo = opts.path.as_path();
    let (current, start_sha) = match (
        git_trim(repo, &["rev-parse", "--abbrev-ref", "HEAD"]),
        git_trim(repo, &["rev-parse", "HEAD"]),
    ) {
        (Ok(c), Ok(s)) => (c, s),
        _ => {
            eprintln!(
                "trial refused: {} is not a git repository with a commit",
                repo.display()
            );
            return 1;
        }
    };
    let default = default_branch(repo);
    let pre_dirty = porcelain_paths(repo);
    if current == default && !pre_dirty.is_empty() {
        eprintln!(
            "trial refused: `{}` is the default branch and has uncommitted changes. Commit or stash them on a feature branch first.",
            default
        );
        return 1;
    }
    let origin = git_trim(repo, &["remote", "get-url", "origin"]).unwrap_or_default();
    let provider = detect_provider(&origin, repo);
    let token = if cli.from_env {
        crate::permissions::discover_provider_token_with_consent(
            provider.name(),
            false,
            "minici apply --trial",
        )
    } else {
        cli.token.clone()
    };
    let bin = cli
        .bin
        .clone()
        .unwrap_or_else(|| provider.cli().to_string());
    let short = git_trim(repo, &["rev-parse", "--short=7", "HEAD"]).unwrap_or_default();
    let branch = format!("minici/try-{}", short);
    let cli_ok = Command::new(&bin)
        .arg("--version")
        .output()
        .map_or(false, |o| o.status.success());
    let token = match token {
        Some(t) if cli_ok => t,
        _ => {
            print_not_started(opts, provider, &bin, cli_ok, &branch, &default);
            return 0;
        }
    };
    if git_trim(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{}", branch),
        ],
    )
    .is_ok()
    {
        eprintln!("trial refused: branch {} already exists", branch);
        return 1;
    }
    // Returning to a detached HEAD must use the commit, not the literal name "HEAD".
    let return_to = if current == "HEAD" {
        start_sha.clone()
    } else {
        current.clone()
    };

    if let Err(e) = git(repo, &["checkout", "-q", "-b", &branch]) {
        eprintln!("trial refused: could not create {}: {}", branch, e);
        return 1;
    }
    let receipt = run_edits(opts);
    if receipt.edits.is_empty() {
        let _ = git(repo, &["checkout", "-q", &return_to]);
        let _ = git(repo, &["branch", "-D", &branch]);
        println!(
            "no applied edits for `{}` on this repo; nothing to trial",
            opts.op
        );
        println!("trial not started");
        return 0;
    }

    // Stage the files the optimizer edited, plus any file it created. Pre-existing dirty files are
    // left alone unless the optimizer edited them.
    let mut to_stage: BTreeSet<String> = receipt
        .edits
        .iter()
        .map(|e| e.workflow_file.clone())
        .collect();
    to_stage.extend(porcelain_paths(repo).difference(&pre_dirty).cloned());
    let title = format!("minici trial: {}", summary_of(&receipt, &opts.op));
    let head_sha = match commit_and_push(repo, &to_stage, &title, &branch, &default) {
        Ok(sha) => sha,
        Err(e) => {
            eprintln!("trial failed before the PR: {}", redact(&e, &token));
            let _ = git(repo, &["checkout", "-q", &return_to]);
            return 1;
        }
    };

    let body = pr_body(&receipt, opts, &default);
    let pr_out = cli_run(
        &bin,
        repo,
        &token,
        provider,
        &pr_create_args(provider, &branch, &default, &title, &body),
    );
    let pr_url = match pr_out {
        Ok(out) => out
            .lines()
            .rev()
            .find(|l| l.contains("http"))
            .unwrap_or("")
            .trim()
            .to_string(),
        Err(e) => {
            eprintln!("trial failed at PR/MR creation: {}", redact(&e, &token));
            let _ = git(repo, &["checkout", "-q", &return_to]);
            return 1;
        }
    };
    println!("draft opened: {}", pr_url);

    let code = wait_and_report(
        opts, provider, &bin, &token, &branch, &default, &head_sha, &pr_url, &receipt,
    );
    let _ = git(repo, &["checkout", "-q", &return_to]);
    code
}

/// Commits only `files` on the trial branch and pushes it. Returns the pushed commit sha.
fn commit_and_push(
    repo: &Path,
    files: &BTreeSet<String>,
    title: &str,
    branch: &str,
    default: &str,
) -> Result<String, String> {
    if branch == default {
        return Err("refusing to push the default branch".to_string());
    }
    let mut add_args: Vec<&str> = vec!["add", "--"];
    add_args.extend(files.iter().map(String::as_str));
    git(repo, &add_args)?;
    git(repo, &["commit", "-q", "-m", title, "-m", CO_AUTHOR])?;
    let head = git_trim(repo, &["rev-parse", "HEAD"])?;
    git(repo, &["push", "-q", "-u", "origin", branch])?;
    Ok(head)
}

#[allow(clippy::too_many_arguments)]
fn wait_and_report(
    opts: &TrialOpts,
    provider: Provider,
    bin: &str,
    token: &str,
    branch: &str,
    default: &str,
    head_sha: &str,
    pr_url: &str,
    receipt: &OptimizationReceipt,
) -> i32 {
    let repo = opts.path.as_path();
    let started = Instant::now();
    let run = loop {
        match find_trial_run(repo, bin, token, provider, branch, head_sha) {
            Ok(Some(run)) if run.completed => break run,
            Ok(_) => {}
            Err(e) => {
                eprintln!("could not read CI runs: {}", redact(&e, token));
                return 1;
            }
        }
        if started.elapsed() >= opts.timeout {
            println!(
                "minici trial: TIMEOUT after {}s waiting for CI on {} (draft: {})",
                opts.timeout.as_secs(),
                branch,
                pr_url
            );
            return 2;
        }
        std::thread::sleep(opts.poll);
    };

    let trial_min = billed_minutes(repo, bin, token, provider, &run.id).unwrap_or(0.0);
    let recent =
        recent_completed_runs(repo, bin, token, provider, default, opts.runs).unwrap_or_default();
    let mut before_total = 0.0;
    for id in &recent {
        before_total += billed_minutes(repo, bin, token, provider, id).unwrap_or(0.0);
    }
    let before_n = recent.len();
    let before_mean = if before_n > 0 {
        before_total / before_n as f64
    } else {
        0.0
    };
    let delta = trial_min - before_mean;
    let pct = if before_mean > 0.0 {
        delta / before_mean * 100.0
    } else {
        0.0
    };
    let passed = run.success;

    println!("minici trial: {}", if passed { "PASS" } else { "FAIL" });
    println!("  draft        : {}", pr_url);
    println!(
        "  CI run       : {} {} on {}",
        run.id, run.conclusion, branch
    );
    println!(
        "  billed before: {:.1} min over {} {} run(s), {:.1} min/run",
        before_total, before_n, default, before_mean
    );
    println!(
        "  billed after : {:.1} min (trial run), {:+.1} min/run ({:+.1}%)",
        trial_min, delta, pct
    );
    println!("  billing basis: {}", billing_basis(provider));
    println!(
        "  savings      : ${:.2}/mo, {}",
        receipt.in_place_shrink_monthly_savings_usd, receipt.savings_basis
    );
    if passed {
        0
    } else {
        1
    }
}

fn billing_basis(provider: Provider) -> &'static str {
    match provider {
        Provider::GitHub => {
            "GitHub timing API, billable ms x OS multiplier (Linux 1x, Windows 2x, macOS 10x)"
        }
        Provider::GitLab => {
            "pipeline duration (approximates GitLab compute minutes at cost factor 1)"
        }
    }
}

fn print_not_started(
    opts: &TrialOpts,
    provider: Provider,
    bin: &str,
    cli_ok: bool,
    branch: &str,
    default: &str,
) {
    let mut missing = Vec::new();
    if !cli_ok {
        missing.push(format!("`{}` CLI not found on PATH", bin));
    }
    missing.push(format!("no write token (set {})", provider.token_names()));
    println!("trial not started: {}", missing.join("; "));
    println!("Commands the trial would run:");
    println!("  git checkout -b {}", branch);
    println!(
        "  minici apply --op {} --to {}{}",
        opts.op,
        opts.target,
        if opts.allow_near { " --allow-near" } else { "" }
    );
    println!("  git add -- <edited files>");
    println!(
        "  git commit -m \"minici trial: <summary>\" -m \"{}\"",
        CO_AUTHOR
    );
    println!("  git push -u origin {}", branch);
    match provider {
        Provider::GitHub => {
            println!("  gh pr create --draft --base {} --head {} --title \"minici trial: <summary>\" --body <body>", default, branch);
            println!(
                "  gh run list --branch {} --limit 10 --json databaseId,headSha,status,conclusion",
                branch
            );
            println!("  gh api repos/{{owner}}/{{repo}}/actions/runs/<id>/timing");
            println!(
                "  gh run list --branch {} --limit {} --json databaseId,status,conclusion",
                default, opts.runs
            );
        }
        Provider::GitLab => {
            println!("  glab mr create --draft --source-branch {} --target-branch {} --title \"minici trial: <summary>\" --description <body> --yes", branch, default);
            println!(
                "  glab api \"projects/:id/pipelines?ref={}&per_page=5\"",
                branch
            );
            println!(
                "  glab api \"projects/:id/pipelines?ref={}&per_page={}\"",
                default, opts.runs
            );
        }
    }
    println!("trial not started");
}

struct TrialRun {
    id: String,
    completed: bool,
    success: bool,
    conclusion: String,
}

fn find_trial_run(
    repo: &Path,
    bin: &str,
    token: &str,
    provider: Provider,
    branch: &str,
    head_sha: &str,
) -> Result<Option<TrialRun>, String> {
    let raw = match provider {
        Provider::GitHub => cli_run(
            bin,
            repo,
            token,
            provider,
            &[
                "run",
                "list",
                "--branch",
                branch,
                "--limit",
                "10",
                "--json",
                "databaseId,headSha,status,conclusion",
            ],
        )?,
        Provider::GitLab => cli_run(
            bin,
            repo,
            token,
            provider,
            &[
                "api",
                &format!("projects/:id/pipelines?ref={}&per_page=5", branch),
            ],
        )?,
    };
    let runs = parse_json(&raw).ok_or("CI listing was not JSON")?;
    let found = runs
        .items()
        .iter()
        .find(|r| r.get("sha").or(r.get("headSha")).and_then(Json::as_str) == Some(head_sha));
    Ok(found.map(|r| match provider {
        Provider::GitHub => {
            let status = r.get("status").and_then(Json::as_str).unwrap_or("");
            let conclusion = r
                .get("conclusion")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            TrialRun {
                id: id_text(r.get("databaseId")),
                completed: status == "completed",
                success: conclusion == "success",
                conclusion,
            }
        }
        Provider::GitLab => {
            let status = r
                .get("status")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            TrialRun {
                id: id_text(r.get("id")),
                completed: matches!(
                    status.as_str(),
                    "success" | "failed" | "canceled" | "skipped"
                ),
                success: status == "success",
                conclusion: status,
            }
        }
    }))
}

/// Completed run ids on `branch`, newest first, at most `n`.
fn recent_completed_runs(
    repo: &Path,
    bin: &str,
    token: &str,
    provider: Provider,
    branch: &str,
    n: usize,
) -> Result<Vec<String>, String> {
    let raw = match provider {
        Provider::GitHub => cli_run(
            bin,
            repo,
            token,
            provider,
            &[
                "run",
                "list",
                "--branch",
                branch,
                "--limit",
                &n.to_string(),
                "--json",
                "databaseId,status,conclusion",
            ],
        )?,
        Provider::GitLab => cli_run(
            bin,
            repo,
            token,
            provider,
            &[
                "api",
                &format!("projects/:id/pipelines?ref={}&per_page={}", branch, n),
            ],
        )?,
    };
    let runs = parse_json(&raw).ok_or("run listing was not JSON")?;
    Ok(runs
        .items()
        .iter()
        .filter(|r| match provider {
            Provider::GitHub => r.get("status").and_then(Json::as_str) == Some("completed"),
            Provider::GitLab => matches!(
                r.get("status").and_then(Json::as_str),
                Some("success" | "failed" | "canceled" | "skipped")
            ),
        })
        .map(|r| {
            id_text(r.get(if provider == Provider::GitHub {
                "databaseId"
            } else {
                "id"
            }))
        })
        .take(n)
        .collect())
}

/// Billed minutes for one run. GitHub: billable ms per OS times its multiplier. GitLab: pipeline duration.
fn billed_minutes(
    repo: &Path,
    bin: &str,
    token: &str,
    provider: Provider,
    run_id: &str,
) -> Result<f64, String> {
    match provider {
        Provider::GitHub => {
            let raw = cli_run(
                bin,
                repo,
                token,
                provider,
                &[
                    "api",
                    &format!("repos/{{owner}}/{{repo}}/actions/runs/{}/timing", run_id),
                ],
            )?;
            let timing = parse_json(&raw).ok_or("timing was not JSON")?;
            Ok(match timing.get("billable") {
                Some(Json::Obj(per_os)) => {
                    per_os
                        .iter()
                        .map(|(os, v)| {
                            v.get("total_ms").and_then(Json::as_f64).unwrap_or(0.0)
                                * github_multiplier(os)
                        })
                        .sum::<f64>()
                        / 60_000.0
                }
                _ => 0.0,
            })
        }
        Provider::GitLab => {
            let raw = cli_run(
                bin,
                repo,
                token,
                provider,
                &["api", &format!("projects/:id/pipelines/{}", run_id)],
            )?;
            let pipe = parse_json(&raw).ok_or("pipeline was not JSON")?;
            Ok(pipe.get("duration").and_then(Json::as_f64).unwrap_or(0.0) / 60.0)
        }
    }
}

fn github_multiplier(os: &str) -> f64 {
    match os {
        "MACOS" => 10.0,
        "WINDOWS" => 2.0,
        _ => 1.0,
    }
}

fn pr_create_args<'a>(
    provider: Provider,
    branch: &'a str,
    default: &'a str,
    title: &'a str,
    body: &'a str,
) -> Vec<&'a str> {
    match provider {
        Provider::GitHub => vec![
            "pr", "create", "--draft", "--base", default, "--head", branch, "--title", title,
            "--body", body,
        ],
        Provider::GitLab => vec![
            "mr",
            "create",
            "--draft",
            "--source-branch",
            branch,
            "--target-branch",
            default,
            "--title",
            title,
            "--description",
            body,
            "--yes",
        ],
    }
}

fn pr_body(r: &OptimizationReceipt, opts: &TrialOpts, default: &str) -> String {
    let mut b = format!(
        "Automated trial from `minici apply --trial` (op `{}`, target `{}`). Default branch `{}` is not modified.\n\nEdits:\n",
        opts.op, opts.target, default
    );
    for e in r.edits.iter().take(50) {
        b.push_str(&format!(
            "- `{}` {}:L{} {}\n",
            e.rule_id, e.workflow_file, e.line_number, e.description
        ));
    }
    b.push_str(&format!(
        "\nEstimated monthly savings: ${:.2} ({})\n\n{}\n",
        r.in_place_shrink_monthly_savings_usd, r.savings_basis, PR_FOOTER
    ));
    b
}

fn summary_of(r: &OptimizationReceipt, op: &str) -> String {
    let files: BTreeSet<&str> = r.edits.iter().map(|e| e.workflow_file.as_str()).collect();
    format!(
        "{} {} edit(s) in {} file(s)",
        op,
        r.edits.len(),
        files.len()
    )
}

/// Provider from the origin host; falls back to the workflow files present in the repo.
pub fn detect_provider(origin: &str, repo: &Path) -> Provider {
    if origin.contains("gitlab") {
        Provider::GitLab
    } else if origin.contains("github") {
        Provider::GitHub
    } else if repo.join(".gitlab-ci.yml").exists() && !repo.join(".github").exists() {
        Provider::GitLab
    } else {
        Provider::GitHub
    }
}

fn default_branch(repo: &Path) -> String {
    if let Ok(s) = git_trim(
        repo,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    ) {
        if let Some(b) = s.strip_prefix("origin/") {
            return b.to_string();
        }
    }
    if git_trim(
        repo,
        &["rev-parse", "--verify", "--quiet", "refs/heads/main"],
    )
    .is_ok()
    {
        "main".to_string()
    } else {
        "master".to_string()
    }
}

/// Changed paths from `git status --porcelain`. Renames report the new path.
fn porcelain_paths(repo: &Path) -> BTreeSet<String> {
    git(repo, &["status", "--porcelain", "--untracked-files=all"])
        .unwrap_or_default()
        .lines()
        .filter(|l| l.len() > 3)
        .map(|l| {
            let p = &l[3..];
            p.rsplit(" -> ")
                .next()
                .unwrap_or(p)
                .trim_matches('"')
                .to_string()
        })
        .collect()
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("git: {}", e))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "git {} failed: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn git_trim(repo: &Path, args: &[&str]) -> Result<String, String> {
    git(repo, args).map(|s| s.trim().to_string())
}

/// Runs the provider CLI with the write token passed through the child's env (never in argv).
fn cli_run(
    bin: &str,
    repo: &Path,
    token: &str,
    provider: Provider,
    args: &[&str],
) -> Result<String, String> {
    let mut cmd = Command::new(bin);
    cmd.current_dir(repo)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0");
    for var in provider.token_env() {
        cmd.env(var, token);
    }
    let out = cmd.output().map_err(|e| format!("{}: {}", bin, e))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "{} {} failed: {}",
            bin,
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn redact(text: &str, token: &str) -> String {
    if token.is_empty() {
        text.to_string()
    } else {
        text.replace(token, "[REDACTED]")
    }
}

fn id_text(v: Option<&Json>) -> String {
    v.and_then(Json::as_f64)
        .map(|n| format!("{}", n as u64))
        .unwrap_or_default()
}

/// Minimal JSON value for `gh`/`glab` output. The crate has no JSON dependency.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(kv) => kv.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self {
            Some(s)
        } else {
            None
        }
    }

    fn as_f64(&self) -> Option<f64> {
        if let Json::Num(n) = self {
            Some(*n)
        } else {
            None
        }
    }

    fn items(&self) -> &[Json] {
        if let Json::Arr(v) = self {
            v
        } else {
            &[]
        }
    }
}

pub fn parse_json(src: &str) -> Option<Json> {
    let mut p = JsonParser {
        s: src.as_bytes(),
        i: 0,
    };
    let v = p.value()?;
    p.skip_ws();
    if p.i == p.s.len() {
        Some(v)
    } else {
        None
    }
}

struct JsonParser<'a> {
    s: &'a [u8],
    i: usize,
}

impl JsonParser<'_> {
    fn skip_ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn eat(&mut self, lit: &str) -> bool {
        if self.s[self.i..].starts_with(lit.as_bytes()) {
            self.i += lit.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> Option<Json> {
        self.skip_ws();
        match *self.s.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut kv = Vec::new();
                self.skip_ws();
                if self.eat("}") {
                    return Some(Json::Obj(kv));
                }
                loop {
                    self.skip_ws();
                    let k = self.string()?;
                    self.skip_ws();
                    if !self.eat(":") {
                        return None;
                    }
                    kv.push((k, self.value()?));
                    self.skip_ws();
                    if self.eat(",") {
                        continue;
                    }
                    return if self.eat("}") {
                        Some(Json::Obj(kv))
                    } else {
                        None
                    };
                }
            }
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.eat("]") {
                    return Some(Json::Arr(items));
                }
                loop {
                    items.push(self.value()?);
                    self.skip_ws();
                    if self.eat(",") {
                        continue;
                    }
                    return if self.eat("]") {
                        Some(Json::Arr(items))
                    } else {
                        None
                    };
                }
            }
            b'"' => self.string().map(Json::Str),
            b't' => self.eat("true").then_some(Json::Bool(true)),
            b'f' => self.eat("false").then_some(Json::Bool(false)),
            b'n' => self.eat("null").then_some(Json::Null),
            _ => self.number(),
        }
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat("\"") {
            return None;
        }
        let mut out = String::new();
        loop {
            let c = *self.s.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return Some(out),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'n' => out.push('\n'),
                        b't' => out.push('\t'),
                        b'r' => out.push('\r'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'u' => {
                            let hex = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
                            self.i += 4;
                            out.push(
                                char::from_u32(u32::from_str_radix(hex, 16).ok()?)
                                    .unwrap_or('\u{FFFD}'),
                            );
                        }
                        other => out.push(other as char),
                    }
                }
                _ => {
                    // Multi-byte UTF-8: copy the whole code point.
                    let start = self.i - 1;
                    let mut end = self.i;
                    while end < self.s.len() && (self.s[end] & 0xC0) == 0x80 {
                        end += 1;
                    }
                    out.push_str(std::str::from_utf8(&self.s[start..end]).ok()?);
                    self.i = end;
                }
            }
        }
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.i;
        while self.i < self.s.len()
            && matches!(
                self.s[self.i],
                b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'
            )
        {
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i])
            .ok()?
            .parse::<f64>()
            .ok()
            .map(Json::Num)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    const GH_WF: &str = "name: ci\non:\n  push:\n    branches: [main]\n  pull_request:\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: make test\n";
    const ARM_WF: &str = "name: ci\non: [push]\njobs:\n  t:\n    runs-on: ubuntu-24.04-arm\n    timeout-minutes: 10\n    steps:\n      - uses: actions/checkout@v4\n      - run: make test\n";
    const GL_CI: &str = "stages: [test]\ntest:\n  stage: test\n  script:\n    - make test\n";
    const TOKEN: &str = "fake-token-for-tests";

    fn git_ok(dir: &Path, args: &[&str]) {
        let st = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .unwrap();
        assert!(st.success(), "git {:?} failed", args);
    }

    fn git_out(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-c")
            .arg("safe.bareRepository=all")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// Work clone plus a bare `origin` on local disk, with `files` committed on `main`.
    /// Nothing is pushed anywhere but this temp directory.
    fn fixture(tag: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("minici-trial-test-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let bare = root.join("origin.git");
        let work = root.join("work");
        fs::create_dir_all(&work).unwrap();
        Command::new("git")
            .args(["init", "-q", "--bare", "-b", "main"])
            .arg(&bare)
            .status()
            .unwrap();
        Command::new("git")
            .args(["init", "-q", "-b", "main"])
            .arg(&work)
            .status()
            .unwrap();
        git_ok(
            &work,
            &["config", "user.email", "trial-test@example.invalid"],
        );
        git_ok(&work, &["config", "user.name", "trial test"]);
        git_ok(&work, &["remote", "add", "origin", bare.to_str().unwrap()]);
        for (rel, body) in files {
            let p = work.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, body).unwrap();
        }
        git_ok(&work, &["add", "-A"]);
        git_ok(&work, &["commit", "-q", "-m", "init"]);
        git_ok(&work, &["push", "-q", "-u", "origin", "main"]);
        git_ok(&work, &["remote", "set-head", "origin", "main"]);
        (work, bare)
    }

    fn write_script(dir: &Path, name: &str, body: &str) -> String {
        fs::create_dir_all(dir).unwrap();
        let p = dir.join(name);
        fs::write(&p, body).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p.to_string_lossy().into_owned()
    }

    /// Fake `gh`: records each call to `log`, reports the trial run for HEAD with `status`/`conclusion`,
    /// and returns canned billing for run 101 (default branch, 20 min), 102 (5 min) and 555 (trial, 3 min).
    fn fake_gh(dir: &Path, log: &Path, status: &str, conclusion: &str) -> String {
        let script = format!(
            r#"#!/bin/sh
echo "$*" >> '{log}'
case "$1" in
  --version) echo "gh fake 0.0.0" ;;
  pr) echo "https://example.invalid/owner/repo/pull/7" ;;
  run) case "$*" in
         *"--branch minici/try-"*) printf '[{{"databaseId":555,"headSha":"%s","status":"{status}","conclusion":"{conclusion}"}}]' "$(git rev-parse HEAD)" ;;
         *) printf '[{{"databaseId":101,"status":"completed","conclusion":"success"}},{{"databaseId":102,"status":"completed","conclusion":"failure"}}]' ;;
       esac ;;
  api) case "$2" in
         *runs/555/timing*) printf '{{"billable":{{"UBUNTU":{{"total_ms":180000,"jobs":3}}}}}}' ;;
         *runs/101/timing*) printf '{{"billable":{{"UBUNTU":{{"total_ms":600000,"jobs":2}},"MACOS":{{"total_ms":60000,"jobs":1}}}}}}' ;;
         *) printf '{{"billable":{{"UBUNTU":{{"total_ms":300000,"jobs":2}}}}}}' ;;
       esac ;;
  *) echo "fake gh: unexpected $*" >&2; exit 9 ;;
esac
"#,
            log = log.display(),
            status = status,
            conclusion = conclusion
        );
        write_script(dir, "gh", &script)
    }

    /// Fake `glab`: GitLab pipelines for the trial (900, 3 min) and the default branch (800: 10 min, 801: 5 min).
    fn fake_glab(dir: &Path, log: &Path) -> String {
        let script = format!(
            r#"#!/bin/sh
echo "$*" >> '{log}'
case "$1" in
  --version) echo "glab fake 0.0.0" ;;
  mr) echo "https://example.invalid/owner/repo/-/merge_requests/7" ;;
  api) case "$2" in
         *"ref=minici/try-"*) printf '[{{"id":900,"sha":"%s","status":"success"}}]' "$(git rev-parse HEAD)" ;;
         *"ref=main"*) printf '[{{"id":800,"status":"success"}},{{"id":801,"status":"failed"}}]' ;;
         *"pipelines/900"*) printf '{{"id":900,"duration":180}}' ;;
         *"pipelines/800"*) printf '{{"id":800,"duration":600}}' ;;
         *"pipelines/801"*) printf '{{"id":801,"duration":300}}' ;;
         *) echo "fake glab: unexpected api $2" >&2; exit 9 ;;
       esac ;;
  *) echo "fake glab: unexpected $*" >&2; exit 9 ;;
esac
"#,
            log = log.display()
        );
        write_script(dir, "glab", &script)
    }

    fn opts(repo: &Path, op: &str, target: &str, trial: bool, timeout: Duration) -> TrialOpts {
        TrialOpts {
            path: repo.to_path_buf(),
            op: op.to_string(),
            target: target.to_string(),
            allow_near: false,
            trial,
            timeout,
            runs: 10,
            poll: Duration::ZERO,
        }
    }

    fn cli_with(bin: &str, token: Option<&str>) -> TrialCli {
        TrialCli {
            bin: Some(bin.to_string()),
            token: token.map(str::to_string),
            from_env: false,
        }
    }

    fn trial_branches(repo: &Path) -> String {
        git_out(repo, &["branch", "--list", "minici/try-*"])
    }

    #[test]
    fn trial_github_pushes_only_trial_branch_opens_draft_and_reports_minutes() {
        let (work, bare) = fixture("gh-happy", &[(".github/workflows/ci.yml", GH_WF)]);
        let root = work.parent().unwrap().to_path_buf();
        let log = root.join("gh.log");
        let bin = fake_gh(&root.join("bin"), &log, "completed", "success");
        let main_before = git_out(&bare, &["rev-parse", "main"]);

        let code = run_trial(
            &opts(&work, "shrink", "arm64", true, Duration::from_secs(5)),
            &cli_with(&bin, Some(TOKEN)),
        );
        assert_eq!(code, 0);

        // Default branch untouched on origin, and we are back on it locally.
        assert_eq!(git_out(&bare, &["rev-parse", "main"]), main_before);
        assert_eq!(
            git_out(&work, &["rev-parse", "--abbrev-ref", "HEAD"]),
            "main"
        );
        // The trial branch was pushed to the local bare origin (not GitHub) with the co-author trailer.
        let pushed = git_out(
            &bare,
            &[
                "for-each-ref",
                "--format=%(refname:short)",
                "refs/heads/minici/try-*",
            ],
        );
        assert!(pushed.starts_with("minici/try-"), "{}", pushed);
        let msg = git_out(&bare, &["log", "-1", "--format=%B", &pushed]);
        assert!(msg.contains("minici trial: shrink"), "{}", msg);
        assert!(msg.contains(CO_AUTHOR), "{}", msg);

        let calls = fs::read_to_string(&log).unwrap();
        assert!(
            calls.contains("pr create --draft --base main --head minici/try-"),
            "{}",
            calls
        );
        assert!(calls.contains("--title minici trial: shrink"), "{}", calls);
        assert!(calls.contains(PR_FOOTER), "{}", calls);
        assert!(!calls.contains(TOKEN), "token leaked into argv log");
        assert!(calls.contains("run list --branch minici/try-"), "{}", calls);
        assert!(calls.contains("actions/runs/555/timing"), "{}", calls);
    }

    #[test]
    fn trial_refuses_dirty_default_branch_and_creates_nothing() {
        let (work, _bare) = fixture("gh-dirty", &[(".github/workflows/ci.yml", GH_WF)]);
        let root = work.parent().unwrap().to_path_buf();
        let bin = fake_gh(
            &root.join("bin"),
            &root.join("gh.log"),
            "completed",
            "success",
        );
        fs::write(work.join("scratch.txt"), "uncommitted").unwrap();

        let code = run_trial(
            &opts(&work, "shrink", "arm64", true, Duration::from_secs(5)),
            &cli_with(&bin, Some(TOKEN)),
        );
        assert_eq!(code, 1);
        assert_eq!(trial_branches(&work), "");
        assert_eq!(
            git_out(&work, &["rev-parse", "--abbrev-ref", "HEAD"]),
            "main"
        );
    }

    #[test]
    fn trial_not_started_without_cli_or_token_creates_nothing() {
        let (work, _bare) = fixture("nostart", &[(".github/workflows/ci.yml", GH_WF)]);
        let root = work.parent().unwrap().to_path_buf();
        let bin = fake_gh(
            &root.join("bin"),
            &root.join("gh.log"),
            "completed",
            "success",
        );
        // Missing CLI.
        assert_eq!(
            run_trial(
                &opts(&work, "shrink", "arm64", true, Duration::from_secs(5)),
                &cli_with("/nonexistent/gh-for-test", Some(TOKEN))
            ),
            0
        );
        // CLI present, no token.
        assert_eq!(
            run_trial(
                &opts(&work, "shrink", "arm64", true, Duration::from_secs(5)),
                &cli_with(&bin, None)
            ),
            0
        );
        assert_eq!(trial_branches(&work), "");
        // Only the `--version` probe ran; no PR, run listing or API call without a token.
        let calls = fs::read_to_string(root.join("gh.log")).unwrap_or_default();
        assert_eq!(calls.trim(), "--version", "{}", calls);
    }

    #[test]
    fn trial_with_no_applied_edits_removes_its_branch() {
        let (work, _bare) = fixture("noedit", &[(".github/workflows/ci.yml", ARM_WF)]);
        let root = work.parent().unwrap().to_path_buf();
        let bin = fake_gh(
            &root.join("bin"),
            &root.join("gh.log"),
            "completed",
            "success",
        );
        let code = run_trial(
            &opts(
                &work,
                "migrate",
                "github-arm64",
                true,
                Duration::from_secs(5),
            ),
            &cli_with(&bin, Some(TOKEN)),
        );
        assert_eq!(code, 0);
        assert_eq!(trial_branches(&work), "");
        assert_eq!(
            git_out(&work, &["rev-parse", "--abbrev-ref", "HEAD"]),
            "main"
        );
    }

    #[test]
    fn trial_exit_codes_for_failed_and_timed_out_ci() {
        let (work, _bare) = fixture("gh-fail", &[(".github/workflows/ci.yml", GH_WF)]);
        let root = work.parent().unwrap().to_path_buf();
        let bin = fake_gh(
            &root.join("bin"),
            &root.join("gh.log"),
            "completed",
            "failure",
        );
        let code = run_trial(
            &opts(&work, "shrink", "arm64", true, Duration::from_secs(5)),
            &cli_with(&bin, Some(TOKEN)),
        );
        assert_eq!(code, 1);

        let (work2, _bare2) = fixture("gh-timeout", &[(".github/workflows/ci.yml", GH_WF)]);
        let root2 = work2.parent().unwrap().to_path_buf();
        let bin2 = fake_gh(&root2.join("bin"), &root2.join("gh.log"), "in_progress", "");
        let code2 = run_trial(
            &opts(&work2, "shrink", "arm64", true, Duration::ZERO),
            &cli_with(&bin2, Some(TOKEN)),
        );
        assert_eq!(code2, 2);
    }

    #[test]
    fn trial_gitlab_uses_glab_mr_and_pipeline_minutes() {
        let (work, _bare) = fixture("gl", &[(".gitlab-ci.yml", GL_CI)]);
        let root = work.parent().unwrap().to_path_buf();
        let log = root.join("glab.log");
        let bin = fake_glab(&root.join("bin"), &log);
        let code = run_trial(
            &opts(&work, "shrink", "arm64", true, Duration::from_secs(5)),
            &cli_with(&bin, Some(TOKEN)),
        );
        assert_eq!(code, 0);
        let calls = fs::read_to_string(&log).unwrap();
        assert!(
            calls.contains("mr create --draft --source-branch minici/try-"),
            "{}",
            calls
        );
        assert!(calls.contains("--target-branch main"), "{}", calls);
        assert!(calls.contains("--yes"), "{}", calls);
        assert!(calls.contains("pipelines/900"), "{}", calls);
    }

    #[test]
    fn json_parser_handles_nested_objects_and_escapes() {
        let j = parse_json(r#"{"billable":{"UBUNTU":{"total_ms":5,"jobs":1}},"s":"a\"b\u00e9","n":null,"a":[true,-1.5e1]}"#).unwrap();
        let ubuntu = j
            .get("billable")
            .and_then(|b| b.get("UBUNTU"))
            .and_then(|u| u.get("total_ms"))
            .and_then(Json::as_f64);
        assert_eq!(ubuntu, Some(5.0));
        assert_eq!(j.get("s").and_then(Json::as_str), Some("a\"bé"));
        assert_eq!(j.get("n"), Some(&Json::Null));
        assert!(parse_json("{\"a\":1} trailing").is_none());
        assert!(parse_json("[1,2").is_none());
    }

    #[test]
    fn parse_duration_units_and_detect_provider() {
        assert_eq!(parse_duration("45m"), Some(Duration::from_secs(2700)));
        assert_eq!(parse_duration("90s"), Some(Duration::from_secs(90)));
        assert_eq!(parse_duration("2h"), Some(Duration::from_secs(7200)));
        assert_eq!(parse_duration("10"), Some(Duration::from_secs(600)));
        assert_eq!(parse_duration("soon"), None);
        let dir = std::env::temp_dir();
        assert_eq!(
            detect_provider("git@gitlab.com:o/r.git", &dir),
            Provider::GitLab
        );
        assert_eq!(
            detect_provider("git@github.com:o/r.git", &dir),
            Provider::GitHub
        );
    }
}
