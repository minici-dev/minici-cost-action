#[test]
fn cloud_cli_returns_provider_quotes_and_catalog_filter_includes_vm_skus() {
    use std::process::Command;

    let temp = std::env::temp_dir().join(format!(
        "minici-cloud-cli-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&temp).unwrap();

    let quote = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args([
            "cloud-price",
            "n2-standard-4",
            "--region",
            "asia-northeast1",
            "--format",
            "json",
        ])
        .env("HOME", &temp)
        .env_remove("MINICI_CLOUD_PRICING_API_KEY")
        .env_remove("INFRACOST_API_KEY")
        .output()
        .expect("run cloud-price");
    assert!(
        quote.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&quote.stderr)
    );
    let quote = String::from_utf8_lossy(&quote.stdout);
    assert!(quote.contains("\"cloud\":\"gcp\""), "{quote}");
    assert!(quote.contains("\"region\":\"asia-northeast1\""), "{quote}");

    for (format, verbose_flag, expected) in [
        ("table", "--verbose", "Cloud VM Quote"),
        ("markdown", "-v", "| Instance | Region |"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_minici"))
            .args([
                "cloud-price",
                "--instance",
                "n2-standard-4",
                "--region",
                "asia-northeast1",
                "--format",
                format,
                verbose_flag,
            ])
            .env("HOME", &temp)
            .output()
            .expect("run cloud-price in alternate format");
        assert!(out.status.success());
        assert!(
            String::from_utf8_lossy(&out.stdout).contains(expected),
            "stdout: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(String::from_utf8_lossy(&out.stderr).contains("[minici cloud-price]"));
    }

    let catalog = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["catalog", "list", "--filter", "GCP"])
        .env("HOME", &temp)
        .output()
        .expect("run filtered catalog list");
    assert!(
        catalog.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&catalog.stderr)
    );
    let catalog = String::from_utf8_lossy(&catalog.stdout);
    assert!(catalog.contains("\"provider\":\"self-hosted-gcp\""));
    assert!(catalog.contains("\"sku_label\":\"gcp-n2-standard-4\""));
    assert!(!catalog.contains("\"provider\":\"self-hosted-aws\""));

    let debug = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args([
            "cloud-price",
            "c7g.xlarge",
            "--region",
            "us-east-1",
            "--live",
            "--debug",
            "--format",
            "json",
        ])
        .env("HOME", &temp)
        .env("MINICI_NO_UPDATE", "1")
        .env_remove("MINICI_CLOUD_PRICING_API_KEY")
        .env_remove("INFRACOST_API_KEY")
        .env("PATH", "")
        .output()
        .expect("run verbose live cloud-price");
    assert!(debug.status.success());
    let debug_stderr = String::from_utf8_lossy(&debug.stderr);
    assert!(debug_stderr.contains("No supported API-key environment variable"));
    assert!(debug_stderr.contains("Final result"));
    assert!(debug_stderr.contains("Live Infracost pricing was unavailable"));
    assert!(!debug_stderr.contains("synthetic-test-key"));

    std::fs::remove_dir_all(&temp).unwrap();
}

#[test]
fn cloud_price_rejects_invalid_flags_and_output_formats() {
    use std::process::Command;

    for args in [
        vec!["cloud-price", "c7g.xlarge", "--region"],
        vec!["cloud-price", "c7g.xlarge", "--format", "xml"],
        vec!["cloud-price", "c7g.xlarge", "--unknown"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_minici"))
            .args(&args)
            .output()
            .expect("run invalid cloud-price command");
        assert_eq!(out.status.code(), Some(1), "args: {args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("cloud-price"),
            "args: {args:?}"
        );
    }
}

#[test]
fn cached_cloud_prices_flow_into_aws_spot_migration_estimates() {
    use std::process::Command;

    fn monthly_cost(raw: &str) -> f64 {
        let value = raw
            .split_once("\"head_monthly_compute_usd\":")
            .expect("migration JSON has a monthly compute estimate")
            .1
            .trim_start();
        let number: String = value
            .chars()
            .take_while(|character| character.is_ascii_digit() || matches!(character, '.' | '-'))
            .collect();
        number.parse().expect("monthly estimate is numeric")
    }

    let temp = std::env::temp_dir().join(format!(
        "minici-migration-cloud-cache-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let repo = temp.join("repo");
    let home = temp.join("home");
    let workflows = repo.join(".github/workflows");
    std::fs::create_dir_all(&workflows).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        workflows.join("ci.yml"),
        "name: Customer CI\non: pull_request\njobs:\n  build:\n    runs-on: ubuntu-latest\n    est-minutes: 60\n    timeout-minutes: 30\n    steps:\n      - uses: actions/checkout@v4\n      - run: cargo test\n",
    )
    .unwrap();

    let migrate = || {
        Command::new(env!("CARGO_BIN_EXE_minici"))
            .args([
                "migrate",
                "--path",
                repo.to_str().unwrap(),
                "--to",
                "aws-spot",
                "--format",
                "json",
            ])
            .env("HOME", &home)
            .env("AWS_REGION", "us-east-1")
            .env("PATH", "")
            .output()
            .expect("run aws-spot migration")
    };

    let before = migrate();
    assert!(
        before.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&before.stderr)
    );
    let before = String::from_utf8_lossy(&before.stdout).into_owned();
    assert!(before.contains("aws-c7g.xlarge-spot"), "{before}");
    let before_cost = monthly_cost(&before);

    let cache_dir = home.join(".minici");
    std::fs::create_dir_all(&cache_dir).unwrap();
    std::fs::write(
        cache_dir.join("cloud_prices.json"),
        "{\"c7g.xlarge@us-east-1\":{\"od_hr\":0.384,\"spot_hr\":0.096,\"vcpus\":4,\"ram_gb\":8.0}}\n",
    )
    .unwrap();

    let after = migrate();
    assert!(
        after.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&after.stderr)
    );
    let after = String::from_utf8_lossy(&after.stdout);
    assert_ne!(monthly_cost(&after), before_cost, "{after}");
    std::fs::remove_dir_all(&temp).unwrap();
}

#[cfg(unix)]
#[test]
fn cloud_catalog_sync_uses_provider_regions_and_caches_quotes_by_region() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let temp = std::env::temp_dir().join(format!(
        "minici-cloud-sync-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let home = temp.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let capture_path = temp.join("captured.tf");
    let scanner = temp.join("infracost");
    std::fs::write(
        &scanner,
        format!(
            "#!/bin/sh\n\
             if [ \"$1\" = \"--version\" ]; then printf 'Infracost 2.0.0\\n'; exit 0; fi\n\
             if [ \"$1\" = \"scan\" ]; then cat \"$4/main.tf\" > '{}'; \
             printf '{{\"resources\":[{{\"name\":\"aws_instance.vm_0\",\"cost_components\":[{{\"unit\":\"hours\",\"price\":0.1}}]}}]}}\\n'; exit 0; fi\n\
             exit 1\n",
            capture_path.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&scanner, std::fs::Permissions::from_mode(0o755)).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args(["catalog", "sync", "--cloud"])
        .env("HOME", &home)
        .env("MINICI_IAC_SCANNER_BIN", &scanner)
        .env("AWS_REGION", "ap-south-1")
        .env("GOOGLE_CLOUD_REGION", "us-east4")
        .env("AZURE_REGION", "westeurope")
        .env_remove("MINICI_CLOUD_PRICING_API_KEY")
        .env_remove("INFRACOST_API_KEY")
        .output()
        .expect("run catalog sync");
    assert!(
        out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let hcl = std::fs::read_to_string(&capture_path).expect("scanner captured generated HCL");
    assert!(hcl.contains("region = \"ap-south-1\""));
    assert!(hcl.contains("region  = \"us-east4\""));
    assert!(hcl.contains("zone    = \"us-east4-a\""));
    assert!(hcl.contains("location              = \"westeurope\""));

    let cache = std::fs::read_to_string(home.join(".minici/cloud_prices.json"))
        .expect("cloud price cache was written");
    assert!(cache.contains("\"t3.micro@ap-south-1\""));

    std::fs::remove_dir_all(&temp).unwrap();
}

#[cfg(unix)]
#[test]
fn live_api_failure_falls_back_to_consent_configured_iac_cli_without_leaking_key() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let temp = std::env::temp_dir().join(format!(
        "minici-cloud-fallback-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let home = temp.join("home");
    let bin_dir = temp.join("bin");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&bin_dir).unwrap();

    let fake_curl = bin_dir.join("curl");
    std::fs::write(&fake_curl, "#!/bin/sh\nexit 22\n").unwrap();
    std::fs::set_permissions(&fake_curl, std::fs::Permissions::from_mode(0o755)).unwrap();

    let scanner = temp.join("infracost");
    std::fs::write(
        &scanner,
        "#!/bin/sh\n\
         if [ \"$1\" = \"--version\" ]; then printf 'Infracost 2.0.0\\n'; exit 0; fi\n\
         if [ \"$1\" = \"scan\" ]; then printf '{\"resources\":[{\"name\":\"aws_instance.vm_target\",\"cost_components\":[{\"unit\":\"hours\",\"price\":0.384}]}]}\\n'; exit 0; fi\n\
         exit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&scanner, std::fs::Permissions::from_mode(0o755)).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_minici"))
        .args([
            "cloud-price",
            "c7g.xlarge",
            "--region",
            "us-east-1",
            "--live",
            "--debug",
            "--format",
            "json",
        ])
        .env("HOME", &home)
        .env("PATH", &bin_dir)
        .env("MINICI_NO_UPDATE", "1")
        .env("MINICI_IAC_SCANNER_BIN", &scanner)
        .env("INFRACOST_API_KEY", "synthetic-test-key")
        .env_remove("MINICI_CLOUD_PRICING_API_KEY")
        .output()
        .expect("run live cloud quote with unavailable API");
    assert!(
        out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"source\":\"live_cloud_iac\""));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("GraphQL request failed"), "{stderr}");
    assert!(
        stderr.contains("Detected Infracost CLI generation 2"),
        "{stderr}"
    );
    assert!(!stderr.contains("synthetic-test-key"), "{stderr}");

    std::fs::remove_dir_all(&temp).unwrap();
}
