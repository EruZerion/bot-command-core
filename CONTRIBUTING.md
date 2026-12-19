# Contributing to bot-command-core

Thanks for taking the time to contribute.

## Getting set up

```bash
git clone <your-fork-url>
cd bot-command-core
cargo test
cargo run --bin demo
```

No dependencies are downloaded, so this works offline. Rust 1.70+ is required.

## Ground rules

- **Zero dependencies.** This crate is std-only by design. Do not add entries
  to `[dependencies]`; an optional platform adapter belongs in its own crate.
- **No `unsafe`.** The crate has `#![forbid(unsafe_code)]`.
- **Document public items.** The crate has `#![warn(missing_docs)]`.
- **Tests or it did not happen.** Every behavior change needs a unit test
  and, if it changes the public API, an integration test in
  `tests/integration.rs`.
- **Deterministic time.** Never read the system clock inside the library;
  take `now_secs` as a parameter.

## Pull request checklist

1. `cargo test` passes locally.
2. `cargo build --all-targets` shows no warnings.
3. `cargo run --bin demo` still works.
4. Public API changes are reflected in the README and in the crate docs.
5. Commits are focused; describe the *why* in the message.

## Reporting bugs

Open an issue with:

- what you expected to happen
- what actually happened
- a minimal reproduction (ideally a failing test)

Security issues go through [SECURITY.md](SECURITY.md), not the public tracker.

## Code style

Run `cargo fmt` and `cargo clippy --all-targets` if you have them installed.
Keep modules small and focused, and prefer plain `std` types over clever
abstractions.
