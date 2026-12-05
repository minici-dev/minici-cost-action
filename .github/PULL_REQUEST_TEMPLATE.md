## Behavior and test coverage

- [ ] Added or updated unit assertions for new or changed deterministic logic.
- [ ] Added or updated CLI integration/functional assertions for observable behavior, output, cache/files, fallback, and permissions as applicable.
- [ ] Added regression coverage for the motivating failure or edge case, not only the happy path.
- [ ] No automated test requires real credentials or an external pricing request.
- [ ] `cargo test --locked --manifest-path crates/minici/Cargo.toml` passes (all current and new test targets).
- [ ] Release build, offline CLI smoke checks, and canonical SKU parity check pass.

For changes that do not alter behavior, mark the relevant test items `N/A` and explain why.
