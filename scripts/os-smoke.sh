#!/bin/sh
# Subcommand and installer smoke test for the MiniCI release binary. POSIX sh so busybox and alpine run it too.
# Usage:
#   sh scripts/os-smoke.sh cmds <minici-bin> <out.tsv>   every subcommand on a fixture repo (any host)
#   sh scripts/os-smoke.sh docker <out-dir>              static Linux builds, then cell mode in every image/arch
#   sh scripts/os-smoke.sh report <out-dir>              COMPAT_MATRIX.md from <out-dir>/results.tsv
#   sh scripts/os-smoke.sh cell <minici-bin> <out-dir>   inside one container: prerequisites, install.sh, cmds
set -eu

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/.." && pwd)
MODE=${1:?usage: os-smoke.sh cmds|docker|report|cell ...}

IMAGES="alpine:3.20 debian:11 debian:12 ubuntu:20.04 ubuntu:22.04 ubuntu:24.04 fedora:40 rockylinux:9 amazonlinux:2023 archlinux opensuse/leap:15 busybox"

# Subcommands come from the COMMANDS block of `minici --help`, so new commands are picked up automatically.
list_cmds() {
  "$1" --help 2>&1 | awk '/^COMMANDS:/{f=1;next} /^OPTIONS/{f=0} f && /^  [a-z]/{print $1}'
}

# busybox and coreutils have timeout; macOS does not.
run_t() {
  if command -v timeout >/dev/null 2>&1; then timeout 120 "$@"; else "$@"; fi
}

make_fixture() {
  mkdir -p "$1/.github/workflows"
  cat > "$1/.github/workflows/ci.yml" <<'EOF'
name: CI
on: [push, pull_request]
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: cargo test
  build:
    runs-on: macos-latest
    steps:
      - run: echo build
EOF
  echo 'fn main() {}' > "$1/main.rs"
}

# One TSV row per subcommand. Pass = exit 0, non-empty output, no error line.
# mcp is a stdio server, so it gets one JSON-RPC request and must answer tools/list.
run_cmd() { # $1 binary, $2 subcommand, $3 work dir
  rc=0
  # Own HOME per subcommand: login writes ~/.minici, and cloud-sync reads it back.
  export HOME="$3/home-$2"
  mkdir -p "$HOME"
  case $2 in
    mcp) out=$(printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | run_t "$1" mcp 2>&1) || rc=$? ;;
    login) out=$(run_t "$1" login </dev/null 2>&1) || rc=$? ;;
    self-update) out=$(run_t "$1" self-update --install-dir "$3/bin" 2>&1 </dev/null) || rc=$? ;;
    *) out=$(cd "$3" && run_t "$1" "$2" --path "$3/repo" 2>&1 </dev/null) || rc=$? ;;
  esac
  if [ "$rc" -ne 0 ]; then
    status=FAIL; notes="exit $rc"
  elif [ -z "$out" ]; then
    status=FAIL; notes="empty output"
  elif printf '%s' "$out" | grep -Eq 'panicked|^[Ee]rror|❌'; then
    status=FAIL; notes="error line in output"
  elif [ "$2" = mcp ] && ! printf '%s' "$out" | grep -q '"tools"'; then
    status=FAIL; notes="no tools/list result"
  else
    status=PASS; notes=$(printf '%s' "$out" | head -n 1 | cut -c1-80)
  fi
  printf '%s\t%s\t%s\n' "$2" "$status" "$(printf '%s' "$notes" | tr '\t' ' ')"
}

cmds() { # $1 binary, $2 out.tsv
  work=$(mktemp -d)
  make_fixture "$work/repo"
  # No key and a dead proxy: share and cloud-sync cannot publish a fixture report.
  export HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9
  unset MINICI_KEY
  subcommands=$(list_cmds "$1")
  [ -n "$subcommands" ] || { echo "no subcommands parsed from --help" >&2; exit 1; }
  : > "$2"
  for c in $subcommands; do run_cmd "$1" "$c" "$work" >> "$2"; done
  fails=$(awk -F'\t' '$2=="FAIL"{n++} END{print n+0}' "$2")
  echo "cmds: $(wc -l < "$2" | tr -d ' ') run, $fails failed" >&2
  [ "$fails" -eq 0 ]
}

prep() { # install bash and curl so install.sh can run; busybox has neither
  if command -v apk >/dev/null 2>&1; then apk add --no-cache bash curl ca-certificates
  elif command -v apt-get >/dev/null 2>&1; then
    # debian:11 is end-of-life: its security pool is gone from deb.debian.org, so use the archive mirror.
    grep -q '^11' /etc/debian_version 2>/dev/null && sed -i 's|deb.debian.org|archive.debian.org|g; /-security/d' /etc/apt/sources.list
    apt-get -o Acquire::Check-Valid-Until=false update -qq && apt-get install -y -qq bash curl ca-certificates
  elif command -v dnf >/dev/null 2>&1; then dnf install -y -q bash curl
  elif command -v zypper >/dev/null 2>&1; then zypper -n -q install bash curl ca-certificates
  elif command -v pacman >/dev/null 2>&1; then pacman -Sy --noconfirm --needed bash curl ca-certificates
  fi
}

install_try() { # $1 label, rest = command; one TSV row
  label=$1; shift
  rc=0
  log=$("$@" 2>&1) || rc=$?
  if [ "$rc" -eq 0 ]; then status=PASS; else status=FAIL; fi
  printf '%s\t%s\t%s\n' "$label" "$status" "$(printf '%s' "$log" | tail -n 1 | tr '\t' ' ' | cut -c1-120)"
}

cell() { # $1 binary, $2 out dir; runs inside the container
  mkdir -p "$2"
  prep > "$2/prep.log" 2>&1 || true
  if command -v bash >/dev/null 2>&1 && command -v curl >/dev/null 2>&1; then
    # candidate = the build under test, through install.sh's checksum and run check (local assets)
    install_try candidate env MINICI_ASSET_DIR=/assets MINICI_INSTALL_DIR=/tmp/inst-cand bash /smoke/install.sh > "$2/install.tsv"
    # published = the v0.9.2 release as users get it today
    install_try published env MINICI_VERSION=v0.9.2 MINICI_INSTALL_DIR=/tmp/inst-pub bash /smoke/install.sh >> "$2/install.tsv"
  else
    printf 'candidate\tSKIP\tno bash/curl in image (static binary only)\n' > "$2/install.tsv"
  fi
  cmds "$1" "$2/cmds.tsv" || true
}

asset_name() { # docker platform -> release asset arch
  case $1 in
    amd64) echo x86_64 ;;
    arm64) echo aarch64 ;;
  esac
}

cell_run() { # $1 image, $2 arch, $3 absolute out dir
  name=$(asset_name "$2")
  dir="$3/cells/$(printf '%s-%s' "$1" "$2" | tr '/:' '__')"
  mkdir -p "$dir"
  rc=0
  docker run --rm --platform "linux/$2" \
    -v "$3/bin/minici-linux-$name:/opt/minici/minici:ro" \
    -v "$3/bin:/assets:ro" \
    -v "$HERE/os-smoke.sh:/smoke/os-smoke.sh:ro" \
    -v "$HERE/install.sh:/smoke/install.sh:ro" \
    -v "$dir:/out" \
    "$1" sh /smoke/os-smoke.sh cell /opt/minici/minici /out > "$dir/log.txt" 2>&1 || rc=$?
  echo "$rc" > "$dir/rc"
}

docker_all() { # $1 out dir
  mkdir -p "$1/bin"
  OUT=$(cd "$1" && pwd)
  for arch in amd64 arm64; do
    name=$(asset_name "$arch")
    mkdir -p "$OUT/build-$name"
    # rust:1-alpine builds the x86_64/aarch64 musl target that release.yml ships; amd64 runs under emulation.
    docker run --rm --platform "linux/$arch" -v "$ROOT:/src:ro" -v "$OUT/build-$name:/work" \
      -e CARGO_TARGET_DIR=/work/target -w /src rust:1-alpine \
      cargo build --locked --release --manifest-path crates/minici/Cargo.toml
    cp "$OUT/build-$name/target/release/minici" "$OUT/bin/minici-linux-$name"
  done
  (cd "$OUT/bin" && shasum -a 256 minici-linux-*) > "$OUT/bin/SHA256SUMS.txt"
  n=0
  for image in $IMAGES; do
    for arch in amd64 arm64; do
      cell_run "$image" "$arch" "$OUT" &
      n=$((n + 1))
      if [ $((n % 4)) -eq 0 ]; then wait; fi
    done
  done
  wait
  printf 'image\tarch\tkind\tname\tstatus\tnotes\n' > "$OUT/results.tsv"
  for image in $IMAGES; do
    for arch in amd64 arm64; do
      dir="$OUT/cells/$(printf '%s-%s' "$image" "$arch" | tr '/:' '__')"
      if [ -s "$dir/cmds.tsv" ]; then
        awk -F'\t' -v OFS='\t' -v i="$image" -v a="$arch" '{print i, a, "cmd", $1, $2, $3}' "$dir/cmds.tsv" >> "$OUT/results.tsv"
      else
        reason=$(tail -n 1 "$dir/log.txt" | tr '\t' ' ' | cut -c1-120)
        printf '%s\t%s\tcell\tcontainer\tBLOCKED\t%s\n' "$image" "$arch" "$reason" >> "$OUT/results.tsv"
      fi
      if [ -s "$dir/install.tsv" ]; then
        awk -F'\t' -v OFS='\t' -v i="$image" -v a="$arch" '{print i, a, "install", $1, $2, $3}' "$dir/install.tsv" >> "$OUT/results.tsv"
      fi
    done
  done
  echo "docker: results in $OUT/results.tsv" >&2
}

report() { # $1 out dir
  awk -F'\t' -v OFS=' | ' '
    NR == 1 { next }
    {
      row = $1 "\t" $2
      if (!(row in seen)) { seen[row] = ++nrow; rows[nrow] = row }
      if ($3 == "cmd" || $3 == "cell") {
        if (!($4 in col)) { col[$4] = ++ncol; cols[ncol] = $4 }
        res[row, $4] = ($5 == "PASS") ? "P" : ($5 == "BLOCKED" ? "B" : "F")
        if ($5 != "PASS") note[row] = note[row] "; " $4 ": " $6
      } else {
        ins[row] = ins[row] " " $4 "=" $5
        if ($5 == "FAIL") note[row] = note[row] "; installer " $4 ": " $6
      }
    }
    END {
      printf "| Target | Arch | Install method | Installer | "
      for (c = 1; c <= ncol; c++) printf "%s | ", cols[c]
      print "Notes |"
      printf "|---|---|---|---|"
      for (c = 1; c <= ncol; c++) printf "---|"
      print "---|"
      for (r = 1; r <= nrow; r++) {
        split(rows[r], k, "\t")
        method = (ins[rows[r]] == "") ? "static binary only" : "install.sh"
        printf "| %s | %s | %s | %s | ", k[1], k[2], method, ins[rows[r]]
        for (c = 1; c <= ncol; c++) {
          v = (((rows[r], cols[c]) in res) ? res[rows[r], cols[c]] : "-")
          printf "%s | ", v
        }
        n = note[rows[r]]; gsub(/\|/, "/", n)
        print n " |"
      }
    }' "$1/results.tsv" > "$1/COMPAT_MATRIX.md"
  echo "report: $1/COMPAT_MATRIX.md" >&2
}

case $MODE in
  cmds) cmds "${2:?binary}" "${3:?out.tsv}" ;;
  cell) cell "${2:?binary}" "${3:?out dir}" ;;
  docker) docker_all "${2:?out dir}" ;;
  report) report "${2:?out dir}" ;;
  *) echo "unknown mode $MODE" >&2; exit 2 ;;
esac
