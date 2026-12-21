## Development environment

Dialect is a Rust project. Install a recent stable Rust toolchain with Cargo and
the system development dependencies listed in `README.md`.

Run the test suite and lints from the repository root:

```sh
cd rust
cargo test --workspace
cargo clippy --workspace --all-targets
```

GTK template tests run on a dedicated GTK thread under a display; they skip
cleanly in headless environments without one. Opt-in tests that need a running
Strata server or network TTS are marked `#[ignore]` and can be run with
`cargo test -p dialect-shell --test real_strata -- --ignored` once the
corresponding backend is configured.

## Code Style

Use `cargo fmt` for formatting and keep clippy warning-free.
