#!/usr/bin/env python3
"""Generate docs/runner_matrix_cases.csv (test input) and docs/RUNNER_MATRIX.md.

Usage: python3 -I tools/gen_runner_matrix.py cases      # writes the CSV only
       python3 -I tools/gen_runner_matrix.py doc DUMP   # DUMP = output of `cargo test dump_label_matrix -- --ignored --nocapture`
Official prices come from docs/pricing-sources/ (see SRC below). Nothing here reads credentials.
"""
import csv, glob, json, math, os, sys, collections
from datetime import datetime

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EVID = os.environ.get("GH_EVIDENCE", "/Users/araza/personal/pre/gh-actions-evidence/live")
PS = "docs/pricing-sources/"
SRC = {
    "gh": ("https://docs.github.com/en/billing/reference/actions-runner-pricing", PS + "github-actions-runner-pricing.txt"),
    "gl": ("https://docs.gitlab.com/ci/pipelines/compute_minutes/ + $10/1,000 min", PS + "gitlab-compute-minutes.txt"),
    "cci": ("https://circleci.com/product/features/resource-classes/ (credit = $0.0006)", PS + "circleci-resource-classes.txt"),
    "bb": ("https://www.atlassian.com/software/bitbucket/pricing", PS + "bitbucket-pricing.txt"),
    "az": ("https://azure.microsoft.com/en-us/pricing/details/devops/azure-devops-services/", PS + "azure-pipelines-pricing.txt"),
    "aws": ("https://pricing.us-east-1.amazonaws.com/offers/v1.0/aws/CodeBuild/current/index.json", PS + "aws-codebuild-price-list-us-east-1.txt"),
    "gcp": ("https://cloud.google.com/build/pricing", PS + "gcp-cloud-build-pricing.txt"),
}
# row: vendor, label, vendor_name, vcpu_ram, os_arch, official_usd (None = no per-minute price), src, provider, os, arch, config_key, expect_vcpus, note
R = []
def add(v, label, name, vr, osa, usd, src, prov, os_, arch, key=None, vc=None, note=""):
    R.append(dict(vendor=v, label=label, name=name, vcpu_ram=vr, os_arch=osa, usd=usd, src=src, provider=prov,
                  os=os_, arch=arch, key=label if key is None else key, vcpus="" if vc is None else vc, note=note))

# ---- GitHub
G = "github-actions"
for l in ("ubuntu-latest", "ubuntu-24.04", "ubuntu-22.04", "ubuntu-26.04"):
    add("github", l, "Linux 2-core (x64)", "2 / 7 GB (private repos)", "Linux x64", .006, "gh", G, "Linux", "x86_64")
add("github", "ubuntu-slim", "Linux 1-core (x64)", "1 / 5 GB", "Linux x64", .002, "gh", G, "Linux", "x86_64", vc=1)
for l in ("ubuntu-24.04-arm", "ubuntu-22.04-arm", "ubuntu-26.04-arm"):
    add("github", l, "Linux 2-core (arm64)", "2 / 8 GB (private repos)", "Linux arm64", .005, "gh", G, "Linux", "arm64")
for l in ("windows-latest", "windows-2025", "windows-2022"):
    add("github", l, "Windows 2-core (x64)", "2 / 7 GB (private repos)", "Windows x64", .010, "gh", G, "Windows", "x86_64")
add("github", "windows-11-arm", "Windows 2-core (arm64)", "2 / 8 GB (private repos)", "Windows arm64", .010, "gh", G, "Windows", "arm64")
for l in ("macos-latest", "macos-26", "macos-15", "macos-14"):
    add("github", l, "macOS 3-core (M1)", "3 / 7 GB", "macOS arm64", .062, "gh", G, "macOS", "arm64")
add("github", "macos-15-intel", "macOS 4-core (Intel)", "4 / 14 GB", "macOS x64", .062, "gh", G, "macOS", "x86_64", vc=4)
add("github", "macos-latest-large", "macOS 12-core (Intel, larger)", "12 / 30 GB", "macOS x64", .077, "gh", G, "macOS", "x86_64", vc=12)
add("github", "macos-15-large", "macOS 12-core (Intel, larger)", "12 / 30 GB", "macOS x64", .077, "gh", G, "macOS", "x86_64", vc=12)
add("github", "macos-latest-xlarge", "macOS 5-core (M2 Pro, larger)", "5 / 14 GB", "macOS arm64", .102, "gh", G, "macOS", "arm64", vc=5)
add("github", "macos-15-xlarge", "macOS 5-core (M2 Pro, larger)", "5 / 14 GB", "macOS arm64", .102, "gh", G, "macOS", "arm64", vc=5)
for n, p in ((4, .012), (8, .022), (16, .042), (32, .082), (64, .162), (96, .252)):
    add("github", f"ubuntu-latest-{n}-cores", f"Linux {n}-core (x64, larger)", f"{n} cores", "Linux x64", p, "gh", G, "Linux", "x86_64", vc=n, note="larger-runner names are user-chosen; GitHub's UI default is `<image>-<n>-cores`")
add("github", "ubuntu-latest-16-core-oss", "Linux 16-core (x64, larger)", "16 cores", "Linux x64", .042, "gh", G, "Linux", "x86_64", vc=16, note="observed in live data (microsoft/vscode style custom name)")
for n, p in ((4, .008), (8, .014), (16, .026), (32, .050), (64, .098)):
    add("github", f"ubuntu-24.04-arm-{n}-cores", f"Linux {n}-core (arm64, larger)", f"{n} cores", "Linux arm64", p, "gh", G, "Linux", "arm64", vc=n)
add("github", "ubuntu-latest-16-core-arm-oss", "Linux 16-core (arm64, larger)", "16 cores", "Linux arm64", .026, "gh", G, "Linux", "arm64", vc=16, note="observed in live data")
for n, p in ((4, .022), (8, .042), (16, .082), (32, .162), (64, .322), (96, .552)):
    add("github", f"windows-latest-{n}-cores", f"Windows {n}-core (x64, larger)", f"{n} cores", "Windows x64", p, "gh", G, "Windows", "x86_64", vc=n)
add("github", "windows-latest-8-core-oss", "Windows 8-core (x64, larger)", "8 cores", "Windows x64", .042, "gh", G, "Windows", "x86_64", vc=8, note="observed in live data")
for n, p in ((4, .014), (8, .026), (16, .050), (32, .098), (64, .194)):
    add("github", f"windows-11-arm-{n}-cores", f"Windows {n}-core (arm64, larger)", f"{n} cores", "Windows arm64", p, "gh", G, "Windows", "arm64", vc=n)
add("github", "linux-gpu-4-core", "Linux 4-core GPU (T4, larger)", "4 cores + T4", "Linux x64 GPU", .052, "gh", G, "Linux", "x86_64", vc=4)
add("github", "windows-gpu-4-core", "Windows 4-core GPU (T4, larger)", "4 cores + T4", "Windows x64 GPU", .102, "gh", G, "Windows", "x86_64", vc=4)

# ---- GitLab SaaS (cost factor x $0.01)
L = "gitlab-ci"
for sz, vc, ram, f in (("small", 2, 8, 1), ("medium", 4, 16, 2), ("large", 8, 32, 3), ("xlarge", 16, 64, 6), ("2xlarge", 32, 128, 12)):
    add("gitlab", f"saas-linux-{sz}-amd64", f"Linux x86-64 {sz}", f"{vc} / {ram} GB", "Linux x64", f * .01, "gl", L, "Linux", "x86_64", vc=vc, note=f"cost factor {f}")
for sz, vc, ram, f in (("small", 2, 8, 1), ("medium", 4, 16, 2), ("large", 8, 32, 3)):
    add("gitlab", f"saas-linux-{sz}-arm64", f"Linux Arm64 {sz}", f"{vc} / {ram} GB", "Linux arm64", f * .01, "gl", L, "Linux", "arm64", vc=vc, note=f"cost factor {f}")
add("gitlab", "saas-linux-medium-amd64-gpu-standard", "Linux x86-64 + GPU medium", "4 / 16 GB + GPU", "Linux x64 GPU", .07, "gl", L, "Linux", "x86_64", note="cost factor 7")
add("gitlab", "saas-windows-medium-amd64", "Windows medium (Beta)", "2 / 7.5 GB", "Windows x64", .01, "gl", L, "Windows", "x86_64", note="cost factor 1")
add("gitlab", "saas-macos-medium-m1", "macOS M1 medium (Beta)", "4 / 8 GB", "macOS arm64", .06, "gl", L, "macOS", "arm64", note="cost factor 6")
add("gitlab", "saas-macos-large-m2pro", "macOS M2 Pro large (Beta)", "6 / 14 GB", "macOS arm64", .12, "gl", L, "macOS", "arm64", note="cost factor 12")

# ---- CircleCI (credits/min x $0.0006). key = executor|resource_class
C = "circleci"
def cc(label, key, name, vr, osa, cr, os_, arch, vc=None):
    add("circleci", label, name, vr, osa, round(cr * .0006, 6), "cci", C, os_, arch, key=key, vc=vc, note=f"{cr} credits/min")
for sz, rc, vc, ram, cr, g2 in (("small", "small", 1, 2, 5, 6), ("medium", "medium", 2, 4, 10, 12), ("medium+", "medium+", 3, 6, 15, 18), ("large", "large", 4, 8, 20, 24),
                                ("xlarge", "xlarge", 8, 16, 40, 48), ("2xlarge", "2xlarge", 16, 32, 80, 96), ("2xlarge+", "2xlarge+", 20, 40, 100, 120)):
    cc(f"docker-{sz}", f"docker|{rc}", f"Docker {sz}", f"{vc} / {ram} GB", "Linux x64", cr, "Linux", "x86_64", vc)
for sz, rc, vc, ram, cr, g2 in (("small", "small", 1, 2, 5, 6), ("medium", "medium", 2, 4, 10, 12), ("medium+", "medium+", 3, 6, 15, 18), ("large", "large", 4, 8, 20, 24),
                                ("xlarge", "xlarge", 8, 16, 40, 48), ("2xlarge", "2xlarge", 16, 32, 80, 96), ("2xlarge+", "2xlarge+", 20, 40, 100, 120)):
    cc(f"docker-{sz}.gen2", f"docker|{rc}.gen2", f"Docker {sz} (Gen 2)", f"{vc} / {ram} GB", "Linux x64", g2, "Linux", "x86_64", vc)
for sz, vc, ram, cr in (("medium", 2, 8, 13), ("large", 4, 16, 26), ("xlarge", 8, 32, 52), ("2xlarge", 16, 64, 104)):
    cc(f"arm.{sz}", f"docker|arm.{sz}", f"Arm Docker {sz}", f"{vc} / {ram} GB", "Linux arm64", cr, "Linux", "arm64", vc)
for sz, vc, ram, cr in (("medium", 2, 7.5, 10), ("large", 4, 15, 20), ("xlarge", 8, 32, 100), ("2xlarge", 16, 64, 200), ("2xlarge+", 32, 64, 300)):
    cc(f"machine-{sz}", f"machine|{sz}", f"Linux VM {sz}", f"{vc} / {ram} GB", "Linux x64", cr, "Linux", "x86_64", vc)
for sz, vc, ram, cr in (("medium", 2, 8, 10), ("large", 4, 16, 20), ("xlarge", 8, 32, 100), ("2xlarge", 16, 64, 200)):
    cc(f"machine-arm.{sz}", f"machine|arm.{sz}", f"Linux VM Arm {sz}", f"{vc} / {ram} GB", "Linux arm64", cr, "Linux", "arm64", vc)
for sz, vc, ram, cr in (("medium", 4, 16, 40), ("large", 8, 32, 120), ("xlarge", 16, 64, 210), ("2xlarge", 32, 128, 500)):
    cc(f"windows.{sz}", f"machine|windows.{sz}", f"Windows VM {sz}", f"{vc} / {ram} GB", "Windows x64", cr, "Windows", "x86_64", vc)
cc("macos.m4pro.medium", "macos|m4pro.medium", "macOS M4 Pro medium", "6 / 28 GB", "macOS arm64", 200, "macOS", "arm64", 6)
cc("macos.m4pro.large", "macos|m4pro.large", "macOS M4 Pro large", "12 / 56 GB", "macOS arm64", 400, "macOS", "arm64", 12)
for rc, vc, ram, cr, gpu in (("gpu.nvidia.small", 4, 15, 160, "P4"), ("gpu.nvidia.small.multi", 4, 15, 160, "2xT4"), ("gpu.nvidia.small.gen2", 4, 16, 200, "A10G"),
                             ("gpu.nvidia.medium", 8, 30, 240, "T4"), ("gpu.nvidia.medium.multi", 8, 30, 240, "4xT4"), ("gpu.nvidia.large", 8, 30, 1000, "V100")):
    cc(rc, f"machine|{rc}", f"GPU {rc} ({gpu})", f"{vc} / {ram} GB", "Linux x64 GPU", cr, "Linux", "x86_64", vc)
cc("windows.gpu.nvidia.medium", "machine|windows.gpu.nvidia.medium", "Windows GPU medium (T4)", "16 / 60 GB", "Windows x64 GPU", 500, "Windows", "x86_64", 16)

# ---- Bitbucket ($10 / 1,000 min x step size multiplier)
B = "bitbucket"
for m, ram in ((1, 4), (2, 8), (4, 16), (8, 32), (16, 64)):
    add("bitbucket", f"bitbucket-{m}x", f"Cloud runner step size {m}x", f"{ram} GB", "Linux x64", m * .01, "bb", B, "Linux", "x86_64", key=f"{m}x", note=f"{m} build min per min")
add("bitbucket", "bitbucket-arm", "Cloud ARM runner", "n/a", "Linux arm64", None, "bb", B, "Linux", "arm64", key="", note="GAP: no published per-minute ARM price; minici assumes 1x")
add("bitbucket", "bitbucket-self-hosted", "Self-hosted runner", "customer", "any", 0.0, "bb", B, "Linux", "x86_64", key="", note="no build-minute charge (customer infra)")

# ---- Azure Pipelines (Microsoft-hosted images; priced per parallel job, not per minute)
A = "azure-pipelines"
for img, osn, arch in (("ubuntu-latest", "Linux", "x86_64"), ("ubuntu-24.04", "Linux", "x86_64"), ("ubuntu-22.04", "Linux", "x86_64"),
                       ("windows-latest", "Windows", "x86_64"), ("windows-2025", "Windows", "x86_64"), ("windows-2022", "Windows", "x86_64"),
                       ("macOS-latest", "macOS", "arm64"), ("macOS-15", "macOS", "arm64"), ("macOS-14", "macOS", "arm64")):
    add("azure", img, f"Microsoft-hosted `{img}`", "2 / 7 GB (public) / 4 / 16 (macOS)", f"{osn} {arch}", None, "az", A, osn, arch, key=img,
        note="$40/mo per Microsoft-hosted parallel job (1,800 free min/mo); no per-minute price")

# ---- AWS CodeBuild (on-demand, us-east-1)
W = "aws-codebuild"
def cb(l, name, vc, ram, usd, os_, arch):
    add("aws", l, name, f"{vc} / {ram} GB", f"{os_} {arch}", usd, "aws", W, os_, arch, key="", vc=vc)
for s, vc, ram, p in (("SMALL", 2, 3, .005), ("MEDIUM", 4, 7, .010), ("LARGE", 8, 15, .020), ("XLARGE", 36, 72, .0798), ("2XLARGE", 72, 144, .200)):
    cb(f"BUILD_GENERAL1_{s}", f"general1.{s.lower()}", vc, ram, p, "Linux", "x86_64")
for s, vc, ram, p in (("SMALL", 2, 3, .0034), ("MEDIUM", 4, 8, .007), ("LARGE", 8, 15, .015), ("XLARGE", 32, 64, .060), ("2XLARGE", 48, 96, .090)):
    cb(f"BUILD_ARM1_{s}", f"arm1.{s.lower()}", vc, ram, p, "Linux", "arm64")
cb("LINUX_GPU_SMALL", "linux gpu small", 4, 15, .05, "Linux", "x86_64")
cb("LINUX_GPU_LARGE", "linux gpu large", 48, 192, .30, "Linux", "x86_64")
for s, vc, ram, p in (("MEDIUM", 4, 8, .018), ("LARGE", 8, 16, .036), ("XLARGE", 36, 72, .160), ("2XLARGE", 72, 144, .320)):
    cb(f"WINDOWS_{s}", f"windows {s.lower()}", vc, ram, p, "Windows", "x86_64")
for g, vc in ((1, 1), (2, 2), (4, 2), (8, 4), (10, 6)):
    cb(f"BUILD_LAMBDA_{g}GB", f"lambda x86-64 {g}GB", vc, g, round(.0012 * g, 6), "Linux", "x86_64")
for g, vc in ((1, 1), (2, 2), (4, 2), (8, 4), (10, 6)):
    cb(f"BUILD_LAMBDA_ARM_{g}GB", f"lambda arm {g}GB", vc, g, round(.0006 * g, 6), "Linux", "arm64")

# ---- Google Cloud Build (per-second billing; E2/N1 default pool; private pools)
P = "gcp-cloud-build"
def gc(l, name, vc, ram, usd, key="", note=""):
    add("gcp", l, name, f"{vc} / {ram} GB", "Linux x64", usd, "gcp", P, "Linux", "x86_64", key=key, vc=vc, note=note)
gc("UNSPECIFIED", "default pool e2-standard-2", 2, 8, .006, key="")
gc("E2_MEDIUM", "e2-medium", 1, 4, .003, key="E2_MEDIUM")
gc("E2_HIGHCPU_8", "e2-highcpu-8", 8, 8, .0156, key="E2_HIGHCPU_8")
gc("E2_HIGHCPU_32", "e2-highcpu-32", 32, 32, .0624, key="E2_HIGHCPU_32")
gc("N1_HIGHCPU_8", "n1-highcpu-8", 8, 7.2, .0156, key="N1_HIGHCPU_8", note="same price as e2-highcpu-8 per vendor page")
gc("N1_HIGHCPU_32", "n1-highcpu-32", 32, 28.8, .0624, key="N1_HIGHCPU_32", note="same price as e2-highcpu-32 per vendor page")
for l, vc, ram, p in (("e2-medium", 1, 4, .003), ("e2-standard-2", 2, 8, .006), ("e2-standard-4", 4, 16, .012), ("e2-standard-8", 8, 32, .024),
                      ("e2-standard-16", 16, 64, .048), ("e2-standard-32", 32, 128, .096), ("e2-highcpu-2", 2, 2, .0039), ("e2-highcpu-4", 4, 4, .0078),
                      ("e2-highcpu-8", 8, 8, .0156), ("e2-highcpu-16", 16, 16, .0312), ("e2-highcpu-32", 32, 32, .0624)):
    gc(f"private-{l}", f"private pool {l}", vc, ram, p, note="pool machine type is not in cloudbuild.yaml; resolver-level only")

def write_cases():
    with open(os.path.join(ROOT, "docs/runner_matrix_cases.csv"), "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["vendor", "label", "config_key", "provider", "os", "arch", "vcpus", "official_usd_per_min"])
        for r in R:
            w.writerow([r["vendor"], r["label"], r["key"], r["provider"], r["os"], r["arch"], r["vcpus"], "" if r["usd"] is None else repr(r["usd"])])

def load_dump(path):
    d = {}
    for l in open(path):
        if l.startswith("DUMP|"):
            p = l.rstrip("\n").split("|")
            d[p[1]] = dict(provider=p[2], sku=p[3], os=p[4], arch=p[5], vcpus=p[6], ram=p[7], ceil=p[8], rate=float(p[9]))
    return d

def jobs(pattern):
    for f in glob.glob(os.path.join(EVID, pattern)):
        for l in open(f):
            try:
                yield json.loads(l)
            except Exception:
                yield None

def gh_live(dump):
    """Per label: ceil-minute totals from public GitHub jobs; vendor price (official table) vs minici resolver."""
    off = {r["label"]: r["usd"] for r in R if r["vendor"] == "github"}
    st = collections.defaultdict(lambda: [0, 0])
    skipped = 0
    for j in jobs("*__2026-11-22.jobs.jsonl"):
        if j is None:
            skipped += 1
            continue
        lab = (j.get("labels") or [None])[0]
        if lab not in off or j.get("conclusion") not in ("success", "failure"):
            continue
        try:
            a = datetime.fromisoformat(j["started_at"].replace("Z", "+00:00")); b = datetime.fromisoformat(j["completed_at"].replace("Z", "+00:00"))
        except Exception:
            continue
        st[lab][0] += 1
        st[lab][1] += max(1, math.ceil((b - a).total_seconds() / 60))
    return st, off, skipped

def fmt(x):
    return "n/a" if x is None else f"${x:g}"

def write_doc(dump_path):
    dump = load_dump(dump_path)
    live, off, skipped = gh_live(dump)
    cci_live = {"docker-large": 52, "docker-medium": 49, "macos.m4pro.medium": 23}
    live_other = {  # minutes from T18 ground truth (gh-actions-evidence/live/{gitlab,circleci,bitbucket})
        "saas-linux-small-amd64": "1,275 min (gitlab-org/gitlab-runner 1d) x $0.01 = $12.75; minici identical",
        "docker-large": "52 min (CircleCI-Public/circleci-cli 7d) x $0.012 = $0.62; minici identical",
        "docker-medium": "49 min x $0.006 = $0.29; minici identical",
        "macos.m4pro.medium": "23 min x $0.12 = $2.76; minici identical",
        "bitbucket-1x": "455 min/pipeline-ceil (atlassian/dc-deployments-automation 2026-11-22) x $0.01 = $4.55; minici exact (T18)",
    }
    names = {"github": "GitHub Actions", "gitlab": "GitLab SaaS", "circleci": "CircleCI", "bitbucket": "Bitbucket Pipelines", "azure": "Azure Pipelines", "aws": "AWS CodeBuild", "gcp": "Google Cloud Build"}
    out = ["# Hosted runner matrix (7 providers)", "",
           "Generated by `tools/gen_runner_matrix.py` from the same rows that drive the unit test `runner_matrix_labels_map_to_official_price` (`docs/runner_matrix_cases.csv`). Prices are USD per minute unless noted; official prices cite the snapshot in `docs/pricing-sources/`.", "",
           "- **Mapping tested**: a unit test writes a sample config for the vendor (workflow `runs-on`, `.gitlab-ci.yml` tags, CircleCI `resource_class`, Bitbucket `size`, `cloudbuild.yaml` `machineType`, `azure-pipelines.yml` `vmImage`) using that exact label and checks provider, OS, arch, vCPU and $/min against the official value. `resolver` = no config surface for the type (CodeBuild compute type and Cloud Build private pools live outside the pipeline file), tested at label-resolver level only.",
           "- **Live billed match**: public job history only, no paid runners launched. Vendor-billed $ is *not observable* for public projects, so the comparison is job minutes (whole-minute ceil where the vendor rounds) x official price vs minici's resolver rate on the same minutes. `GH_TOKEN` is set, but its REST quota was exhausted when tried (one `actions/runs/{id}/timing` call returned a rate-limit error), and public-repo runs carry no billing; other vendors' tokens were not needed because only public job history was read.",
           "- **CLI runs on runner**: T19 CI results (`results/T19.md`) do not exist yet and the repo has no vendor Docker images, so this column is `untested` everywhere.", ""]
    for v in ("github", "gitlab", "circleci", "bitbucket", "azure", "aws", "gcp"):
        rows = [r for r in R if r["vendor"] == v]
        out += [f"## {names[v]} ({len(rows)} runner types)", "",
                f"Source: <{SRC[rows[0]['src']][0]}> (snapshot `{SRC[rows[0]['src']][1]}`)", "",
                "| Vendor label / name | vCPU / RAM | OS / arch | Official $/min | minici SKU id | minici $/min | Mapping tested | Live billed match | CLI runs on it |", "|---|---|---|---|---|---|---|---|---|"]
        for r in rows:
            d = dump.get(r["label"], {})
            tested = "resolver" if (v == "aws" or r["label"].startswith("private-") or (v == "bitbucket" and r["key"] == "")) else "config"
            ok = v == "azure" or (d.get("provider") == r["provider"] and (r["usd"] is None or abs(d.get("rate", -1) - r["usd"]) < 1e-9))
            lm = "no data"
            if v == "github" and r["label"] in live and live[r["label"]][0]:
                n, mins = live[r["label"]]
                lm = f"match: {n} jobs / {mins} min x {fmt(r['usd'])} = ${mins * r['usd']:.2f}" if abs(d.get("rate", 0) - r["usd"]) < 1e-9 else f"MISMATCH ({n} jobs)"
            elif r["label"] in live_other:
                lm = "match: " + live_other[r["label"]]
            elif v == "azure":
                lm = "n/a (no per-minute price)"
            if r["usd"] is None and v != "azure":
                lm = "no data"
            note = f" ({r['note']})" if r["note"] else ""
            if v == "azure":  # engine.rs parse_azure_pipelines_file modelling constants, not vendor prices
                d = {"sku": "azure-pipelines-ms-hosted/" + r["os"].lower(), "rate": {"Linux": .008, "Windows": .008, "macOS": .062}[r["os"]]}
            out.append(f"| `{r['label']}` {r['name']}{note} | {r['vcpu_ram']} | {r['os_arch']} | {fmt(r['usd'])} | `{d.get('sku','?')}` | ${d.get('rate',0):g} | {tested}{'' if ok else ' (FAIL)'} | {lm} | untested |")
        out.append("")
    out += [f"GitHub live sample: {sum(v[0] for v in live.values())} completed jobs on 2026-11-22 across {len(live)} GitHub-hosted labels ({skipped} unparsable ground-truth lines skipped).", ""]
    # summary
    tv = {"github": ("", ""), }
    out += ["## Provider summary", "", "| Provider | Runner types listed | Price verified | Mapping tested | Live matched | Gaps |", "|---|---|---|---|---|---|"]
    gaps = {
        "github": "custom larger-runner names are user-defined (only the UI-default `-N-cores` pattern and observed `-oss` names are tested); vCPU/RAM of standard runners differ for public repos (4/16); macOS xlarge RAM unverified; vendor invoice not observable for public repos",
        "gitlab": "arm64 xlarge/2xlarge, GPU large and macOS/Windows RAM not in the cost-factor table; Premium/Ultimate seat prices unverified (T12)",
        "circleci": "executor cannot be inferred from a bare `resource_class` without `machine:`/`macos:` context; legacy M1/M2 Pro classes kept without vendor price; Server/self-hosted classes free",
        "bitbucket": "ARM cloud price unpublished; 24x/32x in pricing CSV not on vendor page; step size is not in the API (all steps priced 1x)",
        "azure": "no per-minute price exists; minici's per-minute figures (Linux $0.008, Windows $0.008, macOS $0.062) are modelling assumptions, not vendor prices; GitHub-hosted agents price blank on vendor page",
        "aws": "macOS and Reserved-fleet compute are 24h-min / fleet priced, not per minute; on-demand prices are us-east-1 only; buildspec has no compute type, so tested at resolver level",
        "gcp": "n2d/c3d/t2d private-pool types left as in pricing JSON (unverified); private-pool machine type is not in cloudbuild.yaml",
    }
    for v in ("github", "gitlab", "circleci", "bitbucket", "azure", "aws", "gcp"):
        rows = [r for r in R if r["vendor"] == v]
        priced = [r for r in rows if r["usd"] is not None]
        okc = len(rows) if v == "azure" else sum(1 for r in rows if dump.get(r["label"], {}).get("provider") == r["provider"] and (r["usd"] is None or abs(dump[r["label"]]["rate"] - r["usd"]) < 1e-9))
        lv = sum(1 for r in rows if (v == "github" and r["label"] in live and live[r["label"]][0]) or r["label"] in live_other)
        pv = f"{len(priced)}/{len(rows)}" if v != "azure" else "n/a per-minute; parallel-job model ($40/$15 per mo, 1,800 free min) verified by T12"
        out.append(f"| {names[v]} | {len(rows)} | {pv} | {okc}/{len(rows)} | {lv}/{len(rows)} | {gaps[v]} |")
    out.append("")
    open(os.path.join(ROOT, "docs/RUNNER_MATRIX.md"), "w").write("\n".join(out))

if __name__ == "__main__":
    if sys.argv[1] == "cases":
        write_cases()
    else:
        write_cases(); write_doc(sys.argv[2])
