#!/usr/bin/env python3
"""Source-driven, isolated CLI validation for migrate, accelerate, and shrink."""

import argparse
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "crates/minici/tests/fixtures/opt_engines"
LOCAL_OPENCLAW = ROOT / "test_artifacts/repos/openclaw"
REPORT = ROOT / "test_artifacts/OPT_ENGINE_REPORT.md"
BIN = ROOT / "crates/minici/target/debug/minici"
UNIT_NAMES = {
    "M1": "ARM64-compatible runner migration",
    "M2": "x86-pinned ARM64 safety rejection",
    "M3": "OpenClaw local clone versus live repository",
    "A1": "Python uv and Ruff transformation",
    "A2": "Biome and cargo-nextest transformation",
    "A3": "Already-accelerated workflow idempotence",
    "A4": "Rust-everywhere conversion and compilation",
    "S1": "Shrink preview and shadow diff",
    "S2": "Shrink apply, preservation, and cost comparison",
}
SECRET_ENV = (
    "GITHUB_TOKEN",
    "GH_TOKEN",
    "MINICI_GITHUB_TOKEN",
    "MINICI_KEY",
    "MINICI_CLOUD_KEY",
    "MINICI_CLOUD_PRICING_API_KEY",
    "INFRACOST_API_KEY",
    "MINICI_RATES_URL",
)


class CheckFailure(Exception):
    pass


def run(args, cwd=ROOT, home=None, timeout=180):
    env = os.environ.copy()
    for key in SECRET_ENV:
        env.pop(key, None)
    if home is not None:
        env["HOME"] = str(home)
    return subprocess.run(
        [str(BIN), *map(str, args)],
        cwd=cwd,
        env=env,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=timeout,
    )


def receipt(proc, unit):
    if proc.returncode:
        raise CheckFailure(
            f"CLI exit {proc.returncode}; stderr: {proc.stderr.strip() or '(empty)'}"
        )
    try:
        value = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise CheckFailure(f"invalid JSON receipt: {exc}; stdout: {proc.stdout[:500]}")
    if value.get("operation") not in {"migrate", "accelerate", "shrink"}:
        raise CheckFailure(f"unexpected receipt operation: {value.get('operation')!r}")
    return value


def require(condition, message):
    if not condition:
        raise CheckFailure(message)


def workflow_text(repo):
    return (repo / ".github/workflows/ci.yml").read_text()


def validate_yaml(path):
    result = subprocess.run(
        [
            "ruby",
            "-e",
            "require 'yaml'; YAML.load_file(ARGV.fetch(0)); puts 'valid YAML'",
            str(path),
        ],
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if result.returncode:
        raise CheckFailure(f"YAML parse failed for {path}: {result.stderr.strip()}")
    actionlint = shutil.which("actionlint")
    if actionlint:
        lint = subprocess.run(
            [actionlint, str(path)],
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if lint.returncode:
            raise CheckFailure(f"actionlint failed for {path}: {lint.stdout}{lint.stderr}")
    return result.stdout.strip()


def copy_fixture(unit, destination):
    shutil.copytree(FIXTURES / unit, destination)
    return destination


def init_git(repo):
    subprocess.run(["git", "init", "--quiet", str(repo)], check=True)
    subprocess.run(["git", "-C", str(repo), "add", "."], check=True)
    subprocess.run(
        [
            "git",
            "-C",
            str(repo),
            "-c",
            "user.name=MiniCI test",
            "-c",
            "user.email=minici-test@example.invalid",
            "commit",
            "--quiet",
            "-m",
            "fixture baseline",
        ],
        check=True,
    )


def git_diff(repo):
    return subprocess.run(
        ["git", "-C", str(repo), "diff", "--", ".github/workflows"],
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=True,
    ).stdout


def edit_ids(value):
    return {entry.get("rule_id", "") for entry in value.get("edits", [])}


def migration_signature(value):
    return sorted(
        (
            edit.get("workflow_file", ""),
            edit.get("rule_id", ""),
            edit.get("description", ""),
        )
        for edit in value.get("edits", [])
    )


def number(value, field):
    try:
        return float(value[field])
    except (KeyError, TypeError, ValueError):
        raise CheckFailure(f"receipt missing numeric {field}")


def validate_m1():
    command = [
        "migrate",
        "--path",
        FIXTURES / "M1",
        "--to",
        "github-arm64",
        "--format",
        "json",
    ]
    value = receipt(run(command), "M1")
    ids = edit_ids(value)
    delta = number(value["verified_diff"], "delta_monthly_compute_usd")
    savings = number(value, "arm64_migration_monthly_savings_usd")
    require("MINICI-MIGRATE-001" in ids, "expected the eligible runner migration rule")
    require(any("ubuntu-24.04-arm" in e.get("description", "") for e in value["edits"]),
            "expected ubuntu-latest to map to ubuntu-24.04-arm")
    require(savings > 0 and delta < 0, "expected positive ARM64 savings and a negative shadow cost delta")
    require(abs(abs(delta) - savings) <= 0.02, f"ARM64 receipt savings {savings} disagree with shadow delta {delta}")
    require(value.get("switching_tco") is None,
            "current runner-only migration unexpectedly emitted a provider-switching TCO receipt")
    switching_command = [
        "migrate",
        "--path",
        FIXTURES / "M1",
        "--to",
        "gitlab-ci",
        "--format",
        "json",
    ]
    switching = receipt(run(switching_command), "M1-switching")
    tco = switching.get("switching_tco")
    require(isinstance(tco, dict), "cross-provider migration omitted its 5-layer switching TCO")
    for field in ("engineering_hours", "switching_cost_usd", "payback_months", "verdict"):
        require(field in tco, f"switching TCO omitted {field}")
    return command, value, [
        f"ARM64 monthly savings ${savings:.2f}; shadow compute delta ${delta:.2f}",
        f"Cross-provider 5-layer TCO receipt present: {tco['verdict']}; payback {tco['payback_months']} months.",
        "Runner-only ARM64 migration does not emit provider-switching TCO; separate cross-provider migration does.",
    ]


def validate_m2():
    original = workflow_text(FIXTURES / "M2")
    command = [
        "migrate",
        "--path",
        FIXTURES / "M2",
        "--to",
        "github-arm64",
        "--format",
        "json",
    ]
    value = receipt(run(command), "M2")
    require(not value.get("edits"), "x86-pinned workflow received a migration edit")
    require(value["verified_diff"]["delta_monthly_compute_usd"] == 0,
            "rejected migration must have a zero shadow compute delta")
    require(workflow_text(FIXTURES / "M2") == original, "preview modified the x86 fixture")
    return command, value, [
        "No migration edit; linux/amd64 pin remains untouched.",
        "CLI receipt has no structured blocker/rejection reason; rejection is inferred from no edit.",
    ]


def validate_m3():
    if not LOCAL_OPENCLAW.is_dir():
        raise CheckFailure(f"local OpenClaw clone missing: {LOCAL_OPENCLAW}")
    local_rev = subprocess.run(
        ["git", "-C", str(LOCAL_OPENCLAW), "rev-parse", "HEAD"],
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    require(local_rev.returncode == 0, "local OpenClaw path is not a Git clone")
    command = [
        "migrate",
        "--repo",
        "openclaw/openclaw",
        "--to",
        "github-arm64",
        "--format",
        "json",
    ]
    with tempfile.TemporaryDirectory(prefix="minici-opt-live-") as home:
        live_proc = run(command, home=home)
        if live_proc.returncode:
            raise CheckFailure(
                f"live repository unavailable (not counted as pass): "
                f"{live_proc.stderr.strip() or live_proc.stdout.strip()}"
            )
        live = receipt(live_proc, "M3")
        cache = Path(home) / ".minici/cache/repos/openclaw_openclaw"
        workflow_dir = cache / ".github/workflows"
        workflow_files = list(workflow_dir.glob("*.yml")) + list(workflow_dir.glob("*.yaml"))
        require(workflow_files, "live command returned a receipt but fetched no workflow files")
        local = receipt(
            run(
                [
                    "migrate",
                    "--path",
                    LOCAL_OPENCLAW,
                    "--to",
                    "github-arm64",
                    "--format",
                    "json",
                ]
            ),
            "M3-local",
        )
        replay = receipt(
            run(
                [
                    "migrate",
                    "--path",
                    cache,
                    "--to",
                    "github-arm64",
                    "--format",
                    "json",
                ],
                home=home,
            ),
            "M3-cache-replay",
        )
        remote_sha = None
        gh = shutil.which("gh")
        if gh:
            commit = subprocess.run(
                [gh, "api", "repos/openclaw/openclaw/commits/HEAD", "--jq", ".sha"],
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=30,
            )
            if commit.returncode == 0:
                remote_sha = commit.stdout.strip()
        local_sha = local_rev.stdout.strip()
        local_cost = local["verified_diff"].get("base_monthly_compute_usd")
        live_cost = live["verified_diff"].get("base_monthly_compute_usd")
        telemetry_path = LOCAL_OPENCLAW / ".minici/telemetry.lock.json"
        telemetry = {}
        if telemetry_path.is_file():
            telemetry = json.loads(telemetry_path.read_text())
        same_metrics = (
            migration_signature(local) == migration_signature(live)
            and abs(number(local, "arm64_migration_monthly_savings_usd")
                    - number(live, "arm64_migration_monthly_savings_usd")) <= 0.01
            and abs(number(local["verified_diff"], "base_monthly_compute_usd")
                    - number(live["verified_diff"], "base_monthly_compute_usd")) <= 0.01
        )
        cache_replay_matches = (
            migration_signature(replay) == migration_signature(live)
            and abs(number(replay, "arm64_migration_monthly_savings_usd")
                    - number(live, "arm64_migration_monthly_savings_usd")) <= 0.01
            and abs(number(replay["verified_diff"], "base_monthly_compute_usd")
                    - number(live["verified_diff"], "base_monthly_compute_usd")) <= 0.01
        )
        require(cache_replay_matches, "live remote result differs from local replay of its fetched workflow snapshot")
        context_differences = []
        if remote_sha and remote_sha != local_sha:
            context_differences.append(
                f"local clone {local_sha[:12]} differs from GitHub HEAD {remote_sha[:12]}"
            )
        if telemetry_path.is_file():
            context_differences.append(
                f"local clone uses {telemetry.get('provenance_mode', 'unknown')} telemetry "
                f"({telemetry.get('observed_monthly_runs', 'unknown')} observed monthly runs), "
                "while the remote preview uses default workload assumptions"
            )
        if context_differences:
            return command, live, [
                f"Live workflow fetch: {len(workflow_files)} YAML files.",
                "The fetched live workflow snapshot replay matches its remote migration receipt.",
                f"{'; '.join(context_differences)}; exact comparison is INCONCLUSIVE.",
                f"Base compute local={local_cost}, live={live_cost}; verdicts identical={migration_signature(local) == migration_signature(live)}.",
            ], "INCONCLUSIVE"
        require(same_metrics, "same-revision local and live migration receipts differ")
        return command, live, [
            f"Live workflow fetch: {len(workflow_files)} YAML files.",
            f"Local/live migration receipts match at revision {local_sha[:12]}.",
        ]


def validate_a1():
    command = [
        "accelerate",
        "--path",
        "<isolated A1 copy>",
        "--apply",
        "--format",
        "json",
    ]
    with tempfile.TemporaryDirectory(prefix="minici-opt-a1-") as tmp:
        repo = copy_fixture("A1", Path(tmp) / "repo")
        value = receipt(run([*command[:1], "--path", repo, *command[3:]]), "A1")
        text = workflow_text(repo)
        ids = edit_ids(value)
        for rule in ("MINICI-RUST-012A", "MINICI-RUST-012B"):
            require(rule in ids, f"missing expected acceleration rule {rule}")
        require("uv pip install --system -r requirements.txt" in text, "pip replacement missing")
        require("uvx ruff check ." in text and "uvx ruff format --check ." in text,
                "expected Ruff lint and format checks")
        require("pytest" in text, "required pytest step was removed")
        validate_yaml(repo / ".github/workflows/ci.yml")
        require("uvx ruff" in text and "ruff==" not in text,
                "expected current source's unpinned uvx Ruff command")
    return command, value, [
        "uv/Ruff replacements applied; pytest preserved; output YAML parses.",
        "Ruff is not version-pinned by the current transformer or a MiniCI version catalog.",
    ]


def validate_a2():
    command = [
        "accelerate",
        "--path",
        "<isolated A2 copy>",
        "--apply",
        "--format",
        "json",
    ]
    with tempfile.TemporaryDirectory(prefix="minici-opt-a2-") as tmp:
        repo = copy_fixture("A2", Path(tmp) / "repo")
        value = receipt(run([*command[:1], "--path", repo, *command[3:]]), "A2")
        text = workflow_text(repo)
        ids = edit_ids(value)
        require("MINICI-RUST-012C" in ids and "MINICI-RUST-012E" in ids,
                "expected Biome and cargo-nextest rule IDs")
        require("npx --yes @biomejs/biome lint ." in text, "Biome lint command missing")
        require("npx --yes @biomejs/biome format ." in text, "Biome format command missing")
        require("cargo nextest run" in text and "cargo test --doc" in text,
                "nextest must retain doctests")
        require("npm install" in text, "dependency install step unexpectedly removed")
        validate_yaml(repo / ".github/workflows/ci.yml")
    return command, value, [
        "Separate Biome lint/format and cargo-nextest replacements applied; doctest and install steps preserved.",
        "Biome uses an unpinned npm package; nextest installer action is not pinned to a release tag.",
    ]


def validate_a3():
    before = workflow_text(FIXTURES / "A3")
    command = [
        "accelerate",
        "--path",
        FIXTURES / "A3",
        "--format",
        "json",
    ]
    value = receipt(run(command), "A3")
    rust_edits = sorted(rule for rule in edit_ids(value) if rule.startswith("MINICI-RUST"))
    require(not rust_edits, f"already accelerated workflow got duplicate Rust replacements: {rust_edits}")
    require(workflow_text(FIXTURES / "A3") == before, "preview modified the already-accelerated fixture")
    return command, value, [
        "No Rust-tool replacement rules were emitted; existing workflow was not modified.",
        f"Non-Rust guardrail edits may still be proposed: {sorted(edit_ids(value))}.",
    ]


def validate_a4():
    command = [
        "accelerate",
        "--path",
        "<isolated A4 copy>",
        "--apply",
        "--rust-everywhere",
        "--format",
        "json",
    ]
    with tempfile.TemporaryDirectory(prefix="minici-opt-a4-") as tmp:
        repo = copy_fixture("A4", Path(tmp) / "repo")
        value = receipt(run([*command[:1], "--path", repo, *command[3:]]), "A4")
        require("MINICI-RUST-EVERYWHERE-013" in edit_ids(value),
                "expected the Rust-everywhere conversion edit")
        text = workflow_text(repo)
        require("cargo build --release --manifest-path .minici/rust-everywhere/" in text,
                "workflow does not invoke the generated Rust crate")
        crates = list((repo / ".minici/rust-everywhere").glob("*/Cargo.toml"))
        require(crates, "generated Rust crate manifest missing")
        validate_yaml(repo / ".github/workflows/ci.yml")
        check = subprocess.run(
            ["cargo", "check", "--manifest-path", str(crates[0])],
            cwd=repo,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=180,
        )
        require(check.returncode == 0, f"generated crate cargo check failed: {check.stderr[-1200:]}")
    return command, value, [
        "Rust crate emitted, workflow rewritten, YAML parsed, and generated crate cargo check passed.",
    ]


def validate_s1():
    command = [
        "shrink",
        "--path",
        FIXTURES / "S1",
        "--format",
        "json",
    ]
    original = workflow_text(FIXTURES / "S1")
    value = receipt(run(command), "S1")
    ids = edit_ids(value)
    expected = {"MINICI-SHRINK-001", "MINICI-SHRINK-002", "MINICI-SHRINK-003",
                "MINICI-SHRINK-004", "MINICI-SHRINK-005"}
    require(expected.issubset(ids), f"missing applicable shrink rules: {sorted(expected - ids)}")
    require(value.get("verified_diff") is not None, "shadow DiffReport missing")
    require(workflow_text(FIXTURES / "S1") == original, "preview modified its input fixture")
    validate_yaml(FIXTURES / "S1/.github/workflows/ci.yml")
    return command, value, [
        f"Preview emitted {len(ids)} edits and a shadow DiffReport; source fixture stayed unchanged.",
        f"Duplicate npm test steps remain ({original.count('npm test')}); no dedup rule is implemented.",
        "The current shrink engine does not add docs-only path filters.",
    ]


def validate_s2():
    command = [
        "shrink",
        "--path",
        "<isolated S2 copy>",
        "--apply",
        "--format",
        "json",
    ]
    with tempfile.TemporaryDirectory(prefix="minici-opt-s2-") as tmp:
        repo = copy_fixture("S2", Path(tmp) / "repo")
        original = workflow_text(repo)
        init_git(repo)
        value = receipt(run(["shrink", "--path", repo, "--apply", "--format", "json"]), "S2")
        updated = workflow_text(repo)
        diff = git_diff(repo)
        require(updated != original and diff, "apply did not produce a workflow diff")
        for required in ("npm ci", "npm test"):
            require(required in updated, f"required workflow command was removed: {required}")
        require(updated.count("npm test") == 2, "shrink unexpectedly removed a duplicate test step")
        require("cancel-in-progress:" in updated, "concurrency guard missing after apply")
        require("timeout-minutes: 30" in updated, "timeout guard missing after apply")
        require("fetch-depth: 1" in updated, "shallow checkout missing after apply")
        require("retention-days: 7" in updated, "artifact retention missing after apply")
        validate_yaml(repo / ".github/workflows/ci.yml")
        diff_report = value.get("verified_diff", {})
        require(diff_report, "apply receipt omitted the before/after DiffReport")
        computed = {
            "base": diff_report.get("base_monthly_compute_usd"),
            "head": diff_report.get("head_monthly_compute_usd"),
            "delta": diff_report.get("delta_monthly_compute_usd"),
        }
        breakdown_before = run(
            ["breakdown", "--path", FIXTURES / "S2", "--format", "json", "--dev-hourly-rate", "0"]
        )
        breakdown_after = run(
            ["breakdown", "--path", repo, "--format", "json", "--dev-hourly-rate", "0"]
        )
        require(breakdown_before.returncode == 0 and breakdown_after.returncode == 0,
                "pre/post breakdown command failed")
        try:
            before_json = json.loads(breakdown_before.stdout)
            after_json = json.loads(breakdown_after.stdout)
            before_cost = float(before_json["gross_compute_cost_per_run_usd"])
            after_cost = float(after_json["gross_compute_cost_per_run_usd"])
        except (json.JSONDecodeError, KeyError, TypeError, ValueError):
            before_cost = after_cost = None
        require(before_cost is not None and after_cost is not None,
                "could not extract pre/post breakdown compute costs")
        require(after_cost < before_cost,
                f"expected lower post-shrink compute cost, got {before_cost} -> {after_cost}")
    return command, value, [
        f"Applied changes are isolated, Git diff is nonempty, YAML parses, and required test commands remain.",
        f"Shadow monthly compute base/head/delta: {computed['base']}/{computed['head']}/{computed['delta']}.",
        f"Breakdown per-run compute before/after: {before_cost}/{after_cost}.",
        f"Post-apply compute decreased from ${before_cost:.3f} to ${after_cost:.3f} per run.",
    ]


VALIDATORS = {
    "M1": validate_m1,
    "M2": validate_m2,
    "M3": validate_m3,
    "A1": validate_a1,
    "A2": validate_a2,
    "A3": validate_a3,
    "A4": validate_a4,
    "S1": validate_s1,
    "S2": validate_s2,
}


def markdown_report(results):
    lines = [
        "# MiniCI Optimization Engine Validation",
        "",
        "Fixtures and per-unit assertions are committed under `crates/minici/tests/fixtures/opt_engines/`.",
        "",
        "| Unit | Scenario | Status |",
        "|---|---|---|",
    ]
    for unit, name, status, command, metrics, note in results:
        lines.append(f"| {unit} | {name} | {status} |")
    lines.extend(["", "## Assertions and observations", ""])
    for unit, name, status, command, metrics, note in results:
        lines.extend([f"### {unit}: {name}", "", f"- Status: **{status}**",
                      f"- Command: `minici {' '.join(str(item).replace(str(ROOT) + '/', '') for item in command)}`"])
        lines.extend(f"- {item}" for item in metrics)
        if note:
            lines.append(f"- Failure detail: {note}")
        lines.append("")

    actionlint = shutil.which("actionlint")
    act = shutil.which("act")
    lines.extend([
        "## Validation scope limits",
        "",
        f"- GitHub Actions schema validation: {'available: ' + actionlint if actionlint else 'not run (actionlint is not installed)'}",
        f"- `act` execution: {'available: ' + act if act else 'not run (act is not installed)'}",
        "- Tool-version pinning: current Rust tool replacements do not define a curated Ruff/Biome/nextest version catalog.",
        "- Shrink does not currently remove duplicate steps or add docs-only path filters.",
        "- Provider-switching TCO is not emitted for same-provider ARM64 runner migrations.",
        "",
    ])
    counts = {status: sum(1 for row in results if row[2] == status)
              for status in ("PASS", "FAIL", "INCONCLUSIVE", "BLOCKED")}
    lines.extend([
        f"- Total units: {len(results)}",
        f"- Passed: {counts['PASS']}",
        f"- Failed: {counts['FAIL']}",
        f"- Inconclusive: {counts['INCONCLUSIVE']}",
        f"- Blocked: {counts['BLOCKED']}",
    ])
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--unit", choices=UNIT_NAMES, help="run one independently recordable unit")
    args = parser.parse_args()
    if not BIN.is_file():
        raise SystemExit(f"MiniCI binary is missing: run `cd crates/minici && cargo build --bin minici`")

    units = [args.unit] if args.unit else list(UNIT_NAMES)
    results = []
    for unit in units:
        name = UNIT_NAMES[unit]
        print(f"\n[{unit}] {name}")
        try:
            result = VALIDATORS[unit]()
            if len(result) == 4:
                command, value, metrics, status = result
            else:
                command, value, metrics = result
                status = "PASS"
            note = ""
        except CheckFailure as exc:
            command = []
            value = {}
            metrics = []
            note = str(exc)
            status = "INCONCLUSIVE" if unit == "M3" and (
                "differs from GitHub HEAD" in note or "unavailable" in note
            ) else "FAIL"
        for metric in metrics:
            print(f"  {metric}")
        if note:
            print(f"  {status}: {note}")
        else:
            print(f"  {status}: {value.get('edits_count', 0)} edit(s)")
        results.append((unit, name, status, command, metrics, note))

    if not args.unit:
        REPORT.parent.mkdir(parents=True, exist_ok=True)
        REPORT.write_text(markdown_report(results))
        print(f"\nWrote {REPORT.relative_to(ROOT)}")
    if any(row[2] == "FAIL" for row in results):
        raise SystemExit(1)
    if any(row[2] in {"INCONCLUSIVE", "BLOCKED"} for row in results):
        raise SystemExit(2)


if __name__ == "__main__":
    main()
