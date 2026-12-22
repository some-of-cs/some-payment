# AGENTS.md — `some-payment`

Release: `v0.1.0` (`some-payment-core-v0.1.0`) · Edition `2024` · MSRV `1.85` · Resolver `"3"` · License `Apache-2.0`.

## Workspace Crates (All 5 Modules Shipped)

- `some-payment-core` (`crates/some-payment-core`) — Module 1: HTTP-free domain primitives (`Money`, `CurrencyCode`, `ProviderId`, `ProviderReference`), `PaymentCapabilities` bitmask, `PaymentProvider` SPI, `IdempotencyStore`, secret-redacted `PaymentError`.
- `some-payment` (`src/`) — Modules 2–4: `PaymentOrchestrator`, `PaymentOrchestratorBuilder`, `ProviderRegistry`, `LifecycleHook` / `HookChain`, `CountryRoutingPolicy`, `FallbackChain`, `PaymentPipeline`; `IdempotencyBoundary`, `InMemoryIdempotencyStore`, reconciliation helpers, `WebhookDispatcher`, `InMemoryDedupStore`, `ValidatedRawWebhook`, Moyasar verification handshake routing; feature-gated providers (`some-stripe v0.9.0`, `some-moyasar v0.10.0`, `some-paymob v0.2.0`); `prelude`.
- `some-payment-testing` (`crates/some-payment-testing`) — Module 5: Offline conformance harness (`CountingMockServer`, `MockPaymentProvider`, `ProviderConformanceSuite`, `ConformanceReport`, 7 ISO-4217 money vectors, decline/partial-lifecycle fixtures, fail-closed capability matrix, adversarial webhook fixtures, canary secret redaction audit, idempotency suite).

## Feature Flags

- `default = ["country-router", "composable-pipelines"]`
- `country-router`: `CountryRoutingPolicy` and country/currency routing.
- `composable-pipelines`: `PaymentPipeline` and composable hook execution.
- `stripe`, `moyasar`, `paymob`: optional provider adapters.
- `all-providers`: enables `stripe`, `moyasar`, and `paymob`.

## API Cheat Sheet (Verified Signatures)

```rust
// Orchestrator + Country Routing
let policy = CountryRoutingPolicy::builder()
    .route_country("SA", id.clone())
    .route_currency("SAR", id.clone())
    .fallback(id.clone())
    .build();

let orchestrator = PaymentOrchestrator::builder()
    .register(provider_arc)? // Arc<dyn PaymentProvider>
    .default_provider(id)
    .with_routing_policy(Arc::new(policy)) // Arc<dyn RoutingPolicy>
    .build()?;

// Idempotent Mutation
let boundary = IdempotencyBoundary::with_default_ttl(Arc::new(InMemoryIdempotencyStore::new()));
let res = boundary.execute_idempotent_mutation(&ctx, || async { /* ... */ }).await?;

// Webhook Dispatch
let dispatcher = WebhookDispatcher::new(providers, InMemoryDedupStore::new());
// Returns WebhookOutcome::Processed(_) | Duplicate { .. } | VerificationHandshake(_)
let outcome = dispatcher.handle_webhook("moyasar", &raw).await?;

// Conformance Testing
let server = Arc::new(CountingMockServer::new());
let provider = MockPaymentProvider::new(ProviderId::try_new("mock")?, PaymentCapabilities::DIRECT_PAYMENT)
    .with_server(Arc::clone(&server));
let report = ProviderConformanceSuite::run(&provider, &server).await;
assert!(report.all_passed());
```

## Hard Invariants

- `#![forbid(unsafe_code)]` and `#![deny(missing_docs)]` across crates.
- Keep functions small: cyclomatic complexity `<= 6`, nesting depth `<= 2`.
- Always call `req.validate()?` before dispatching payment requests.
- Implement manual redacted `fmt::Debug` (print `"[REDACTED]"`) on any type holding secrets or signatures.
- Compare webhook signatures with constant-time length-XOR-fold (no early return).
- Retain idempotency locks on indeterminate errors (timeouts / 5xx); only release on definitive pre-flight or 4xx rejections.
- Never use intra-doc links to feature-gated provider modules; use backticks so `--no-default-features` docs build cleanly.
- Keep tests and examples offline (no live network/DNS calls).

## Verification Commands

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
cargo run --example custom_provider --features country-router
cargo run --example orchestrator_end_to_end --features country-router
```
