# some-payment

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](#license)
[![Rust Edition: 2024](https://img.shields.io/badge/rust-edition%202024-orange.svg)](#requirements)
[![MSRV: 1.85](https://img.shields.io/badge/MSRV-1.85-informational.svg)](#requirements)
[![Providers: Stripe | Paymob | Moyasar](https://img.shields.io/badge/providers-Stripe%20%7C%20Paymob%20%7C%20Moyasar-success.svg)](#provider-ecosystem)
[![Sponsor](https://img.shields.io/badge/sponsor-maheraladdin-ea4aaa.svg)](https://github.com/sponsors/maheraladdin)

Unified, provider-agnostic payment orchestration for Rust (`v0.1.0`, tag `some-payment-core-v0.1.0`).

- **Release:** [`v0.1.0`](https://github.com/some-of-cs/some-payment/releases/tag/v0.1.0)
- **Rust Edition:** `2024` · **MSRV:** `1.85` · **Cargo Resolver:** `"3"`
- **License:** Apache-2.0

## Workspace Overview

The workspace contains **3 crates** implementing **5 shipped modules**:

| Crate | Path | Module(s) | Responsibility |
| :--- | :--- | :--- | :--- |
| `some-payment-core` | `crates/some-payment-core` | Module 1 | HTTP-free domain primitives (`Money`, `CurrencyCode`, `ProviderId`, `ProviderReference`), `PaymentCapabilities` bitmask, `PaymentProvider` SPI, `IdempotencyStore` contract, and secret-redacted `PaymentError`. |
| `some-payment` | `src/` | Modules 2, 3, 4 | Orchestration (`PaymentOrchestrator`, `PaymentOrchestratorBuilder`, `ProviderRegistry`, `LifecycleHook` / `HookChain`, `CountryRoutingPolicy`, `FallbackChain`, `PaymentPipeline`), idempotency & webhooks (`IdempotencyBoundary`, `InMemoryIdempotencyStore`, reconciliation helpers, `WebhookDispatcher`, `InMemoryDedupStore`, `ValidatedRawWebhook`, Moyasar verification handshake routing), feature-gated provider adapters (`src/providers/`), and `prelude`. |
| `some-payment-testing` | `crates/some-payment-testing` | Module 5 | Offline conformance testing harness (`CountingMockServer`, `MockPaymentProvider`, `ProviderConformanceSuite`, `ConformanceReport`). |

### Shipped Modules

1. **Module 1 — `crates/some-payment-core`:** HTTP-free domain primitives (`Money`, `CurrencyCode`, `ProviderId`, `ProviderReference`), `PaymentCapabilities` bitmask, `PaymentProvider` SPI, `IdempotencyStore` contract, and secret-redacted `PaymentError`.
2. **Module 2 — `src/orchestrator.rs`, `src/registry.rs`, `src/hooks.rs`, `src/routing/`:** `PaymentOrchestrator`, `PaymentOrchestratorBuilder`, `ProviderRegistry`, `LifecycleHook` / `HookChain`, `CountryRoutingPolicy`, `FallbackChain`, and `PaymentPipeline`.
3. **Module 3 — `src/idempotency/`, `src/webhooks/`:** `IdempotencyBoundary`, `InMemoryIdempotencyStore`, reconciliation helpers, `WebhookDispatcher`, `InMemoryDedupStore`, `ValidatedRawWebhook`, and Moyasar verification handshake routing.
4. **Module 4 — `src/providers/`, `src/prelude.rs`, `examples/`, `.github/workflows/feature-matrix.yml`:** Feature-gated `stripe` (`some-stripe v0.9.0`), `moyasar` (`some-moyasar v0.10.0`), `paymob` (`some-paymob v0.2.0`), `all-providers`, and ergonomic `prelude`.
5. **Module 5 — `crates/some-payment-testing`:** Offline conformance harness covering 7 ISO-4217 money vectors, decline/partial-lifecycle status fixtures, fail-closed capability matrix, adversarial webhook fixtures, canary secret redaction audit, idempotency suite, and `ProviderConformanceSuite`.

## Requirements

- **Rust:** `1.85` or newer (Edition `2024`, Cargo resolver `"3"`)

## Feature Flags

`default = ["country-router", "composable-pipelines"]`

| Feature | Default | Description |
| :--- | :--- | :--- |
| `country-router` | Yes | Enables `CountryRoutingPolicy` and country/currency routing builders. |
| `composable-pipelines` | Yes | Enables `PaymentPipeline` and composable hook/pipeline execution. |
| `stripe` | No | Enables the `some-stripe` (`v0.9.0`) provider adapter. |
| `moyasar` | No | Enables the `some-moyasar` (`v0.10.0`) provider adapter. |
| `paymob` | No | Enables the `some-paymob` (`v0.2.0`) provider adapter. |
| `all-providers` | No | Enables `stripe`, `moyasar`, and `paymob` together. |

## Quick Start

Add `some-payment` (and optionally `some-payment-core` when implementing custom providers) to `Cargo.toml`.

### Routing & Orchestration

```rust
use std::sync::Arc;
use some_payment::prelude::*;

# async fn example(
#     moyasar: Arc<dyn PaymentProvider>,
#     stripe: Arc<dyn PaymentProvider>,
# ) -> Result<(), Box<dyn std::error::Error>> {
let moyasar_id = ProviderId::try_new("moyasar")?;
let stripe_id = ProviderId::try_new("stripe")?;

let policy = CountryRoutingPolicy::builder()
    .route_country("SA", moyasar_id.clone())
    .route_currency("SAR", moyasar_id)
    .fallback(stripe_id.clone())
    .build();

let orchestrator = PaymentOrchestrator::builder()
    .register(moyasar)?
    .register(stripe)?
    .default_provider(stripe_id)
    .with_routing_policy(Arc::new(policy))
    .build()?;
# let _ = orchestrator;
# Ok(())
# }
```

### Idempotent Mutations

```rust
use std::sync::Arc;
use some_payment::idempotency::{IdempotencyBoundary, InMemoryIdempotencyStore, MutationContext};

# async fn example(ctx: &MutationContext<'_>) -> Result<(), Box<dyn std::error::Error>> {
let boundary = IdempotencyBoundary::with_default_ttl(Arc::new(InMemoryIdempotencyStore::new()));
let _res = boundary
    .execute_idempotent_mutation(ctx, || async {
        // Call provider mutation (capture, void, or refund)
        Ok(())
    })
    .await?;
# Ok(())
# }
```

### Webhook Dispatch & Deduplication

```rust
use std::collections::HashMap;
use std::sync::Arc;
use some_payment::prelude::*;
use some_payment::webhooks::{InMemoryDedupStore, WebhookDispatcher, WebhookOutcome};

# async fn example(
#     providers: HashMap<ProviderId, Arc<dyn PaymentProvider>>,
#     raw: &RawWebhookRequest,
# ) -> Result<(), Box<dyn std::error::Error>> {
let dispatcher = WebhookDispatcher::new(providers, InMemoryDedupStore::new());
match dispatcher.handle_webhook("moyasar", raw).await? {
    WebhookOutcome::Processed(event) => {
        let _ = event;
    }
    WebhookOutcome::Duplicate { .. } => {
        // Already processed; return 200 OK without re-running fulfillment.
    }
    WebhookOutcome::VerificationHandshake(challenge) => {
        let _ = challenge;
    }
}
# Ok(())
# }
```

## Examples

| Example | Description | Command |
| :--- | :--- | :--- |
| `custom_provider` | Implement and register a custom `PaymentProvider` with country routing. | `cargo run --example custom_provider --features country-router` |
| `orchestrator_end_to_end` | Offline end-to-end flow: routing, idempotent mutation replay, and webhook deduplication. | `cargo run --example orchestrator_end_to_end --features country-router` |
| `actix_webhooks` | Actix-web raw-body webhook ingestion with constant-time signature verification. | `WEBHOOK_SIGNING_SECRET=<secret> cargo run --example actix_webhooks` |
| `axum_webhooks` | Axum raw-body webhook ingestion with constant-time signature verification. | `WEBHOOK_SIGNING_SECRET=<secret> cargo run --example axum_webhooks` |

## Conformance Testing (`some-payment-testing`)

`some-payment-testing` ships an offline conformance suite for verifying any `PaymentProvider` implementation against:

- **7 ISO-4217 money vectors** (zero-, two-, and three-decimal minor-unit handling)
- **Decline & partial-lifecycle status fixtures**
- **Fail-closed capability matrix**
- **Adversarial webhook fixtures**
- **Canary secret redaction audit**
- **Idempotency suite**

```rust
use std::sync::Arc;
use some_payment_core::{PaymentCapabilities, ProviderId};
use some_payment_testing::{CountingMockServer, MockPaymentProvider, ProviderConformanceSuite};

# async fn check() -> Result<(), Box<dyn std::error::Error>> {
let server = Arc::new(CountingMockServer::new());
let provider = MockPaymentProvider::new(
    ProviderId::try_new("mock")?,
    PaymentCapabilities::DIRECT_PAYMENT,
)
.with_server(Arc::clone(&server));
let report = ProviderConformanceSuite::run(&provider, &server).await;
assert!(report.all_passed());
# Ok(())
# }
```

## Provider Ecosystem

| Provider | Crate | Version | Feature Flag |
| :--- | :--- | :--- | :--- |
| Stripe | `some-stripe` | `v0.9.0` | `stripe` |
| Moyasar | `some-moyasar` | `v0.10.0` | `moyasar` |
| Paymob | `some-paymob` | `v0.2.0` | `paymob` |

Enable all three with `--features all-providers`.

## Backers & Corporate Sponsors

Support ongoing maintenance of `some-payment` and the `some-*` provider SDKs via [GitHub Sponsors](https://github.com/sponsors/maheraladdin).

For corporate sponsorship inquiries, contact [`sponsors@someofcs.tech`](mailto:sponsors@someofcs.tech).

## Contributing

Run the workspace verification suite before opening a pull request:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --no-default-features
cargo check --no-default-features --features stripe
cargo check --no-default-features --features moyasar
cargo check --no-default-features --features paymob
cargo test --workspace --all-features
cargo test --doc --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --no-default-features
```

## License

Licensed under the **Apache License, Version 2.0** (`Apache-2.0`).
