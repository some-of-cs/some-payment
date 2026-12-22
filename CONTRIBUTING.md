# Contributing

Contributions to `some-payment` are welcome. Before opening a pull request, ensure your changes follow the project invariants and pass all local verification checks.

## Prerequisites

- Rust `1.85+` (Edition `2024`, Cargo Resolver `"3"`)
- `rustfmt` and `clippy` components (`rustup component add rustfmt clippy`)

## Local Verification

Run the checks from `.github/workflows/ci.yml` before submitting changes:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --doc --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --no-default-features
```

## Code Quality & Architecture Invariants

- `#![forbid(unsafe_code)]` across all workspace crates and examples.
- `#![deny(missing_docs)]` on public APIs.
- Keep cyclomatic complexity `CC <= 6` and nesting depth `<= 2`.
- **Zero live network or DNS calls** in tests or examples; use offline mocks and fixtures.

## Adding or Updating a Provider Adapter

- Implement `some_payment_core::PaymentProvider` without depending on the root `some-payment` crate.
- Pass all 6 gates of `some_payment_testing::ProviderConformanceSuite`.

## Licensing

By contributing to this repository, you agree that your contributions will be licensed under the [Apache-2.0](https://github.com/some-of-cs/some-payment/blob/main/LICENSE) license.
