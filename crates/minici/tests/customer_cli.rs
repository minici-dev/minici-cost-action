use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_FIXTURE: AtomicUsize = AtomicUsize::new(0);

struct CustomerRepo {
    path: PathBuf,
}

impl CustomerRepo {
    fn new() -> Self {
        let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("minici_customer_cli_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join(".github/workflows")).unwrap();
        fs::create_dir_all(path.join("home")).unwrap();
        Self { path }
    }

    fn write_workflow(&self, name: &str, body: &str) {
        fs::write(self.path.join(".github/workflows").join(name), body).unwrap();
    }

    fn run(&self, args: &[String]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_minici"))
            .args(args)
            .current_dir(&self.path)
            .env("HOME", self.path.join("home"))
            .env_remove("MINICI_KEY")
            .env_remove("MINICI_CLOUD_KEY")
            .env_remove("MINICI_CLOUD_PRICING_API_KEY")
            .env_remove("MINICI_RATES_URL")
            .env_remove("MINICI_GITHUB_TOKEN")
            .env_remove("MINICI_GITLAB_TOKEN")
            .env_remove("MINICI_CIRCLE_TOKEN")
            .env_remove("MINICI_BITBUCKET_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env_remove("GH_TOKEN")
            .env_remove("GITLAB_TOKEN")
            .env_remove("CIRCLECI_TOKEN")
            .env_remove("BITBUCKET_TOKEN")
            .env_remove("INFRACOST_API_KEY")
            .env_remove("MINICI_IAC_SCANNER_BIN")
            .env_remove("MINICI_CONSENT")
            .env_remove("MINICI_NON_INTERACTIVE")
            .env_remove("MINICI_SYSTEMONE_URL")
            .env_remove("MINICI_JEV_URL")
            .env_remove("JEV_SYSTEMONE_URL")
            .env_remove("TYPESAFE_API_KEY")
            .output()
            .unwrap()
    }

    fn run_with_env(&self, args: &[String], vars: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_minici"));
        command
            .args(args)
            .current_dir(&self.path)
            .env("HOME", self.path.join("home"))
            .env_remove("MINICI_KEY")
            .env_remove("MINICI_CLOUD_KEY")
            .env_remove("MINICI_CLOUD_PRICING_API_KEY")
            .env_remove("MINICI_RATES_URL")
            .env_remove("MINICI_GITHUB_TOKEN")
            .env_remove("MINICI_GITLAB_TOKEN")
            .env_remove("MINICI_CIRCLE_TOKEN")
            .env_remove("MINICI_BITBUCKET_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env_remove("GH_TOKEN")
            .env_remove("GITLAB_TOKEN")
            .env_remove("CIRCLECI_TOKEN")
            .env_remove("BITBUCKET_TOKEN")
            .env_remove("INFRACOST_API_KEY")
            .env_remove("MINICI_IAC_SCANNER_BIN")
            .env_remove("MINICI_CONSENT")
            .env_remove("MINICI_NON_INTERACTIVE")
            .env_remove("MINICI_SYSTEMONE_URL")
            .env_remove("MINICI_JEV_URL")
            .env_remove("JEV_SYSTEMONE_URL")
            .env_remove("TYPESAFE_API_KEY");
        for (name, value) in vars {
            command.env(name, value);
        }
        command.output().unwrap()
    }

    fn run_with_input(&self, args: &[String], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_minici"))
            .args(args)
            .current_dir(&self.path)
            .env("HOME", self.path.join("home"))
            .env_remove("MINICI_KEY")
            .env_remove("MINICI_CLOUD_KEY")
            .env_remove("MINICI_CLOUD_PRICING_API_KEY")
            .env_remove("MINICI_RATES_URL")
            .env_remove("MINICI_GITHUB_TOKEN")
            .env_remove("MINICI_GITLAB_TOKEN")
            .env_remove("MINICI_CIRCLE_TOKEN")
            .env_remove("MINICI_BITBUCKET_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env_remove("GH_TOKEN")
            .env_remove("GITLAB_TOKEN")
            .env_remove("CIRCLECI_TOKEN")
            .env_remove("BITBUCKET_TOKEN")
            .env_remove("INFRACOST_API_KEY")
            .env_remove("MINICI_IAC_SCANNER_BIN")
            .env_remove("MINICI_SYSTEMONE_URL")
            .env_remove("MINICI_JEV_URL")
            .env_remove("JEV_SYSTEMONE_URL")
            .env_remove("TYPESAFE_API_KEY")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }
}

impl Drop for CustomerRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_customer_workflow(repo: &CustomerRepo, file_name: &str, minutes: f64, job_id: &str) {
    repo.write_workflow(
        file_name,
        &format!(
            "name: Customer CI\non: pull_request\njobs:\n  {job_id}:\n    runs-on: ubuntu-latest\n    est-minutes: {minutes}\n    timeout-minutes: 30\n    steps:\n      - uses: actions/checkout@v4\n      - run: cargo test\n"
        ),
    );
}

fn arg(value: impl AsRef<str>) -> String {
    value.as_ref().to_string()
}

fn cli_args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn json_string(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t")
    )
}

fn mcp_tool_call(id: usize, name: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{},"method":"tools/call","params":{{"name":{},"arguments":{}}}}}"#,
        id,
        json_string(name),
        arguments
    )
}

#[cfg(unix)]
fn install_mock_curl(repo: &CustomerRepo) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;

    let bin = repo.path.join("home/mock-bin");
    fs::create_dir_all(&bin).unwrap();
    let args_log = repo.path.join("home/curl-args.txt");
    let headers_log = repo.path.join("home/curl-headers.txt");
    let env_log = repo.path.join("home/curl-env.txt");
    let fake_curl = bin.join("curl");
    fs::write(
        &fake_curl,
        "#!/bin/sh\n\
         printf '%s\\n' \"$@\" > \"$CURL_ARGS_LOG\"\n\
         while IFS= read -r line; do printf '%s\\n' \"$line\" >> \"$CURL_HEADERS_LOG\"; done\n\
         if [ -n \"$INFRACOST_API_KEY\" ] || [ -n \"$MINICI_CLOUD_PRICING_API_KEY\" ]; then printf 'present' > \"$CURL_ENV_LOG\"; else printf 'absent' > \"$CURL_ENV_LOG\"; fi\n\
         printf '%s' '{\"data\":{\"products\":[{\"onDemand\":[{\"USD\":\"0.384\"}],\"spot\":[{\"USD\":\"0.12\"}]}]}}'\n",
    )
    .unwrap();
    let mut permissions = fs::metadata(&fake_curl).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake_curl, permissions).unwrap();
    (bin, args_log, headers_log, env_log)
}

fn assert_cli_cases(repo: &CustomerRepo, cases: Vec<(String, Vec<String>)>) {
    for (name, args) in cases {
        let output = repo.run(&args);
        assert!(
            output.status.success(),
            "CLI regression case '{name}' failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn customer_breakdown_json_reports_known_job_cost_and_writes_report() {
    let repo = CustomerRepo::new();
    write_customer_workflow(&repo, "ci.yml", 1.2, "unit-tests");
    let report_path = repo.path.join("out/customer-report.json");
    let output = repo.run(&[
        arg("breakdown"),
        arg("--path"),
        arg(&repo.path.display().to_string()),
        arg("--format"),
        arg("json"),
        arg("--tier"),
        arg("paid"),
        arg("--prs-per-week"),
        arg("1"),
        arg("--pushes-per-pr"),
        arg("1"),
        arg("--dev-hourly-rate"),
        arg("0"),
        arg("--report"),
        arg(report_path.display().to_string()),
    ]);

    assert!(
        output.status.success(),
        "CLI failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("\"total_workflows\": 1"));
    assert!(stdout.contains("\"total_expanded_matrix_jobs\": 1"));
    assert!(stdout.contains("\"billed_mins_per_run\": 2.00"));
    assert!(stdout.contains("\"gross_compute_cost_per_run_usd\": 0.0120"));
    let report = fs::read_to_string(report_path).unwrap();
    assert!(report.contains("\"total_workflows\": 1"));
    assert!(report.contains("\"gross_compute_cost_per_run_usd\": 0.0120"));
}

#[test]
fn customer_compact_breakdown_and_diff_stay_below_two_kibibytes() {
    let base = CustomerRepo::new();
    let head = CustomerRepo::new();
    for index in 0..12 {
        let long_job_id = format!("customer-build-and-release-job-{index}-{}", "x".repeat(90));
        let file_name = format!("customer-workflow-{index}-{}.yml", "workflow".repeat(8));
        write_customer_workflow(&base, &file_name, 3.0, &long_job_id);
        write_customer_workflow(&head, &file_name, 8.0, &long_job_id);
    }

    let breakdown = head.run(&[
        arg("breakdown"),
        arg("--path"),
        arg(&head.path.display().to_string()),
        arg("--format"),
        arg("json"),
        arg("--compact"),
    ]);
    assert!(breakdown.status.success());
    let breakdown_json = String::from_utf8(breakdown.stdout).unwrap();
    assert!(breakdown_json.starts_with('{') && breakdown_json.trim_end().ends_with('}'));
    assert!(breakdown_json.contains("\"schema\": \"minici.compact.v1\""));
    assert!(
        breakdown_json.len() < 2048,
        "compact breakdown was {} bytes",
        breakdown_json.len()
    );

    let diff = head.run(&[
        arg("diff"),
        arg("--path"),
        arg(&head.path.display().to_string()),
        arg("--compare-to"),
        arg(&base.path.display().to_string()),
        arg("--format"),
        arg("json"),
        arg("--compact"),
    ]);
    assert!(diff.status.success());
    let diff_json = String::from_utf8(diff.stdout).unwrap();
    assert!(diff_json.starts_with('{') && diff_json.trim_end().ends_with('}'));
    assert!(
        diff_json.contains("\"schema\":\"minici.diff.compact.v1\"")
            || diff_json.contains("\"schema\": \"minici.diff.compact.v1\""),
        "unexpected compact diff output: {diff_json}"
    );
    assert!(diff_json.contains("\"head_agent_digest\":{\"truncated\":true}"));
    assert!(
        diff_json.len() < 2048,
        "compact diff was {} bytes",
        diff_json.len()
    );
    let monthly_delta = diff_json
        .split("\"delta_monthly_compute_usd\":")
        .nth(1)
        .and_then(|value| value.split(',').next())
        .and_then(|value| value.trim().parse::<f64>().ok());
    assert!(
        matches!(monthly_delta, Some(value) if value > 0.0),
        "expected a positive monthly cost delta: {diff_json}"
    );
}

#[test]
fn deterministic_cli_regression_matrix_covers_offline_commands_and_flags() {
    let repo = CustomerRepo::new();
    let base = CustomerRepo::new();
    write_customer_workflow(&repo, "ci.yml", 4.0, "customer-build");
    write_customer_workflow(&base, "ci.yml", 2.0, "customer-build");
    let repo_path = repo.path.display().to_string();
    let base_path = base.path.display().to_string();
    let out_dir = repo.path.join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let billing_csv = out_dir.join("focus_billing.csv");
    fs::write(
        &billing_csv,
        "date,product,sku,quantity,unit_type,applied_cost_per_quantity,gross_amount,discount_amount,net_amount,repository\n\
         2026-11-01,actions,Actions Linux,1500,minutes,0.006,9.00,9.00,0.00,owner/repo\n",
    )
    .unwrap();
    let billing_csv = billing_csv.display().to_string();
    let mut cases: Vec<(String, Vec<String>)> = Vec::new();

    for format in ["table", "markdown", "json", "html", "csv"] {
        cases.push((
            format!("breakdown format {format}"),
            cli_args(&["breakdown", "--path", &repo_path, "--format", format]),
        ));
    }
    for tier in ["auto", "free", "pro", "team", "enterprise", "paid"] {
        cases.push((
            format!("breakdown tier {tier}"),
            cli_args(&[
                "breakdown",
                "--path",
                &repo_path,
                "--format",
                "json",
                "--tier",
                tier,
            ]),
        ));
    }
    for (flag, values) in [
        ("--prs-per-week", ["100", "0", "25"]),
        ("--pushes-per-pr", ["10", "0", "4"]),
        ("--dev-hourly-rate", ["0", "65", "150"]),
    ] {
        for value in values {
            cases.push((
                format!("breakdown {flag} {value}"),
                cli_args(&[
                    "breakdown",
                    "--path",
                    &repo_path,
                    "--format",
                    "json",
                    flag,
                    value,
                ]),
            ));
        }
    }
    for (name, extra) in [
        ("all", vec!["--all"]),
        ("ascii", vec!["--ascii"]),
        ("quiet json", vec!["--quiet", "--format", "json"]),
        ("benchmark", vec!["--benchmark"]),
    ] {
        let mut args = vec!["breakdown", "--path", &repo_path];
        args.extend(extra);
        cases.push((format!("breakdown {name}"), cli_args(&args)));
    }
    cases.push((
        "breakdown billing CSV".to_string(),
        cli_args(&[
            "breakdown",
            "--path",
            &repo_path,
            "--billing-csv",
            &billing_csv,
            "--format",
            "json",
        ]),
    ));
    for extension in ["html", "md", "csv"] {
        let report_path = out_dir.join(format!("breakdown.{extension}"));
        let report_path = report_path.display().to_string();
        cases.push((
            format!("breakdown report {extension}"),
            cli_args(&["breakdown", "--path", &repo_path, "--report", &report_path]),
        ));
    }

    for format in ["table", "markdown", "md", "json"] {
        cases.push((
            format!("diff format {format}"),
            cli_args(&[
                "diff",
                "--path",
                &repo_path,
                "--compare-to",
                &base_path,
                "--format",
                format,
            ]),
        ));
    }
    for tier in ["auto", "free", "team", "enterprise", "paid"] {
        cases.push((
            format!("diff tier {tier}"),
            cli_args(&[
                "diff",
                "--path",
                &repo_path,
                "--compare-to",
                &base_path,
                "--tier",
                tier,
                "--format",
                "json",
            ]),
        ));
    }
    for rate in ["0", "65", "150"] {
        cases.push((
            format!("diff developer rate {rate}"),
            cli_args(&[
                "diff",
                "--path",
                &repo_path,
                "--compare-to",
                &base_path,
                "--dev-hourly-rate",
                rate,
                "--format",
                "json",
            ]),
        ));
    }
    let diff_report = out_dir.join("diff.json").display().to_string();
    cases.push((
        "diff JSON report".to_string(),
        cli_args(&[
            "diff",
            "--path",
            &repo_path,
            "--compare-to",
            &base_path,
            "--report",
            &diff_report,
        ]),
    ));

    for platform in [
        "github",
        "gitlab",
        "gitlab-ci",
        "bitbucket",
        "bitbucket-pipelines",
        "slack",
    ] {
        let extension = if platform == "slack" { "json" } else { "md" };
        let comment_path = out_dir
            .join(format!("comment-{platform}.{extension}"))
            .display()
            .to_string();
        cases.push((
            format!("comment {platform}"),
            cli_args(&[
                "comment",
                platform,
                "--path",
                &repo_path,
                "--compare-to",
                &base_path,
                "--out-file",
                &comment_path,
            ]),
        ));
    }
    for (name, flag) in [
        ("suggest fixes", "--suggest-fixes"),
        ("no suggestions", "--no-suggest-fixes"),
    ] {
        cases.push((
            format!("comment {name}"),
            cli_args(&[
                "comment",
                "github",
                "--path",
                &repo_path,
                "--compare-to",
                &base_path,
                flag,
            ]),
        ));
    }

    for action in ["check", "audit"] {
        cases.push((
            format!("permissions {action}"),
            cli_args(&[
                "permissions",
                action,
                "--repo",
                &repo_path,
                "--offline",
                "--format",
                "json",
            ]),
        ));
    }
    for vendor in ["github", "gitlab", "circleci", "bitbucket"] {
        cases.push((
            format!("permissions vendor {vendor}"),
            cli_args(&[
                "permissions",
                "check",
                "--vendor",
                vendor,
                "--offline",
                "--format",
                "json",
            ]),
        ));
    }
    for format in ["table", "markdown", "json"] {
        cases.push((
            format!("permissions format {format}"),
            cli_args(&[
                "permissions",
                "check",
                "--repo",
                &repo_path,
                "--offline",
                "--format",
                format,
            ]),
        ));
    }
    cases.push((
        "permissions billing CSV".to_string(),
        cli_args(&[
            "permissions",
            "check",
            "--repo",
            &repo_path,
            "--offline",
            "--billing-csv",
            &billing_csv,
            "--format",
            "json",
        ]),
    ));

    for format in ["table", "markdown", "json"] {
        cases.push((
            format!("shrink format {format}"),
            cli_args(&["shrink", "--path", &repo_path, "--format", format]),
        ));
    }
    for flag in ["--security", "--rust-tools", "--rust-everywhere"] {
        cases.push((
            format!("shrink {flag}"),
            cli_args(&["shrink", "--path", &repo_path, flag, "--format", "json"]),
        ));
    }
    cases.push((
        "shrink PR suggestions".to_string(),
        cli_args(&[
            "shrink",
            "--path",
            &repo_path,
            "--suggest-pr",
            "--format",
            "markdown",
        ]),
    ));
    for format in ["table", "markdown", "json"] {
        cases.push((
            format!("accelerate format {format}"),
            cli_args(&["accelerate", "--path", &repo_path, "--format", format]),
        ));
    }
    cases.push((
        "accelerate PR suggestions".to_string(),
        cli_args(&["accelerate", "--path", &repo_path, "--suggest-pr"]),
    ));

    for target in [
        "github-arm64",
        "ubuntu-arm64",
        "arm64",
        "ubuntu-slim",
        "slim",
        "self-hosted",
        "aws-spot",
        "gitlab-ci",
        "circleci",
        "bitbucket",
        "aws-codebuild",
        "gcp-cloud-build",
        "azure-pipelines",
        "github-actions",
    ] {
        cases.push((
            format!("migrate target {target}"),
            cli_args(&[
                "migrate", "--path", &repo_path, "--to", target, "--format", "json",
            ]),
        ));
    }
    for format in ["table", "markdown", "json"] {
        cases.push((
            format!("migrate format {format}"),
            cli_args(&[
                "migrate",
                "--path",
                &repo_path,
                "--to",
                "github-arm64",
                "--format",
                format,
            ]),
        ));
    }

    for question in [
        "How much do we spend per month?",
        "Which jobs are the largest cost drivers?",
        "How much can ARM64 save?",
    ] {
        cases.push((
            format!("ask {question}"),
            cli_args(&["ask", question, "--path", &repo_path, "--format", "json"]),
        ));
    }
    cases.extend([
        ("catalog list".to_string(), cli_args(&["catalog", "list"])),
        (
            "catalog filter".to_string(),
            cli_args(&["catalog", "list", "--filter", "ubuntu"]),
        ),
        ("catalog sync".to_string(), cli_args(&["catalog", "sync"])),
        (
            "catalog set low rate".to_string(),
            cli_args(&["catalog", "set", "ubuntu-latest", "0.0001"]),
        ),
        (
            "catalog set high rate".to_string(),
            cli_args(&["catalog", "set", "ubuntu-latest", "25"]),
        ),
        ("catalog reset".to_string(), cli_args(&["catalog", "reset"])),
    ]);

    for (instance, region) in [
        ("c7g.xlarge", "us-east-1"),
        ("n2-standard-4", "asia-northeast1"),
        ("Standard_D4s_v5", "westeurope"),
    ] {
        cases.push((
            format!("cloud price {instance}"),
            cli_args(&[
                "cloud-price",
                instance,
                "--region",
                region,
                "--format",
                "json",
            ]),
        ));
    }
    cases.push((
        "cloud price default".to_string(),
        cli_args(&["cloud-price", "--format", "json"]),
    ));
    for format in ["table", "json"] {
        cases.push((
            format!("cloud price format {format}"),
            cli_args(&["cloud-price", "c7g.xlarge", "--format", format]),
        ));
    }
    cases.extend([
        ("login status".to_string(), cli_args(&["login", "--status"])),
        (
            "login logout".to_string(),
            cli_args(&["login", "--logout", "--quiet"]),
        ),
        ("login without key".to_string(), cli_args(&["login"])),
        (
            "share without key".to_string(),
            cli_args(&["share", "--path", &repo_path, "--format", "json"]),
        ),
        (
            "cloud sync without key".to_string(),
            cli_args(&["cloud-sync", "--path", &repo_path, "--format", "json"]),
        ),
        (
            "sync from billing CSV".to_string(),
            cli_args(&[
                "sync",
                "--path",
                &repo_path,
                "--billing-csv",
                &billing_csv,
                "--format",
                "json",
            ]),
        ),
        (
            "cloud sync policy without key".to_string(),
            cli_args(&[
                "cloud-sync",
                "--path",
                &repo_path,
                "--compare-to",
                &base_path,
                "--enforce-policy",
                "--format",
                "json",
            ]),
        ),
    ]);
    for feature in ["cost-receipt", "arm64-migration", "partner-profile"] {
        let launch_path = out_dir
            .join(format!("{feature}-launch.md"))
            .display()
            .to_string();
        cases.push((
            format!("launch pack {feature}"),
            cli_args(&[
                "launch-pack",
                "--feature",
                feature,
                "--out-file",
                &launch_path,
            ]),
        ));
    }

    assert_cli_cases(&repo, cases);

    for extension in ["html", "md", "csv"] {
        assert!(out_dir.join(format!("breakdown.{extension}")).is_file());
    }
    assert!(out_dir.join("diff.json").is_file());
    for platform in [
        "github",
        "gitlab",
        "gitlab-ci",
        "bitbucket",
        "bitbucket-pipelines",
        "slack",
    ] {
        let extension = if platform == "slack" { "json" } else { "md" };
        assert!(out_dir
            .join(format!("comment-{platform}.{extension}"))
            .is_file());
    }
    for feature in ["cost-receipt", "arm64-migration", "partner-profile"] {
        assert!(out_dir.join(format!("{feature}-launch.md")).is_file());
    }
}

#[test]
fn cli_regression_matrix_exercises_mcp_protocol_and_hook_setup() {
    let repo = CustomerRepo::new();
    write_customer_workflow(&repo, "ci.yml", 4.0, "customer-build");
    let repo_path = repo.path.display().to_string();
    let mcp_args = cli_args(&["mcp", "--path", &repo_path]);

    let initialize = repo.run_with_input(
        &mcp_args,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
    );
    assert!(initialize.status.success());
    assert!(String::from_utf8_lossy(&initialize.stdout).contains("protocolVersion"));

    let tools = repo.run_with_input(
        &mcp_args,
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\",\"params\":{}}\n",
    );
    assert!(tools.status.success());
    assert!(String::from_utf8_lossy(&tools.stdout).contains("minici_breakdown"));

    let body = "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"ping\"}";
    let framed = repo.run_with_input(
        &mcp_args,
        &format!("Content-Length: {}\r\n\r\n{}", body.len(), body),
    );
    assert!(framed.status.success());
    assert!(String::from_utf8_lossy(&framed.stdout).contains("Content-Length:"));

    let hooks = CustomerRepo::new();
    write_customer_workflow(&hooks, "ci.yml", 1.0, "customer-build");
    let hooks_path = hooks.path.display().to_string();
    let output = hooks.run(&cli_args(&["init-hooks", "--path", &hooks_path]));
    assert!(
        output.status.success(),
        "init-hooks failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        hooks.path.join(".mcp.json").is_file() || hooks.path.join(".agents/hooks.json").is_file()
    );
}

#[test]
fn mcp_all_eight_tools_accept_offline_fixture_inputs() {
    let repo = CustomerRepo::new();
    let base = CustomerRepo::new();
    write_customer_workflow(&repo, "ci.yml", 4.0, "customer-build");
    write_customer_workflow(&base, "ci.yml", 2.0, "customer-build");
    let repo_path = repo.path.display().to_string();
    let base_path = base.path.display().to_string();
    let billing_csv = repo.path.join("out/focus_billing.csv");
    fs::create_dir_all(billing_csv.parent().unwrap()).unwrap();
    fs::write(
        &billing_csv,
        "date,product,sku,quantity,unit_type,applied_cost_per_quantity,gross_amount,discount_amount,net_amount,repository\n\
         2026-11-01,actions,Actions Linux,1500,minutes,0.006,9.00,9.00,0.00,owner/repo\n",
    )
    .unwrap();

    let path_json = json_string(&repo_path);
    let base_json = json_string(&base_path);
    let billing_csv_json = json_string(&billing_csv.display().to_string());
    let calls = [
        (
            "minici_breakdown",
            format!(r#"{{"path":{},"compact":true}}"#, path_json),
        ),
        (
            "minici_diff",
            format!(
                r#"{{"path":{},"compare_to":{},"compact":true}}"#,
                path_json, base_json
            ),
        ),
        (
            "minici_sync_live",
            format!(
                r#"{{"path":{},"repo":{},"billing_csv":{}}}"#,
                path_json,
                json_string("owner/repo"),
                billing_csv_json
            ),
        ),
        (
            "minici_permissions",
            format!(
                r#"{{"path":{},"repo":{},"live":false}}"#,
                path_json, path_json
            ),
        ),
        ("minici_anomalies", format!(r#"{{"path":{}}}"#, path_json)),
        (
            "minici_shrink",
            format!(r#"{{"path":{},"apply":false}}"#, path_json),
        ),
        (
            "minici_migrate",
            format!(
                r#"{{"path":{},"target":"github-arm64","apply":false}}"#,
                path_json
            ),
        ),
        (
            "minici_ask",
            format!(
                r#"{{"path":{},"question":"What is the CI monthly cost?"}}"#,
                path_json
            ),
        ),
    ];
    let mut requests =
        vec![r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#.to_string()];
    requests.extend(
        calls
            .iter()
            .enumerate()
            .map(|(index, (name, arguments))| mcp_tool_call(index + 2, name, arguments)),
    );

    let output = repo.run_with_input(
        &cli_args(&["mcp", "--path", &repo_path]),
        &format!("{}\n", requests.join("\n")),
    );
    assert!(
        output.status.success(),
        "MCP server failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).unwrap();
    let responses: Vec<_> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(responses.len(), 9, "unexpected MCP responses: {stdout}");
    assert_eq!(
        responses[0].matches("\"name\":\"minici_").count(),
        8,
        "tools/list did not return exactly eight MiniCI tools: {}",
        responses[0]
    );
    for name in [
        "minici_breakdown",
        "minici_diff",
        "minici_sync_live",
        "minici_permissions",
        "minici_anomalies",
        "minici_shrink",
        "minici_migrate",
        "minici_ask",
    ] {
        assert!(
            responses[0].contains(name),
            "tools/list omitted {name}: {}",
            responses[0]
        );
    }

    for (response, (name, _)) in responses[1..].iter().zip(calls.iter()) {
        assert!(
            response.contains("\"isError\":false"),
            "{name} MCP call failed: {response}"
        );
        assert!(
            response.contains("\"text\":\"{"),
            "{name} returned no JSON payload: {response}"
        );
        assert!(
            !response.contains("\\\"error\\\""),
            "{name} returned an error payload: {response}"
        );
    }
}

#[test]
fn bitbucket_ci_doc_fixture_supports_offline_breakdown_and_shrink_preview() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/ci/bitbucket-pipelines/bitbucket-pipelines.yml")
        .canonicalize()
        .unwrap();
    let contents = fs::read(&fixture).unwrap();
    let repo = CustomerRepo::new();
    let workflow = repo.path.join("bitbucket-pipelines.yml");
    fs::write(&workflow, &contents).unwrap();
    let repo_path = repo.path.display().to_string();

    let breakdown = repo.run(&cli_args(&[
        "breakdown",
        "--path",
        &repo_path,
        "--format",
        "json",
        "--quiet",
    ]));
    assert!(
        breakdown.status.success(),
        "Bitbucket fixture breakdown failed: {}",
        String::from_utf8_lossy(&breakdown.stderr)
    );
    let report = String::from_utf8_lossy(&breakdown.stdout);
    assert!(
        report.contains("\"detected_providers\": [\"bitbucket\"]"),
        "{report}"
    );
    assert!(report.contains("\"total_workflows\": 1"), "{report}");
    assert!(report.contains("\"total_defined_jobs\": 8"), "{report}");

    let shrink = repo.run(&cli_args(&["shrink", "--path", &repo_path, "--format", "json"]));
    assert!(
        shrink.status.success(),
        "Bitbucket fixture shrink preview failed: {}",
        String::from_utf8_lossy(&shrink.stderr)
    );
    assert_eq!(fs::read(workflow).unwrap(), contents);
}

#[cfg(unix)]
#[test]
fn cloud_price_live_reports_embedded_fallback_and_setup_steps() {
    let repo = CustomerRepo::new();
    let empty_bin = repo.path.join("home/empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();
    let path = empty_bin.display().to_string();
    let output = repo.run_with_env(
        &cli_args(&["cloud-price", "c7g.xlarge", "--live", "--format", "json"]),
        &[("PATH", &path)],
    );

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stdout.contains("\"source\":\"embedded_seed\""), "{stdout}");
    assert!(
        stderr.contains("Live Infracost pricing was unavailable")
            && stderr.contains("INFRACOST_API_KEY")
            && stderr.contains("will not install software automatically")
            && stderr.contains("cloud-iac consent"),
        "missing actionable live-pricing setup guidance: {stderr}"
    );
}

#[cfg(unix)]
#[test]
fn cloud_price_live_uses_supported_environment_keys_on_stdin() {
    for api_key_var in ["INFRACOST_API_KEY", "MINICI_CLOUD_PRICING_API_KEY"] {
        let repo = CustomerRepo::new();
        let (bin, args_log, headers_log, env_log) = install_mock_curl(&repo);
        let path = bin.display().to_string();
        let args_log_path = args_log.display().to_string();
        let headers_log_path = headers_log.display().to_string();
        let env_log_path = env_log.display().to_string();
        let output = repo.run_with_env(
            &cli_args(&["cloud-price", "c7g.xlarge", "--live", "--format", "json"]),
            &[
                ("PATH", &path),
                (api_key_var, "synthetic-test-key"),
                ("CURL_ARGS_LOG", &args_log_path),
                ("CURL_HEADERS_LOG", &headers_log_path),
                ("CURL_ENV_LOG", &env_log_path),
            ],
        );

        assert!(
            output.status.success(),
            "cloud-price failed for {api_key_var}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("\"source\":\"live_cloud_graphql\""),
            "{stdout}"
        );
        assert!(
            stdout.contains("\"on_demand_hourly_usd\":0.3840")
                && stdout.contains("\"spot_hourly_usd\":0.1200"),
            "{stdout}"
        );
        assert_eq!(
            fs::read_to_string(headers_log).unwrap(),
            "X-Api-Key: synthetic-test-key\n"
        );
        let args = fs::read_to_string(args_log).unwrap();
        assert!(args.lines().any(|arg| arg == "@-"), "{args}");
        assert!(!args.contains("synthetic-test-key"), "{args}");
        assert_eq!(fs::read_to_string(env_log).unwrap(), "absent");
    }
}

#[cfg(unix)]
#[test]
fn cloud_price_live_reads_macos_and_linux_credentials_after_consent() {
    for relative_path in [
        ".config/infracost/credentials.yml",
        "Library/Application Support/infracost/credentials.yml",
    ] {
        let repo = CustomerRepo::new();
        let home = repo.path.join("home");
        let credentials = home.join(relative_path);
        fs::create_dir_all(credentials.parent().unwrap()).unwrap();
        fs::write(&credentials, "api_key: 'synthetic-file-key'\n").unwrap();
        let (bin, args_log, headers_log, env_log) = install_mock_curl(&repo);
        let path = bin.display().to_string();
        let args_log_path = args_log.display().to_string();
        let headers_log_path = headers_log.display().to_string();
        let env_log_path = env_log.display().to_string();
        let output = repo.run_with_env(
            &cli_args(&["cloud-price", "c7g.xlarge", "--live", "--format", "json"]),
            &[
                ("PATH", &path),
                ("MINICI_CONSENT", "cloud-iac"),
                ("CURL_ARGS_LOG", &args_log_path),
                ("CURL_HEADERS_LOG", &headers_log_path),
                ("CURL_ENV_LOG", &env_log_path),
            ],
        );

        assert!(
            output.status.success(),
            "cloud-price failed for {relative_path}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("\"source\":\"live_cloud_graphql\""),
            "{stdout}"
        );
        assert_eq!(
            fs::read_to_string(headers_log).unwrap(),
            "X-Api-Key: synthetic-file-key\n"
        );
        let args = fs::read_to_string(args_log).unwrap();
        assert!(args.lines().any(|arg| arg == "@-"), "{args}");
        assert!(!args.contains("synthetic-file-key"), "{args}");
        assert_eq!(fs::read_to_string(env_log).unwrap(), "absent");
    }
}

#[cfg(unix)]
#[test]
fn cloud_price_live_does_not_read_ambient_credentials_without_consent() {
    let repo = CustomerRepo::new();
    let home = repo.path.join("home");
    let credentials = home.join(".config/infracost/credentials.yml");
    fs::create_dir_all(credentials.parent().unwrap()).unwrap();
    fs::write(&credentials, "api_key: 'synthetic-file-key'\n").unwrap();
    let (bin, args_log, headers_log, _) = install_mock_curl(&repo);
    let path = bin.display().to_string();
    let output = repo.run_with_env(
        &cli_args(&["cloud-price", "c7g.xlarge", "--live", "--format", "json"]),
        &[("PATH", &path)],
    );

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"source\":\"embedded_seed\""));
    assert!(
        !headers_log.exists() && !args_log.exists(),
        "mock curl was called without cloud-iac consent"
    );
}
