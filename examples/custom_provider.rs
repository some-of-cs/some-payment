//! Minimal example demonstrating how a third-party gateway adapter implements
//! only `some_payment_core::PaymentProvider` and plugs directly into
//! `PaymentOrchestrator` with `CountryRoutingPolicy`.
//!
//! Run with:
//! `cargo run --example custom_provider --features country-router`

#![forbid(unsafe_code)]

use std::sync::Arc;

use async_trait::async_trait;
use some_payment::prelude::*;

/// Minimal mock provider simulating a regional KWD gateway (`tap`).
#[derive(Debug)]
struct TapMockProvider {
    id: ProviderId,
}

impl TapMockProvider {
    fn new() -> Result<Self, PaymentError> {
        Ok(Self {
            id: ProviderId::try_new("tap")?,
        })
    }

    fn mock_result(&self, order_id: &str, money: &Money) -> Result<PaymentResult, PaymentError> {
        let reference = ProviderReference::builder(self.id.clone())
            .payment_id(format!("chg_{order_id}"))
            .order_id(order_id)
            .build()?;
        Ok(PaymentResult {
            reference,
            status: PaymentStatus::Paid,
            money: money.clone(),
            captured_amount: Some(money.amount()),
            refunded_amount: None,
            next_action: None,
            checkout_url: None,
            livemode: false,
        })
    }
}

#[async_trait]
impl PaymentProvider for TapMockProvider {
    fn id(&self) -> &ProviderId {
        &self.id
    }

    fn capabilities(&self) -> PaymentCapabilities {
        PaymentCapabilities::DIRECT_PAYMENT
    }

    async fn create_payment(
        &self,
        req: &CreatePaymentRequest,
    ) -> Result<PaymentResult, PaymentError> {
        self.mock_result(&req.order_id, &req.money)
    }

    async fn get_payment(
        &self,
        reference: &ProviderReference,
    ) -> Result<PaymentResult, PaymentError> {
        let order_id = reference.order_id().unwrap_or("unknown");
        let money = Money::new(1_000, "KWD")?;
        self.mock_result(order_id, &money)
    }

    async fn capture(&self, _req: &CaptureRequest) -> Result<PaymentResult, PaymentError> {
        Err(PaymentError::unsupported(&self.id, "capture"))
    }

    async fn refund(&self, _req: &RefundRequest) -> Result<RefundResult, PaymentError> {
        Err(PaymentError::unsupported(&self.id, "refund"))
    }

    async fn parse_and_verify_webhook(
        &self,
        _raw: &RawWebhookRequest,
    ) -> Result<NormalizedWebhookEvent, PaymentError> {
        Err(PaymentError::unsupported(
            &self.id,
            "parse_and_verify_webhook",
        ))
    }
}

fn build_orchestrator() -> Result<PaymentOrchestrator, PaymentError> {
    let tap_id = ProviderId::try_new("tap")?;
    let tap: Arc<dyn PaymentProvider> = Arc::new(TapMockProvider::new()?);
    let policy = CountryRoutingPolicy::builder()
        .route_country("KW", tap_id.clone())
        .route_currency("KWD", tap_id.clone())
        .fallback(tap_id.clone())
        .build();

    PaymentOrchestrator::builder()
        .register(tap)?
        .default_provider(tap_id)
        .with_routing_policy(Arc::new(policy))
        .build()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), PaymentError> {
    let orchestrator = build_orchestrator()?;
    // KWD uses 3 decimal places: 12_500 minor units = 12.500 KWD.
    let money = Money::new(12_500, "KWD")?;
    let request = CreatePaymentRequest::new(money, "ORD-KW-1001");
    let result = orchestrator.create_payment(&request).await?;
    println!(
        "provider={} status={:?} amount={}",
        result.reference.provider_id(),
        result.status,
        result.money.amount()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn routes_kwd_to_tap_and_fails_closed_on_capture_and_refund() {
        let orchestrator = build_orchestrator().expect("valid orchestrator");
        let money = Money::new(12_500, "KWD").expect("valid KWD money");
        let request = CreatePaymentRequest::new(money, "ORD-KW-TEST");

        let payment = orchestrator
            .create_payment(&request)
            .await
            .expect("KWD payment succeeds");
        assert_eq!(payment.reference.provider_id().as_str(), "tap");
        assert_eq!(payment.status, PaymentStatus::Paid);
        assert_eq!(payment.money.amount(), 12_500);

        let capture_err = orchestrator
            .capture(&CaptureRequest::new(payment.reference.clone()))
            .await
            .expect_err("capture must fail closed as Unsupported");
        assert_eq!(capture_err.kind(), ErrorKind::Unsupported);

        let refund_err = orchestrator
            .refund(&RefundRequest::new(payment.reference))
            .await
            .expect_err("refund must fail closed as Unsupported");
        assert_eq!(refund_err.kind(), ErrorKind::Unsupported);
    }
}
