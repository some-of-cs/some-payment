# Changelog

All notable changes to `some-payment` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Round 1 full-project review & hardening ([PR #32](https://github.com/some-of-cs/some-payment/pull/32)) — `#![forbid(unsafe_code)]` and `#![deny(missing_docs)]` on the root crate, runnable crate doctests, offline `examples/orchestrator_end_to_end.rs`, refreshed `README.md`, and streamlined `AGENTS.md`.
- Round 2 full-project review & hardening ([PR #33](https://github.com/some-of-cs/some-payment/pull/33)) — crates.io-ready `README.md` and `readme = "README.md"` for `some-payment-core` and `some-payment-testing`, `Debug` redaction and `constant_time_eq` regression tests across all 3 examples, `--no-default-features` rustdoc CI gate, and Shipped status in `docs/user-stories/README.md`.
- Root OSS governance files (`CHANGELOG.md`, `SECURITY.md`, `CONTRIBUTING.md`) and `readme = "README.md"` in root `Cargo.toml`.

### Changed

- Removed redundant `package.homepage` across all 3 workspace manifests and moved `tokio` to `[dev-dependencies]` in `some-payment-testing` to keep the conformance harness runtime-agnostic and eliminate Cargo manifest warnings.

## [0.1.0] - 2026-12-22

Initial release ([`v0.1.0`](https://github.com/some-of-cs/some-payment/releases/tag/v0.1.0), tag `some-payment-core-v0.1.0`):

### Added

- **Module 1 (`some-payment-core`)**: HTTP-free domain primitives, `PaymentProvider` SPI, capabilities, and `IdempotencyStore` ([PR #3](https://github.com/some-of-cs/some-payment/pull/3)).
- **Module 2 (`orchestrator` & `routing`)**: 5-step execution pipeline, provider registry, lifecycle hooks, `CountryRoutingPolicy`, pre-charge failover, and composable pipelines ([PR #29](https://github.com/some-of-cs/some-payment/pull/29)).
- **Module 3 (`idempotency` & `webhooks`)**: Distributed idempotency boundary, `InMemoryIdempotencyStore`, `WebhookDispatcher`, deduplication, and verification handshake support ([PR #26](https://github.com/some-of-cs/some-payment/pull/26)).
- **Module 4 (`providers` & `prelude`)**: Feature-gated `stripe`, `moyasar`, `paymob`, and `all-providers` adapters, ergonomic `prelude`, examples, and Feature Matrix CI ([PR #30](https://github.com/some-of-cs/some-payment/pull/30)).
- **Module 5 (`some-payment-testing`)**: Offline 6-gate `ProviderConformanceSuite` and `CountingMockServer` ([PR #31](https://github.com/some-of-cs/some-payment/pull/31)).
