# some-payment-core

Core domain types, capability bitflags, and payment request validation for [some-payment](https://github.com/some-of-cs/some-payment).

- **Version:** `v0.1.0`
- **Rust Edition:** `2024`
- **MSRV:** `1.85`
- **License:** [Apache-2.0](https://github.com/some-of-cs/some-payment/blob/main/LICENSE)

## Overview

`some-payment-core` defines provider-agnostic primitives shared across payment adapters, orchestrators, and conformance suites, including validated provider identifiers, minor-unit money values, payment request validation, provider references, and capability bitflags.

## Usage

```rust
use some_payment_core::{
    CreatePaymentRequest, Money, PaymentCapabilities, ProviderId, ProviderReference,
};

fn example() -> Result<(), Box<dyn std::error::Error>> {
    let provider = ProviderId::try_new("stripe")?;
    let amount = Money::new(2500, "USD")?;

    let request = CreatePaymentRequest::new(amount, "ORD-42");
    request.validate()?;

    let _reference = ProviderReference::builder(provider)
        .payment_id("pi_example_123")
        .build()?;

    let _refund_caps = PaymentCapabilities::REFUND | PaymentCapabilities::PARTIAL_REFUND;
    Ok(())
}
```

## Links

- Repository: [some-of-cs/some-payment](https://github.com/some-of-cs/some-payment)
- License: [Apache-2.0](https://github.com/some-of-cs/some-payment/blob/main/LICENSE)
