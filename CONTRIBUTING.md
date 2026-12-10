# Contributing

Use stable Rust. Start with a failing test for the behavior you want to change.
Run the same checks as CI before submitting a pull request.

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --workspace
cargo deny check
```

## Adding a command profile

1. Add its command selectors, protected diagnostics, budget and ordered rules to
   `crates/rustycli-core/src/profiles.toml`. The profile name convention is
   `tool` or `tool-subcommand`.
2. Save a small, anonymized success and failure transcript under
   `crates/rustycli-core/tests/fixtures/<tool>/<profile>-{success,failure}.txt`.
   Include enough real progress to demonstrate what is safe to drop.
3. Generate snapshots with `INSTA_UPDATE=always cargo test -p rustycli-core --test profiles`.
   Inspect each changed line. The test enforces at least 30% estimated token
   reduction on each success fixture and checks diagnostic retention on failures.
4. Try `rustycli test PROFILE FILE`, document any information the profile
   intentionally elides, and include the before/after totals in your PR.

Run `cargo bench -p rustycli-core --bench filtering` for engine changes.
