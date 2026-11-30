# MiniCI Compatibility Matrix

Every cell comes from a real run. Status values:

- `tested-pass`: ran, exit code 0.
- `tested-fail`: ran, non-zero exit. The error is recorded.
- `untested`: not run. The reason is given.

Versions: release `v0.9.2` (release assets and `scripts/install.sh` pinned with `MINICI_VERSION=v0.9.2`), and the branch build from commit `1982f72` (installer fix, see below).

Checks per target: **install.sh** (pinned installer), **asset** (the release binary run directly, no installer), **--version**, **--help**, and **offline** (`minici shrink --path <fixture>` on a sample workflow, no network).

## 1. Local (macOS arm64, Darwin 24.1.0)

| Method | Result | Notes |
|---|---|---|
| `cargo build --locked --release` (`crates/minici`) | tested-pass | `minici 0.9.2` |
| Release asset `minici-macos-aarch64` via `scripts/install.sh` (pinned v0.9.2) | tested-pass | SHA-256 verified against `SHA256SUMS.txt`; `--version`, `--help`, offline all pass |
| `scripts/install.sh` with default (latest) version | tested-pass | Installs `minici 0.9.2` |
| `cargo install --locked --path crates/minici` | tested-pass | `--version`, `--help`, offline all pass |
| Windows (local) | untested | No Windows host available here |

## 2. Docker (linux/amd64 and linux/arm64, arm64 host, amd64 emulated)

Each cell runs the pinned installer, then tests the release asset directly, then runs the checks on the installed binary. Prerequisites (`bash`, `curl`, `ca-certificates`) are installed in the container first.

| Image | Arch | libc | install.sh | asset | --version | --help | offline |
|---|---|---|---|---|---|---|---|
| ubuntu:20.04 | amd64 | glibc 2.31 | tested-fail | tested-fail | untested | untested | untested |
| ubuntu:20.04 | arm64 | glibc 2.31 | tested-fail | tested-fail | untested | untested | untested |
| ubuntu:22.04 | amd64 | glibc 2.35 | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| ubuntu:22.04 | arm64 | glibc 2.35 | tested-fail | tested-fail | untested | untested | untested |
| ubuntu:24.04 | amd64 | glibc 2.39 | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| ubuntu:24.04 | arm64 | glibc 2.39 | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| debian:12 | amd64 | glibc 2.36 | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| debian:12 | arm64 | glibc 2.36 | tested-fail | tested-fail | untested | untested | untested |
| alpine:3.20 (musl) | amd64 | musl | tested-fail | tested-fail | untested | untested | untested |
| alpine:3.20 (musl) | arm64 | musl | tested-fail | tested-fail | untested | untested | untested |
| amazonlinux:2023 | amd64 | glibc 2.34 | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| amazonlinux:2023 | arm64 | glibc 2.34 | tested-fail | tested-fail | untested | untested | untested |
| fedora:41 | amd64 | glibc 2.40 | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| fedora:41 | arm64 | glibc 2.40 | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |

### Failure causes

- **`linux-aarch64` asset needs GLIBC_2.39** (`version 'GLIBC_2.39' not found`). Fails on ubuntu:22.04, debian:12, amazonlinux:2023 (all arm64). Passes on glibc 2.39+ (ubuntu:24.04, fedora:41).
- **`linux-x86_64` asset fails on glibc 2.31** (ubuntu:20.04: `GLIBC_2.32`–`2.34` not found). Runs on glibc 2.34 and newer.
- **musl (alpine:3.20)**: the glibc binary can't load (`Could not open '/lib64/ld-linux-x86-64.so.2'` on amd64; `cannot execute: required file not found` on arm64). No musl build is published.
- **Installer fallback in minimal images**: when the prebuilt binary won't run, `install.sh` falls back to a source build. That needs `git` and `cargo`, which none of these base images have, so the fallback fails with `git: command not found` (exit 127). A minimal container therefore cannot install MiniCI from the release at all.

## 3. GitHub-hosted runners (`matrix.yml`, branch `factory/compat`, run 45425671975, commit `c2ab953`)

| Runner | Build | --version | --help | offline | Installer (unix) | Status |
|---|---|---|---|---|---|---|
| ubuntu-22.04 (x64) | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| ubuntu-24.04 (x64) | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| ubuntu-22.04-arm | tested-pass | tested-pass | tested-pass | tested-pass | tested-fail (GLIBC_2.39) | tested-fail |
| ubuntu-24.04-arm | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| macos-15-intel | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass | tested-pass |
| macos-14 | untested | untested | untested | untested | untested | untested (run cancelled after 1 s) |
| macos-15 | untested | untested | untested | untested | untested | untested (run cancelled after 15 min) |
| windows-2022 | tested-pass | tested-pass | tested-pass | tested-pass | untested (no PowerShell path) | tested-pass for build/CLI |
| windows-2025 | tested-pass | tested-pass | tested-pass | tested-pass | untested (no PowerShell path) | tested-pass for build/CLI |
| windows-11-arm | tested-pass | tested-pass | tested-pass | tested-pass | untested (no PowerShell path) | tested-pass for build/CLI |

macOS 13 is not in the matrix: the runner was retired and replaced by `macos-15-intel` in `c2ab953`.

## 4. Fixes on this branch (not yet verified on GitHub)

Already on `release/v1.0.0`, which supersedes both fixes below: the Linux assets are static musl builds (no glibc floor), and `install.sh` already verifies the prebuilt and fails on a broken `--version`. The release line's `release.yml` and `install.sh` were kept during the merge.

- `scripts/install.sh`: runs the verified prebuilt binary's `--version` before installing it. If it won't run, the installer falls back to a source build and says so. The final version check is no longer hidden inside `echo $(...)`, so a broken binary now fails the script. Verified locally on macOS (success path); the fallback path is exercised by the Docker runs above.
- `.github/workflows/release.yml`: `linux-aarch64` is now built on `ubuntu-22.04-arm` (glibc 2.35) instead of `ubuntu-24.04-arm`. Takes effect on the next release. v0.9.2's aarch64 asset is still GLIBC 2.39.

## 5. Windows

| Item | Status |
|---|---|
| Windows x86_64 binary (`minici-windows-x86_64.exe`) | Exists in the v0.9.2 release, built by `release.yml` on `windows-latest` |
| Windows arm64 binary | Missing: built in `matrix.yml` (`windows-11-arm`) but not published by `release.yml` |
| PowerShell install script | Missing: no `.ps1` in the repo |
| `install.sh` on Windows | Not supported: rejects MSYS/MINGW ("Unsupported OS") |
| Documented Windows install path | Missing: only `cargo install --git` is suggested |

## Reproduce

```sh
# macOS
cargo build --locked --release --manifest-path crates/minici/Cargo.toml
MINICI_VERSION=v0.9.2 MINICI_INSTALL_DIR=/tmp/minici-bin bash scripts/install.sh
/tmp/minici-bin/minici --version

# Docker (per image, per arch)
docker run --rm --platform linux/amd64 -v "$PWD/scripts/install.sh:/install.sh:ro" ubuntu:22.04 \
  sh -c 'apt-get update -qq && apt-get install -y -qq curl ca-certificates bash >/dev/null && MINICI_VERSION=v0.9.2 MINICI_INSTALL_DIR=/opt/m bash /install.sh && /opt/m/minici --version'
```
