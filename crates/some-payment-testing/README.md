# some-payment-testing

Conformance test harness and mock providers for [some-payment](https://github.com/some-of-cs/some-payment) adapters.

- **Version:** `v0.1.0`
- **Rust Edition:** `2024`
- **MSRV:** `1.85`
- **License:** [Apache-2.0](https://github.com/some-of-cs/some-payment/blob/main/LICENSE)

## Conformance Gates

`ProviderConformanceSuite` verifies adapter behavior across 6 gates:

1. **Money vectors:** 7 ISO-4217 money vectors.
2. **Lifecycle fixtures:** Decline and partial-lifecycle status fixtures.
3. **Capability matrix:** Fail-closed capability matrix enforcement.
4. **Webhook security:** Adversarial webhook fixtures.
5. **Redaction audit:** Canary secret redaction audit.
6. **Idempotency:** Idempotency suite.

## Usage

```rust
use std::sync::Arc;
use some_payment_core::{PaymentCapabilities, ProviderId};
use some_payment_testing::{CountingMockServer, MockPaymentProvider, ProviderConformanceSuite};

async fn run_suite() -> Result<(), Box<dyn std::error::Error>> {
    let server = Arc::new(CountingMockServer::new());
    let provider = MockPaymentProvider::new(
        ProviderId::try_new("mock")?,
        PaymentCapabilities::DIRECT_PAYMENT,
    )
    .with_server(Arc::clone(&server));
    let report = ProviderConformanceSuite::run(&provider, &server).await;
    assert!(report.all_passed());
    Ok(())
}
```

## Links

- Repository: [some-of-cs/some-payment](https://github.com/some-of-cs/some-payment)
- License: [Apache-2.0](https://github.com/some-of-cs/some-payment/blob/main/LICENSE)
