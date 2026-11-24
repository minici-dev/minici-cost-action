# MiniCI OS compatibility matrix

Generated from `scripts/os-smoke.sh` runs. Columns:

- **Install method**: `install.sh` against the latest published release (v0.9.2 asset), or `static` (binary only, no installer).
- **Commands**: all 21 entries of `os-smoke.sh cmds` (`version`, `help`, and the 19 subcommands from `minici --help`). Every Docker cell ran the same 21 commands against a two-commit fixture repo. A cell is PASS only when exit code is 0, output is non-empty, and there is no `panicked` or `error:` line. The per-command TSVs are in `results/T29-docker/cells/<image>-<arch>/cmds.tsv`.
- **Binary under test**: a static musl build of this commit (`rust:1-alpine`, `--locked --release`), not the published asset.

## Docker (run locally, Docker Desktop on an arm64 host; amd64 under emulation)

| target | arch | install method | installer | commands | notes |
|---|---|---|---|---|---|
| alpine:3.20 | amd64 | install.sh | PASS | 21/21 PASS | |
| alpine:3.20 | arm64 | install.sh | PASS | 21/21 PASS | |
| debian:11 | amd64 | install.sh | PASS | 21/21 PASS | Needed the archive.debian.org bullseye mirror: the security pool 404s git 2.30.2 |
| debian:11 | arm64 | install.sh | PASS | 21/21 PASS | Same as amd64 |
| debian:12 | amd64 | install.sh | PASS | 21/21 PASS | |
| debian:12 | arm64 | install.sh | PASS | 21/21 PASS | |
| ubuntu:20.04 | amd64 | install.sh | PASS | 21/21 PASS | |
| ubuntu:20.04 | arm64 | install.sh | PASS | 21/21 PASS | |
| ubuntu:22.04 | amd64 | install.sh | PASS | 21/21 PASS | |
| ubuntu:22.04 | arm64 | install.sh | PASS | 21/21 PASS | |
| ubuntu:24.04 | amd64 | install.sh | PASS | 21/21 PASS | |
| ubuntu:24.04 | arm64 | install.sh | PASS | 21/21 PASS | |
| fedora:40 | amd64 | install.sh | PASS | 21/21 PASS | |
| fedora:40 | arm64 | install.sh | PASS | 21/21 PASS | |
| rockylinux:9 | amd64 | install.sh | PASS | 21/21 PASS | |
| rockylinux:9 | arm64 | install.sh | PASS | 21/21 PASS | |
| amazonlinux:2023 | amd64 | install.sh | PASS | 21/21 PASS | |
| amazonlinux:2023 | arm64 | install.sh | PASS | 21/21 PASS | |
| archlinux | amd64 | install.sh | PASS | 21/21 PASS | |
| archlinux | arm64 | N/A | N/A | not run | No arm64 manifest published for `archlinux:latest` (docker: no matching manifest) |
| opensuse/leap:15 | amd64 | install.sh | PASS | 21/21 PASS | |
| opensuse/leap:15 | arm64 | install.sh | FAIL | 21/21 PASS | `zypper install git` timed out after 90 s even with the non-OSS repo disabled, so `install.sh` fell back to a source build and exited 127. Commands still pass without git: see the caveat below |
| busybox | amd64 | static | SKIP | 21/21 PASS | No git in busybox, so git-dependent commands ran without git. See the caveat below |
| busybox | arm64 | static | SKIP | 21/21 PASS | Same as amd64 |

## GitHub runners (`.github/workflows/matrix.yml`): pending CI

Nothing here has run. The workflow is local-only until the supervisor pushes `factory/compat`.

| target | arch | install method | installer | commands | notes |
|---|---|---|---|---|---|
| ubuntu-22.04 | x64 | install.sh (unix) | pending | pending | |
| ubuntu-24.04 | x64 | install.sh (unix) | pending | pending | |
| ubuntu-22.04-arm | arm64 | install.sh (unix) | pending | pending | |
| ubuntu-24.04-arm | arm64 | install.sh (unix) | pending | pending | |
| macos-15-intel | x64 | install.sh (unix) | pending | pending | |
| macos-15 | arm64 | install.sh (unix) | pending | pending | Capacity cancellations seen in run 45425671975 (not a code problem) |
| windows-2022 | x64 | install.ps1 | pending | pending | First run of the PowerShell installer step on CI |
| windows-2025 | x64 | install.ps1 | pending | pending | Same |
| windows-11-arm | arm64 | install.ps1 | pending | pending | Expected to fail until v0.9.3 publishes `minici-windows-arm64.exe` |

macos-14 is not listed: GitHub rejects its runner config (see T24).

## Caveats

- **Checks are exit-code and output-size only.** A command can pass without its output being correct. On busybox (no git) and opensuse arm64 (no git), git-dependent commands still exit 0 with output. This shows the commands do not crash, not that they handle a missing git correctly.
- **Installer proves the published release, not this commit.** `install.sh` fetches `latest`, which is v0.9.2. The v0.9.3 release asset (including `windows-arm64`) is not published yet.
- **Offline results.** `sync`, `telemetry`, and `self-update` ran with no network or tokens. `sync` and `telemetry` took their offline fallback path, and `login`, `share`, and `cloud-sync` took their no-key path.
- **Not run:** Windows installer (`install.ps1`) and all GitHub legs.
