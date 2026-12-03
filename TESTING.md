# Testing

## Required local checks

```sh
cargo test --locked --manifest-path crates/minici/Cargo.toml
cargo build --locked --release --manifest-path crates/minici/Cargo.toml
python3 tools/sync_rust_sku_catalog.py --check --bin crates/minici/target/release/minici
```

The release workflow runs the locked test suite, release build, version check, and canonical SKU parity check before packaging.

## Extending behavior safely

Every new CLI command, option, pricing path, or migration behavior must add or extend tests at the applicable layers:

- Unit tests for deterministic calculations, parsing, provider selection, and edge cases.
- CLI integration tests that invoke the built binary, verify output/error contracts, and isolate `HOME` and environment variables.
- Functional or regression coverage for the user-visible workflow, especially cache, offline fallback, and migration behavior when those paths are affected.
- Keep pricing tests hermetic: use synthetic prices and mock curl/Infracost executables; never require a real API key, cloud account, or live pricing request.

Before release, run the complete commands above and record their exact results in the release or pull-request evidence.
