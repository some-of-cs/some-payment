//! Offline end-to-end orchestration demo covering routing, idempotency, and webhooks.
//!
//! Run with:
//! `cargo run --example orchestrator_end_to_end --features country-router`

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use some_payment::idempotency::{IdempotencyBoundary, InMemoryIdempotencyStore, MutationContext};
use some_payment::prelude::*;
use some_payment::webhooks::{InMemoryDedupStore, WebhookDispatcher, WebhookOutcome};

struct RegionalMockProvider {
    id: ProviderId,
    webhook_secret: String,
    refund_calls: Arc<AtomicUsize>,
}

impl RegionalMockProvider {
    fn new(id: &str, webhook_secret: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            id: ProviderId::try_new(id)?,
            webhook_secret: webhook_secret.to_owned(),
            refund_calls: Arc::new(AtomicUsize::new(0)),
        })
    }

    fn verify_signature(&self, sig: Option<&str>) -> Result<(), PaymentError> {
        let provided = sig.unwrap_or_default().as_bytes();
        if constant_time_eq(provided, self.webhook_secret.as_bytes()) {
            return Ok(());
        }
        Err(PaymentError::WebhookVerificationFailed {
            provider: self.id.clone(),
            reason: "invalid signature".to_owned(),
        })
    }
}

impl fmt::Debug for RegionalMockProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RegionalMockProvider")
            .field("id", &self.id)
            .field("webhook_secret", &"[REDACTED]")
            .finish()
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut diff = left.len() ^ right.len();
    let max_len = left.len().max(right.len());
    for idx in 0..max_len {
        let a = left.get(idx).copied().unwrap_or(0);
        let b = right.get(idx).copied().unwrap_or(0);
        diff |= usize::from(a ^ b);
    }
    diff == 0
}

#[async_trait]
impl PaymentProvider for RegionalMockProvider {
    fn id(&self) -> &ProviderId {
        &self.id
    }

    fn capabilities(&self) -> PaymentCapabilities {
        PaymentCapabilities::DIRECT_PAYMENT
            | PaymentCapabilities::REFUND
            | PaymentCapabilities::PARTIAL_REFUND
    }

    async fn create_payment(
        &self,
        req: &CreatePaymentRequest,
    ) -> Result<PaymentResult, PaymentError> {
        let reference = ProviderReference::builder(self.id.clone())
            .payment_id(format!("{}_pay_{}", self.id.as_str(), req.order_id))
            .build()?;
        let money = req.money.clone();
        Ok(PaymentResult {
            reference,
            status: PaymentStatus::Paid,
            captured_amount: Some(money.amount()),
            money,
            refunded_amount: None,
            next_action: None,
            checkout_url: None,
            livemode: false,
        })
    }

    async fn get_payment(
        &self,
        reference: &ProviderReference,
    ) -> Result<PaymentResult, PaymentError> {
        let money = Money::new(100, "USD")?;
        Ok(PaymentResult {
            reference: reference.clone(),
            status: PaymentStatus::Paid,
            captured_amount: Some(money.amount()),
            money,
            refunded_amount: None,
            next_action: None,
            checkout_url: None,
            livemode: false,
        })
    }

    async fn refund(&self, req: &RefundRequest) -> Result<RefundResult, PaymentError> {
        self.refund_calls.fetch_add(1, Ordering::SeqCst);
        let fallback_money = Money::new(15_000, "SAR")?;
        let payment_id = req.reference.payment_id().unwrap_or("unknown");
        Ok(RefundResult {
            refund_id: format!("ref_{payment_id}"),
            payment_reference: req.reference.clone(),
            status: RefundStatus::Succeeded,
            money: req.amount.clone().unwrap_or(fallback_money),
            reason_detail: None,
        })
    }

    async fn parse_and_verify_webhook(
        &self,
        raw: &RawWebhookRequest,
    ) -> Result<NormalizedWebhookEvent, PaymentError> {
        let sig = raw.headers.get("x-webhook-signature").map(String::as_str);
        self.verify_signature(sig)?;
        Ok(NormalizedWebhookEvent {
            provider_id: self.id.clone(),
            event_id: "evt_demo_001".to_owned(),
            event_type: "payment.paid".to_owned(),
            livemode: false,
            requires_hydration: false,
            reference: None,
            status: Some(PaymentStatus::Paid),
            money: None,
            verification_challenge: None,
            raw_redacted: serde_json::json!({ "redacted": true }),
        })
    }
}

fn build_orchestrator(
    moyasar: Arc<RegionalMockProvider>,
    stripe: Arc<RegionalMockProvider>,
) -> Result<PaymentOrchestrator, Box<dyn std::error::Error>> {
    let policy = CountryRoutingPolicy::builder()
        .route_country("SA", moyasar.id().clone())
        .route_currency("SAR", moyasar.id().clone())
        .fallback(stripe.id().clone())
        .build();

    let default_id = stripe.id().clone();
    let orchestrator = PaymentOrchestrator::builder()
        .register(moyasar)?
        .register(stripe)?
        .default_provider(default_id)
        .with_routing_policy(Arc::new(policy))
        .build()?;
    Ok(orchestrator)
}

async fn demo_idempotent_refund(
    moyasar: &RegionalMockProvider,
    reference: &ProviderReference,
) -> Result<(), Box<dyn std::error::Error>> {
    let store = Arc::new(InMemoryIdempotencyStore::new());
    let boundary = IdempotencyBoundary::with_default_ttl(store);
    let ctx = MutationContext::new("refund", "idem-key-1", PaymentCapabilities::REFUND);

    let first = boundary
        .execute_idempotent_mutation(&ctx, || async {
            moyasar.refund(&RefundRequest::new(reference.clone())).await
        })
        .await?;
    let replay = boundary
        .execute_idempotent_mutation(&ctx, || async {
            moyasar.refund(&RefundRequest::new(reference.clone())).await
        })
        .await?;
    assert_eq!(first.refund_id, replay.refund_id);
    assert_eq!(moyasar.refund_calls.load(Ordering::SeqCst), 1);
    Ok(())
}

async fn demo_webhook_dedup(
    moyasar: Arc<RegionalMockProvider>,
    stripe: Arc<RegionalMockProvider>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut providers: HashMap<ProviderId, Arc<dyn PaymentProvider>> = HashMap::new();
    providers.insert(moyasar.id().clone(), moyasar);
    providers.insert(stripe.id().clone(), stripe);
    let dispatcher = WebhookDispatcher::new(providers, InMemoryDedupStore::new());

    let mut headers = BTreeMap::new();
    headers.insert(
        "x-webhook-signature".to_owned(),
        "demo-moyasar-secret".to_owned(),
    );
    let raw = RawWebhookRequest {
        raw_body: b"{}".to_vec(),
        headers,
        query_params: BTreeMap::new(),
        method: HttpMethod::Post,
    };

    let first_delivery = dispatcher.handle_webhook("moyasar", &raw).await?;
    let second_delivery = dispatcher.handle_webhook("moyasar", &raw).await?;
    assert!(matches!(first_delivery, WebhookOutcome::Processed(_)));
    assert!(matches!(second_delivery, WebhookOutcome::Duplicate { .. }));
    Ok(())
}

async fn run_demo() -> Result<(), Box<dyn std::error::Error>> {
    let moyasar = Arc::new(RegionalMockProvider::new("moyasar", "demo-moyasar-secret")?);
    let stripe = Arc::new(RegionalMockProvider::new("stripe", "demo-stripe-secret")?);
    let orchestrator = build_orchestrator(Arc::clone(&moyasar), Arc::clone(&stripe))?;

    let sar_req = CreatePaymentRequest::new(Money::new(15_000, "SAR")?, "ORD-SAR-01");
    let usd_req = CreatePaymentRequest::new(Money::new(4_200, "USD")?, "ORD-USD-01");
    let sar_res = orchestrator.create_payment(&sar_req).await?;
    let usd_res = orchestrator.create_payment(&usd_req).await?;
    assert_eq!(sar_res.reference.provider_id().as_str(), "moyasar");
    assert_eq!(usd_res.reference.provider_id().as_str(), "stripe");

    demo_idempotent_refund(&moyasar, &sar_res.reference).await?;
    demo_webhook_dedup(moyasar, stripe).await?;
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_demo().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn orchestrator_demo_runs_end_to_end() {
        run_demo()
            .await
            .expect("end-to-end offline demo should succeed");
    }

    #[test]
    fn debug_output_redacts_webhook_secret() {
        let provider =
            RegionalMockProvider::new("moyasar", "super-secret-e2e-token").expect("valid provider");
        let dbg = format!("{provider:?}");
        assert!(dbg.contains("[REDACTED]"));
        assert!(!dbg.contains("super-secret-e2e-token"));
    }

    #[test]
    fn constant_time_eq_rejects_mismatched_bytes_and_lengths() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
        assert!(!constant_time_eq(b"", b"a"));
        assert!(constant_time_eq(b"", b""));
    }
}
