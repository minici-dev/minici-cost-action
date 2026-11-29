#!/bin/sh
# OS smoke test for the minici binary and installer.
#   sh scripts/os-smoke.sh cmds <minici> <results.tsv> [fixture-src]
#       Run every CLI subcommand on a fixture repo. TSV: name rc bytes status note.
#       Exit 1 if any row is FAIL.
#   sh scripts/os-smoke.sh fixture <dir>
#       Create the fixture git repo at <dir> (needs git).
#   sh scripts/os-smoke.sh cell <minici> <out-dir> [fixture-src]
#       In-container driver: prerequisites, installer (unless MINICI_SKIP_INSTALL=1), cmds.
#   sh scripts/os-smoke.sh docker <out-dir>
#       Host driver: static musl binaries (amd64, arm64), then every image x arch cell.
#   sh scripts/os-smoke.sh report <out-dir>
#       Markdown table (docs/COMPAT_MATRIX.md) from a docker run's summary.tsv and cells.
# POSIX sh only: runs under busybox ash, dash, bash, and the GitHub Windows bash.
# Provider tokens are unset for every run so results are offline and deterministic.

set -u

HERE=$(cd "$(dirname "$0")" && pwd)
IMAGES="alpine:3.20 debian:11 debian:12 ubuntu:20.04 ubuntu:22.04 ubuntu:24.04 fedora:40 rockylinux:9 amazonlinux:2023 archlinux opensuse/leap:15 busybox"

make_fixture() { # <dir>: two commits so --compare-to HEAD~1 has a base
  mkdir -p "$1/.github/workflows" || return 1
  printf 'name: ci\non: push\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: cargo test\n' > "$1/.github/workflows/ci.yml"
  git -C "$1" init -q || return 1
  git -C "$1" -c user.name=smoke -c user.email=smoke@example.invalid add -A || return 1
  git -C "$1" -c user.name=smoke -c user.email=smoke@example.invalid commit -qm base || return 1
  printf '      - run: pip install flake8 && flake8 .\n' >> "$1/.github/workflows/ci.yml"
  git -C "$1" -c user.name=smoke -c user.email=smoke@example.invalid commit -qam head
}

record() { # <name> <note> <rc> <output-file>: appends one TSV row, counts failures
  bytes=$(wc -c < "$4" | tr -d ' ')
  status=PASS
  if [ "$3" -ne 0 ] || [ "$bytes" -eq 0 ] || grep -Eq 'panicked|^(error|Error)[:[]' "$4"; then
    status=FAIL
    FAILN=$((FAILN + 1))
  fi
  printf '%s\t%s\t%s\t%s\t%s\n' "$1" "$3" "$bytes" "$status" "$2" >> "$TSV"
  TOTALN=$((TOTALN + 1))
}

run_case() { # <name> <note> <args...>: runs minici with tokens unset and HOME inside WORK
  name=$1; note=$2; shift 2
  out="$WORK/$name.out"
  ( export HOME="$WORK/home"; unset GITHUB_TOKEN GH_TOKEN MINICI_KEY MINICI_LICENSE_KEY; "$BIN" "$@" ) > "$out" 2>&1 < /dev/null
  record "$name" "$note" "$?" "$out"
}

run_cmds() { # <minici> <results.tsv> [fixture-src]
  BIN=$1; TSV=$2; SRC=${3:-}
  FAILN=0; TOTALN=0
  WORK=$(mktemp -d "${TMPDIR:-/tmp}/minici-smoke.XXXXXX") || return 2
  FIX="$WORK/fixture"
  if [ -n "$SRC" ]; then
    cp -R "$SRC" "$FIX" || return 2
  else
    make_fixture "$FIX" || { echo "os-smoke: fixture needs git" >&2; return 2; }
  fi
  mkdir -p "$WORK/home" "$WORK/hooks"
  : > "$TSV"

  run_case version "" --version
  run_case help "" --help
  run_case breakdown "" breakdown --path "$FIX" --format json
  run_case diff "" diff --path "$FIX" --compare-to HEAD~1 --format json
  run_case comment "" comment --path "$FIX" --compare-to HEAD~1
  run_case permissions "" permissions check
  run_case sync "offline fallback (no GitHub API)" sync --path "$FIX" --repo owner/none
  run_case shrink "" shrink --path "$FIX"
  run_case accelerate "" accelerate --path "$FIX"
  run_case migrate "" migrate --path "$FIX" --to github-arm64
  run_case ask "" ask "how much does this CI cost" --path "$FIX"
  run_case catalog "" catalog list --filter ubuntu
  run_case cloud-price "" cloud-price m5.large --region us-east-1
  run_case telemetry "offline fallback (no GitHub API)" telemetry pull --repo owner/none --out "$WORK/telemetry.csv"
  out="$WORK/mcp.out"
  ( export HOME="$WORK/home"; unset GITHUB_TOKEN GH_TOKEN MINICI_KEY MINICI_LICENSE_KEY; printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | "$BIN" mcp --path "$FIX" ) > "$out" 2>&1
  record mcp "tools/list over stdio" "$?" "$out"
  run_case self-update "" self-update --install-dir "$WORK/bin"
  run_case init-hooks "" init-hooks --path "$WORK/hooks"
  run_case login "no key: free-tier info" login
  run_case share "no key: upsell, no upload" share
  run_case cloud-sync "no key: skipped" cloud-sync
  run_case launch-pack "" launch-pack --feature minici --out-file "$WORK/pack.md"

  rm -rf "$WORK"
  echo "cmds: $((TOTALN - FAILN))/$TOTALN pass" >&2
}

cell() { # <minici> <out-dir> [fixture-src]: runs inside a container
  BIN=$1; OUT=$2; SRC=${3:-}
  mkdir -p "$OUT"
  prereqs > "$OUT/prereqs.log" 2>&1
  inst=SKIP; irc=NA
  if [ "${MINICI_SKIP_INSTALL:-0}" != 1 ]; then
    MINICI_INSTALL_DIR=/opt/minici/bin MINICI_VERSION="${MINICI_VERSION:-latest}" bash /smoke/install.sh > "$OUT/install.log" 2>&1
    irc=$?
    inst=FAIL
    # A source-build fallback (no release asset for this libc/arch) also exits 0; it is not a pass.
    if [ "$irc" -eq 0 ] && ! grep -q 'from source' "$OUT/install.log" && /opt/minici/bin/minici --version > "$OUT/installed-version.log" 2>&1; then inst=PASS; fi
  fi
  run_cmds "$BIN" "$OUT/cmds.tsv" "$SRC"
  echo "arch=$(uname -m) installer=$inst rc=$irc cmds=$((TOTALN - FAILN))/$TOTALN" > "$OUT/result"
  cat "$OUT/result"
  [ "$inst" != FAIL ] && [ "$FAILN" -eq 0 ]
}

prereqs() {
  miss=""
  for t in bash curl git; do command -v "$t" >/dev/null 2>&1 || miss="$miss $t"; done
  [ -z "$miss" ] && return 0
  if command -v apt-get >/dev/null 2>&1; then
    # Debian 11 is EOL: its security mirror 404s the git it ships (2.30.2), so use the archive for bullseye.
    if grep -q '^11' /etc/debian_version 2>/dev/null; then
      printf 'deb [trusted=yes] http://archive.debian.org/debian bullseye main\ndeb [trusted=yes] http://archive.debian.org/debian-security bullseye-security main\n' > /etc/apt/sources.list
      echo 'Acquire::Check-Valid-Until "false";' > /etc/apt/apt.conf.d/99archive
    fi
    apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq $miss ca-certificates
  elif command -v apk >/dev/null 2>&1; then apk add -q --no-cache $miss ca-certificates
  elif command -v dnf >/dev/null 2>&1; then dnf install -y -q $miss ca-certificates
  elif command -v zypper >/dev/null 2>&1; then zypper -q install -y $miss ca-certificates
  elif command -v pacman >/dev/null 2>&1; then pacman -Sy --noconfirm --needed $miss ca-certificates
  fi
}

docker_driver() { # <out-dir>: host side; writes bin/, fixture/, cells/, summary.tsv
  mkdir -p "$1" || return 2
  OUT=$(cd "$1" && pwd); ROOT=$(cd "$HERE/.." && pwd)
  sh "$HERE/os-smoke.sh" fixture "$OUT/fixture" || return 2
  for arch in amd64 arm64; do
    mkdir -p "$OUT/bin/$arch"
    docker run --rm --platform "linux/$arch" -v "$ROOT:/src:ro" -v "$OUT/bin/$arch:/out" rust:1-alpine \
      sh -c 'cd /src && CARGO_TARGET_DIR=/tmp/target cargo build --locked --release --manifest-path crates/minici/Cargo.toml && cp /tmp/target/release/minici /out/minici' \
      > "$OUT/bin/$arch.build.log" 2>&1 || echo "os-smoke: static build failed for $arch (see $OUT/bin/$arch.build.log)" >&2
  done
  printf 'image\tarch\tdocker_rc\tresult\n' > "$OUT/summary.tsv"
  BAD=0
  for img in $IMAGES; do
    for arch in amd64 arm64; do
      skip=0
      cell="$OUT/cells/$(echo "$img" | tr ':/' '--')-$arch"
      mkdir -p "$cell"
      case "$img" in busybox*) skip=1 ;; esac
      # Official archlinux image has no arm64 manifest, so there is no cell to run.
      if [ "$img" = archlinux ] && [ "$arch" = arm64 ]; then
        printf '%s\t%s\tNA\tno-official-arm64-image\n' "$img" "$arch" >> "$OUT/summary.tsv"
        continue
      fi
      docker run --rm --platform "linux/$arch" -e MINICI_VERSION -e "MINICI_SKIP_INSTALL=$skip" \
        -v "$OUT/bin/$arch/minici:/bin-under-test/minici:ro" -v "$HERE:/smoke:ro" -v "$OUT/fixture:/fixture-src:ro" \
        -v "$cell:/out" "$img" sh /smoke/os-smoke.sh cell /bin-under-test/minici /out /fixture-src > "$cell/docker.log" 2>&1
      rc=$?
      printf '%s\t%s\t%s\t%s\n' "$img" "$arch" "$rc" "$(cat "$cell/result" 2>/dev/null || echo no-result)" >> "$OUT/summary.tsv"
      echo "done $img $arch rc=$rc" >&2
      [ "$rc" -eq 0 ] || BAD=1
    done
  done
  [ "$BAD" -eq 0 ]
}

report() { # <out-dir>: Markdown rows from summary.tsv and each cell's cmds.tsv
  OUT=$1
  echo '# Compatibility Matrix'
  echo
  echo '| Target | Arch | Install method | Commands (name:P/F) | Notes |'
  echo '|---|---|---|---|---|'
  tail -n +2 "$OUT/summary.tsv" | while read -r img arch rc result; do
    cell="$OUT/cells/$(echo "$img" | tr ':/' '--')-$arch"
    cmds=none; fails=""
    if [ -f "$cell/cmds.tsv" ]; then
      cmds=$(awk -F'\t' '{printf "%s:%s ", $1, substr($4, 1, 1)}' "$cell/cmds.tsv")
      fails=$(awk -F'\t' '$4 != "PASS" {printf "%s ", $1}' "$cell/cmds.tsv")
    fi
    case "$result" in
      *installer=PASS*) method="install.sh (release asset)" ;;
      *installer=FAIL*) method="install.sh (failed)" ;;
      *installer=SKIP*) method="none (static binary bind-mount)" ;;
      *) method="none" ;;
    esac
    note=""
    [ "$result" = no-official-arm64-image ] && note="no official arm64 image"
    [ "$result" = no-result ] && note="cell did not finish, see docker.log"
    [ -n "$fails" ] && note="$note failing: $fails"
    echo "| $img | $arch | $method | $cmds| $note |"
  done
}

case "${1:-}" in
  cmds) run_cmds "${2:?minici binary}" "${3:?results.tsv}" "${4:-}" && [ "$FAILN" -eq 0 ] ;;
  fixture) make_fixture "${2:?dir}" ;;
  cell) cell "${2:?minici binary}" "${3:?out dir}" "${4:-}" ;;
  docker) docker_driver "${2:?out dir}" ;;
  report) report "${2:?out dir}" ;;
  *) sed -n '2,13p' "$0" >&2; exit 2 ;;
esac
