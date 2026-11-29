#!/usr/bin/env bash
# Verify that minici binary and installer work on local environment.
# This is a placeholder; CI will provide real verification.
set -euo pipefail
# Build release binary
cargo build --locked --release --manifest-path crates/minici/Cargo.toml
# Check binary version
./crates/minici/target/release/minici --version
# Run installer script (Unix only)
if [[ "$OSTYPE" != "msys" && "$OSTYPE" != "win32" ]]; then
  MINICI_INSTALL_DIR=$(mktemp -d) && export MINICI_INSTALL_DIR
  bash scripts/install.sh | tee install.log
  "$MINICI_INSTALL_DIR/minici" --version
fi
# All checks passed
exit 0
