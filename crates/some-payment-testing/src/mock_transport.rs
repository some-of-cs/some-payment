//! Offline counting mock transport and configurable [`MockPaymentProvider`].

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use some_payment_core::{
    CaptureMode, CaptureRequest, CheckoutSessionRequest, CreatePaymentRequest, Money,
    NormalizedWebhookEvent, PaymentCapabilities, PaymentError, PaymentProvider, PaymentResult,
    PaymentStatus, ProviderId, ProviderReference, RawWebhookRequest, RefundRequest, RefundResult,
    RefundStatus, VoidRequest,
};

/// Default synthetic webhook secret used by [`MockPaymentProvider`].
pub const DEFAULT_MOCK_WEBHOOK_SECRET: &str = "CANARY_SECRET_KEY_999";

/// Default synthetic API key used by [`MockPaymentProvider`].
pub const DEFAULT_MOCK_API_KEY: &str = "sk_test_mock_0000000000000000";

/// Default deterministic Unix timestamp used for offline webhook verification.
pub const DEFAULT_REFERENCE_TIMESTAMP: u64 = 1_700_000_000;

/// Maximum permitted timestamp skew in seconds (`5` minutes).
pub const DEFAULT_MAX_SKEW_SECS: u64 = 300;

/// Thread-safe offline call counter standing in for an HTTP transport server.
#[derive(Debug, Default)]
pub struct CountingMockServer {
    calls: AtomicUsize,
}

impl CountingMockServer {
    /// Creates a new [`CountingMockServer`] with a zero call count.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Increments the recorded request counter and returns the new total.
    pub fn record_call(&self) -> usize {
        self.calls.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Returns the total number of transport calls recorded so far.
    #[must_use]
    pub fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// Resets the recorded call count back to zero.
    pub fn reset(&self) {
        self.calls.store(0, Ordering::SeqCst);
    }
}

/// Performs a constant-time byte-slice equality check via XOR folding.
///
/// Folds the length difference into `diff` alongside every byte index up to
/// `left.len().max(right.len())` with zero early return on length or byte
/// mismatch.
#[must_use]
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut diff = left.len() ^ right.len();
    let max_len = left.len().max(right.len());
    for idx in 0..max_len {
        let a = left.get(idx).copied().unwrap_or(0);
        let b = right.get(idx).copied().unwrap_or(0);
        diff |= usize::from(a ^ b);
    }
    diff == 0
}

/// Test-only deterministic offline mock digest for [`MockPaymentProvider`].
///
/// **WARNING:** This is NOT a cryptographic HMAC and MUST NEVER be used in
/// production webhook verification. It exists strictly so offline conformance
/// tests can verify signature-header parsing, timestamp skew checks, and
/// tamper detection with zero external crypto dependencies.
fn compute_mock_signature_hex(secret: &str, timestamp: u64, raw_body: &[u8]) -> String {
    let mut acc_a: u64 = 0xcbf2_9ce4_8422_2325;
    let mut acc_b: u64 = 0x9e37_79b9_7f4a_7c15;
    for byte in secret
        .as_bytes()
        .iter()
        .chain(b".".iter())
        .chain(timestamp.to_string().as_bytes())
        .chain(b".".iter())
        .chain(raw_body.iter())
    {
        acc_a ^= u64::from(*byte);
        acc_a = acc_a.wrapping_mul(0x0100_0000_01b3);
        acc_b = acc_b.rotate_left(7) ^ u64::from(*byte);
        acc_b = acc_b.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    }
    format!("{acc_a:016x}{acc_b:016x}")
}

fn parse_sig_header(header: &str) -> Option<(u64, &str)> {
    let mut timestamp = None;
    let mut v1_sig = None;
    for part in header.split(',') {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        if key == "t" {
            timestamp = value.parse::<u64>().ok();
        } else if key == "v1" {
            v1_sig = Some(value);
        }
    }
    Some((timestamp?, v1_sig?))
}

fn extract_sig_header(raw: &RawWebhookRequest) -> Option<&str> {
    raw.header("x-mock-signature")
        .or_else(|| raw.header("stripe-signature"))
}

fn extract_json_money(value: &serde_json::Value) -> Option<Money> {
    let amount = value.get("amount")?.as_u64()?;
    let currency = value.get("currency")?.as_str()?;
    Money::new(amount, currency).ok()
}

fn extract_json_status(value: &serde_json::Value) -> Option<PaymentStatus> {
    value
        .get("status")
        .and_then(serde_json::Value::as_str)
        .and_then(PaymentStatus::from_slug)
}

fn scrub_secret_fields(mut value: serde_json::Value) -> serde_json::Value {
    if let Some(map) = value.as_object_mut() {
        map.remove("secret_token");
        map.remove("webhook_secret");
        map.remove("api_key");
    }
    value
}

/// Configurable, offline [`PaymentProvider`] used by the conformance suite.
///
/// Implements a manual [`fmt::Debug`] formatter that always prints
/// `"[REDACTED]"` for `webhook_secret` and `api_key`.
pub struct MockPaymentProvider {
    id: ProviderId,
    capabilities: PaymentCapabilities,
    server: Option<Arc<CountingMockServer>>,
    webhook_secret: String,
    api_key: String,
    reference_timestamp: u64,
    max_skew_secs: u64,
    payments: Mutex<BTreeMap<String, PaymentResult>>,
    next_seq: AtomicUsize,
}

impl fmt::Debug for MockPaymentProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MockPaymentProvider")
            .field("id", &self.id)
            .field("capabilities", &self.capabilities)
            .field("has_server", &self.server.is_some())
            .field("webhook_secret", &"[REDACTED]")
            .field("api_key", &"[REDACTED]")
            .field("reference_timestamp", &self.reference_timestamp)
            .field("max_skew_secs", &self.max_skew_secs)
            .finish()
    }
}

impl MockPaymentProvider {
    /// Creates a new [`MockPaymentProvider`] with the given ID and capabilities.
    #[must_use]
    pub fn new(id: ProviderId, capabilities: PaymentCapabilities) -> Self {
        Self {
            id,
            capabilities,
            server: None,
            webhook_secret: DEFAULT_MOCK_WEBHOOK_SECRET.to_owned(),
            api_key: DEFAULT_MOCK_API_KEY.to_owned(),
            reference_timestamp: DEFAULT_REFERENCE_TIMESTAMP,
            max_skew_secs: DEFAULT_MAX_SKEW_SECS,
            payments: Mutex::new(BTreeMap::new()),
            next_seq: AtomicUsize::new(1),
        }
    }

    /// Attaches a [`CountingMockServer`] to track transport calls.
    #[must_use]
    pub fn with_server(mut self, server: Arc<CountingMockServer>) -> Self {
        self.server = Some(server);
        self
    }

    /// Configures the synthetic webhook signing secret.
    #[must_use]
    pub fn with_webhook_secret(mut self, secret: impl Into<String>) -> Self {
        self.webhook_secret = secret.into();
        self
    }

    /// Configures the synthetic API key (always redacted in `Debug`).
    #[must_use]
    pub fn with_api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = key.into();
        self
    }

    /// Overrides the deterministic Unix timestamp used for replay checks.
    #[must_use]
    pub fn with_reference_timestamp(mut self, timestamp: u64) -> Self {
        self.reference_timestamp = timestamp;
        self
    }

    /// Returns the attached [`CountingMockServer`], if any.
    #[must_use]
    pub fn server(&self) -> Option<&Arc<CountingMockServer>> {
        self.server.as_ref()
    }

    /// Produces a valid `t=<timestamp>,v1=<hex>` signature header for `raw_body`.
    #[must_use]
    pub fn sign_webhook(&self, timestamp: u64, raw_body: &[u8]) -> String {
        let sig = compute_mock_signature_hex(&self.webhook_secret, timestamp, raw_body);
        format!("t={timestamp},v1={sig}")
    }

    fn require_cap(&self, cap: PaymentCapabilities, op: &str) -> Result<(), PaymentError> {
        if !self.capabilities.contains(cap) {
            return Err(PaymentError::unsupported(&self.id, op));
        }
        Ok(())
    }

    fn check_create_capabilities(&self, req: &CreatePaymentRequest) -> Result<(), PaymentError> {
        let can_create = self
            .capabilities
            .contains(PaymentCapabilities::DIRECT_PAYMENT)
            || self
                .capabilities
                .contains(PaymentCapabilities::EMBEDDED_INTENT);
        if !can_create {
            return Err(PaymentError::unsupported(&self.id, "create_payment"));
        }
        if req.capture_mode == CaptureMode::Manual {
            self.require_cap(PaymentCapabilities::AUTH_CAPTURE, "auth_capture")?;
        }
        if !req.splits.is_empty() {
            self.require_cap(PaymentCapabilities::SPLITS, "splits")?;
        }
        Ok(())
    }

    fn record_call(&self) {
        if let Some(server) = &self.server {
            server.record_call();
        }
    }

    fn next_id(&self, prefix: &str) -> String {
        let seq = self.next_seq.fetch_add(1, Ordering::SeqCst);
        format!("{prefix}_{}_{seq}", self.id.as_str())
    }

    fn store_payment(&self, result: &PaymentResult) {
        let Some(payment_id) = result.reference.payment_id.as_deref() else {
            return;
        };
        if let Ok(mut guard) = self.payments.lock() {
            guard.insert(payment_id.to_owned(), result.clone());
        }
    }

    fn load_payment(&self, reference: &ProviderReference) -> Result<PaymentResult, PaymentError> {
        let payment_id = reference.payment_id.as_deref().ok_or_else(|| {
            PaymentError::validation("provider reference missing payment_id")
        })?;
        let guard = self.payments.lock().map_err(|_| {
            PaymentError::ProviderUnavailable {
                provider: self.id.clone(),
                http_status: Some(500),
                indeterminate: true,
                message: "mock state lock poisoned".to_owned(),
            }
        })?;
        guard.get(payment_id).cloned().ok_or_else(|| {
            PaymentError::ProviderUnavailable {
                provider: self.id.clone(),
                http_status: Some(404),
                indeterminate: false,
                message: "payment not found".to_owned(),
            }
        })
    }

    fn verify_signature_header(&self, header: &str, body: &[u8]) -> Result<(), PaymentError> {
        let (ts, provided_v1) = parse_sig_header(header).ok_or_else(|| {
            PaymentError::WebhookVerificationFailed {
                provider: self.id.clone(),
                reason: "missing timestamp or v1 signature".to_owned(),
            }
        })?;
        if self.reference_timestamp.abs_diff(ts) > self.max_skew_secs {
            return Err(PaymentError::WebhookVerificationFailed {
                provider: self.id.clone(),
                reason: "webhook timestamp outside tolerance window".to_owned(),
            });
        }
        let expected = compute_mock_signature_hex(&self.webhook_secret, ts, body);
        if !constant_time_eq(expected.as_bytes(), provided_v1.as_bytes()) {
            return Err(PaymentError::WebhookVerificationFailed {
                provider: self.id.clone(),
                reason: "webhook signature mismatch".to_owned(),
            });
        }
        Ok(())
    }

    fn verify_token_header(&self, token: &str) -> Result<(), PaymentError> {
        if !constant_time_eq(self.webhook_secret.as_bytes(), token.as_bytes()) {
            return Err(PaymentError::WebhookVerificationFailed {
                provider: self.id.clone(),
                reason: "invalid webhook secret token".to_owned(),
            });
        }
        Ok(())
    }

    fn verify_webhook_auth(&self, raw: &RawWebhookRequest) -> Result<(), PaymentError> {
        if let Some(sig) = extract_sig_header(raw) {
            return self.verify_signature_header(sig, &raw.raw_body);
        }
        if let Some(token) = raw.header("x-webhook-token") {
            return self.verify_token_header(token);
        }
        Err(PaymentError::WebhookVerificationFailed {
            provider: self.id.clone(),
            reason: "missing webhook authentication header".to_owned(),
        })
    }

    fn build_reference(&self, payment_id: &str, order_id: &str) -> Result<ProviderReference, PaymentError> {
        ProviderReference::builder(self.id.clone())
            .payment_id(payment_id)
            .order_id(order_id)
            .build()
    }

    fn build_webhook_event(
        &self,
        payload: serde_json::Value,
    ) -> Result<NormalizedWebhookEvent, PaymentError> {
        let event_id = payload
            .get("event_id")
            .or_else(|| payload.get("id"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("evt_mock")
            .to_owned();
        let event_type = payload
            .get("event_type")
            .or_else(|| payload.get("type"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("payment.updated")
            .to_owned();
        let reference = payload
            .get("payment_id")
            .and_then(serde_json::Value::as_str)
            .map(|pid| self.build_reference(pid, "ord_webhook"))
            .transpose()?;
        Ok(NormalizedWebhookEvent {
            provider_id: self.id.clone(),
            event_id,
            event_type,
            livemode: false,
            requires_hydration: false,
            reference,
            status: extract_json_status(&payload),
            money: extract_json_money(&payload),
            verification_challenge: None,
            raw_redacted: scrub_secret_fields(payload),
        })
    }
}

#[async_trait]
impl PaymentProvider for MockPaymentProvider {
    fn id(&self) -> &ProviderId {
        &self.id
    }

    fn capabilities(&self) -> PaymentCapabilities {
        self.capabilities
    }

    async fn create_payment(
        &self,
        req: &CreatePaymentRequest,
    ) -> Result<PaymentResult, PaymentError> {
        self.check_create_capabilities(req)?;
        self.record_call();
        if req.order_id.starts_with("decline_status_") {
            let reference = self.build_reference(&self.next_id("pay"), &req.order_id)?;
            let result = PaymentResult {
                reference,
                status: PaymentStatus::Failed,
                money: req.money.clone(),
                captured_amount: None,
                refunded_amount: None,
                next_action: None,
                checkout_url: None,
                livemode: false,
            };
            self.store_payment(&result);
            return Ok(result);
        }
        if req.order_id.starts_with("decline_") {
            return Err(PaymentError::CardDeclined {
                provider: self.id.clone(),
                decline_code: Some("insufficient_funds".to_owned()),
                advice_code: Some("try_again_later".to_owned()),
                message: "mock issuer declined payment".to_owned(),
            });
        }
        let status = if req.capture_mode == CaptureMode::Manual {
            PaymentStatus::Authorized
        } else {
            PaymentStatus::Paid
        };
        let captured_amount = (status == PaymentStatus::Paid).then_some(req.money.amount());
        let reference = self.build_reference(&self.next_id("pay"), &req.order_id)?;
        let result = PaymentResult {
            reference,
            status,
            money: req.money.clone(),
            captured_amount,
            refunded_amount: None,
            next_action: None,
            checkout_url: None,
            livemode: false,
        };
        self.store_payment(&result);
        Ok(result)
    }

    async fn get_payment(
        &self,
        reference: &ProviderReference,
    ) -> Result<PaymentResult, PaymentError> {
        self.record_call();
        self.load_payment(reference)
    }

    async fn create_checkout(
        &self,
        req: &CheckoutSessionRequest,
    ) -> Result<PaymentResult, PaymentError> {
        self.require_cap(PaymentCapabilities::HOSTED_CHECKOUT, "create_checkout")?;
        self.record_call();
        let payment_id = self.next_id("chk");
        let reference = self.build_reference(&payment_id, &req.order_id)?;
        let result = PaymentResult {
            reference,
            status: PaymentStatus::RequiresAction,
            money: req.money.clone(),
            captured_amount: None,
            refunded_amount: None,
            next_action: None,
            checkout_url: Some(format!("https://mock.invalid/checkout/{payment_id}")),
            livemode: false,
        };
        self.store_payment(&result);
        Ok(result)
    }

    async fn capture(&self, req: &CaptureRequest) -> Result<PaymentResult, PaymentError> {
        self.require_cap(PaymentCapabilities::AUTH_CAPTURE, "capture")?;
        if req.amount.is_some() {
            self.require_cap(PaymentCapabilities::PARTIAL_CAPTURE, "partial_capture")?;
        }
        self.record_call();
        let mut payment = self.load_payment(&req.reference)?;
        let capture_amt = req
            .amount
            .as_ref()
            .map_or(payment.money.amount(), Money::amount);
        let is_partial = capture_amt < payment.money.amount();
        payment.status = if is_partial {
            PaymentStatus::PartiallyCaptured
        } else {
            PaymentStatus::Captured
        };
        payment.captured_amount = Some(capture_amt);
        self.store_payment(&payment);
        Ok(payment)
    }

    async fn void_payment(&self, req: &VoidRequest) -> Result<PaymentResult, PaymentError> {
        let can_void = self
            .capabilities
            .contains(PaymentCapabilities::VOID_AUTHORIZED)
            || self
                .capabilities
                .contains(PaymentCapabilities::VOID_SETTLED_WINDOW);
        if !can_void {
            return Err(PaymentError::unsupported(&self.id, "void_payment"));
        }
        self.record_call();
        let mut payment = self.load_payment(&req.reference)?;
        payment.status = PaymentStatus::Voided;
        self.store_payment(&payment);
        Ok(payment)
    }

    async fn refund(&self, req: &RefundRequest) -> Result<RefundResult, PaymentError> {
        self.require_cap(PaymentCapabilities::REFUND, "refund")?;
        if req.amount.is_some() {
            self.require_cap(PaymentCapabilities::PARTIAL_REFUND, "partial_refund")?;
        }
        self.record_call();
        let mut payment = self.load_payment(&req.reference)?;
        let refund_money = req.amount.clone().unwrap_or_else(|| payment.money.clone());
        let prev_refunded = payment.refunded_amount.unwrap_or(0);
        let total_refunded = prev_refunded.saturating_add(refund_money.amount());
        payment.refunded_amount = Some(total_refunded);
        payment.status = if total_refunded < payment.money.amount() {
            PaymentStatus::PartiallyRefunded
        } else {
            PaymentStatus::Refunded
        };
        self.store_payment(&payment);
        Ok(RefundResult {
            refund_id: self.next_id("re"),
            payment_reference: req.reference.clone(),
            status: RefundStatus::Succeeded,
            money: refund_money,
            reason_detail: req.reason.clone(),
        })
    }

    async fn parse_and_verify_webhook(
        &self,
        raw: &RawWebhookRequest,
    ) -> Result<NormalizedWebhookEvent, PaymentError> {
        self.verify_webhook_auth(raw)?;
        let payload: serde_json::Value = serde_json::from_slice(&raw.raw_body).map_err(|_| {
            PaymentError::WebhookVerificationFailed {
                provider: self.id.clone(),
                reason: "invalid webhook JSON payload".to_owned(),
            }
        })?;
        self.build_webhook_event(payload)
    }
}

#[cfg(test)]
mod tests {
    use some_payment_core::HttpMethod;

    use super::*;

    fn provider_with_server(
        caps: PaymentCapabilities,
    ) -> (MockPaymentProvider, Arc<CountingMockServer>) {
        let server = Arc::new(CountingMockServer::new());
        let provider = MockPaymentProvider::new(ProviderId::try_new("mock").unwrap(), caps)
            .with_server(Arc::clone(&server));
        (provider, server)
    }

    #[test]
    fn debug_redacts_secrets_and_constant_time_eq_works() {
        let (provider, _) = provider_with_server(PaymentCapabilities::empty());
        let dbg = format!("{provider:?}");
        assert!(dbg.contains("[REDACTED]"));
        assert!(!dbg.contains(DEFAULT_MOCK_WEBHOOK_SECRET));
        assert!(!dbg.contains(DEFAULT_MOCK_API_KEY));
        assert!(constant_time_eq(b"abcdef", b"abcdef"));
        assert!(!constant_time_eq(b"abcdef", b"abcdeg"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
    }

    #[tokio::test]
    async fn fail_closed_capabilities_do_not_hit_transport() {
        let (provider, server) = provider_with_server(PaymentCapabilities::empty());
        let money = Money::new(1_000, "USD").unwrap();
        let err = provider
            .create_payment(&CreatePaymentRequest::new(money, "ord_1"))
            .await
            .unwrap_err();
        assert!(matches!(err, PaymentError::Unsupported { .. }));
        assert_eq!(server.call_count(), 0);
    }

    #[tokio::test]
    async fn decline_trigger_returns_error_or_failed_status() {
        let (provider, server) = provider_with_server(PaymentCapabilities::DIRECT_PAYMENT);
        let money = Money::new(2_500, "SAR").unwrap();

        let err = provider
            .create_payment(&CreatePaymentRequest::new(money.clone(), "decline_card_1"))
            .await
            .unwrap_err();
        assert!(matches!(err, PaymentError::CardDeclined { .. }));

        let failed = provider
            .create_payment(&CreatePaymentRequest::new(money, "decline_status_1"))
            .await
            .unwrap();
        assert_eq!(failed.status, PaymentStatus::Failed);
        assert_eq!(server.call_count(), 2);
    }

    #[tokio::test]
    async fn webhook_verification_accepts_valid_and_rejects_stale_or_v0() {
        let (provider, _) = provider_with_server(PaymentCapabilities::empty());
        let body = br#"{"event_id":"evt_1","type":"payment.paid","status":"paid","amount":500,"currency":"USD","secret_token":"CANARY_SECRET_KEY_999"}"#;

        let mut headers = BTreeMap::new();
        headers.insert(
            "x-mock-signature".to_owned(),
            provider.sign_webhook(DEFAULT_REFERENCE_TIMESTAMP, body),
        );
        let valid = RawWebhookRequest::new(HttpMethod::Post, body.to_vec(), headers, BTreeMap::new());
        let evt = provider.parse_and_verify_webhook(&valid).await.unwrap();
        assert_eq!(evt.status, Some(PaymentStatus::Paid));
        assert!(evt.raw_redacted.get("secret_token").is_none());

        let mut stale_headers = BTreeMap::new();
        stale_headers.insert(
            "x-mock-signature".to_owned(),
            provider.sign_webhook(DEFAULT_REFERENCE_TIMESTAMP - 301, body),
        );
        let stale = RawWebhookRequest::new(
            HttpMethod::Post,
            body.to_vec(),
            stale_headers,
            BTreeMap::new(),
        );
        assert!(provider.parse_and_verify_webhook(&stale).await.is_err());

        let mut v0_headers = BTreeMap::new();
        v0_headers.insert(
            "stripe-signature".to_owned(),
            format!("t={DEFAULT_REFERENCE_TIMESTAMP},v0=deadbeef"),
        );
        let v0_only = RawWebhookRequest::new(
            HttpMethod::Post,
            body.to_vec(),
            v0_headers,
            BTreeMap::new(),
        );
        assert!(provider.parse_and_verify_webhook(&v0_only).await.is_err());
    }
}
