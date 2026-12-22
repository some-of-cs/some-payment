//! Adversarial and valid webhook signature conformance fixtures.

use std::collections::BTreeMap;

use some_payment_core::{
    HttpMethod, PaymentError, PaymentProvider, PaymentStatus, RawWebhookRequest,
};

use crate::mock_transport::{DEFAULT_REFERENCE_TIMESTAMP, MockPaymentProvider};

const VALID_BODY: &[u8] = br#"{"event_id":"evt_ok","type":"payment.paid","status":"paid","amount":1500,"currency":"USD","payment_id":"pay_wh_1"}"#;
const TAMPERED_BODY: &[u8] = br#"{"event_id":"evt_ok","type":"payment.paid","status":"paid","amount":9999,"currency":"USD","payment_id":"pay_wh_1"}"#;
const RESERIALIZED_BODY: &[u8] = br#"{ "event_id": "evt_ok", "type": "payment.paid", "status": "paid", "amount": 1500, "currency": "USD", "payment_id": "pay_wh_1" }"#;

fn build_signed_req(body: &[u8], sig_header: String) -> RawWebhookRequest {
    let mut headers = BTreeMap::new();
    headers.insert("x-mock-signature".to_owned(), sig_header);
    RawWebhookRequest::new(HttpMethod::Post, body.to_vec(), headers, BTreeMap::new())
}

fn adversarial_requests(provider: &MockPaymentProvider) -> Vec<(&'static str, RawWebhookRequest)> {
    let valid_sig = provider.sign_webhook(DEFAULT_REFERENCE_TIMESTAMP, VALID_BODY);
    let stale_sig = provider.sign_webhook(DEFAULT_REFERENCE_TIMESTAMP - 301, VALID_BODY);
    let v0_sig = format!("t={DEFAULT_REFERENCE_TIMESTAMP},v0=deadbeef");

    let mut forged_headers = BTreeMap::new();
    forged_headers.insert(
        "x-webhook-token".to_owned(),
        "forged_token_value".to_owned(),
    );

    let mut v0_headers = BTreeMap::new();
    v0_headers.insert("stripe-signature".to_owned(), v0_sig);

    vec![
        (
            "tampered_body",
            build_signed_req(TAMPERED_BODY, valid_sig.clone()),
        ),
        (
            "reserialized_whitespace",
            build_signed_req(RESERIALIZED_BODY, valid_sig),
        ),
        ("stale_timestamp", build_signed_req(VALID_BODY, stale_sig)),
        (
            "stripe_v0_only",
            RawWebhookRequest::new(
                HttpMethod::Post,
                VALID_BODY.to_vec(),
                v0_headers,
                BTreeMap::new(),
            ),
        ),
        (
            "forged_token",
            RawWebhookRequest::new(
                HttpMethod::Post,
                VALID_BODY.to_vec(),
                forged_headers,
                BTreeMap::new(),
            ),
        ),
        (
            "missing_auth",
            RawWebhookRequest::new(
                HttpMethod::Post,
                VALID_BODY.to_vec(),
                BTreeMap::new(),
                BTreeMap::new(),
            ),
        ),
    ]
}

fn assert_rejected(
    label: &str,
    outcome: Result<some_payment_core::NormalizedWebhookEvent, PaymentError>,
) -> Result<(), String> {
    match outcome {
        Err(PaymentError::WebhookVerificationFailed { .. }) => Ok(()),
        Err(err) => Err(format!("{label}: unexpected error variant: {err}")),
        Ok(_) => Err(format!("{label}: expected webhook rejection, got Ok")),
    }
}

/// Executes 6 adversarial webhook rejection fixtures and 1 valid signed
/// fixture against `provider`.
///
/// # Errors
///
/// Returns `Err(String)` if any adversarial payload is accepted or returns the
/// wrong error variant, or if the valid fixture fails to normalize to
/// [`PaymentStatus::Paid`].
pub async fn run_webhook_fixtures(provider: &MockPaymentProvider) -> Result<usize, String> {
    let mut passed = 0_usize;
    for (label, req) in adversarial_requests(provider) {
        assert_rejected(label, provider.parse_and_verify_webhook(&req).await)?;
        passed += 1;
    }
    let valid_req = build_signed_req(
        VALID_BODY,
        provider.sign_webhook(DEFAULT_REFERENCE_TIMESTAMP, VALID_BODY),
    );
    let event = provider
        .parse_and_verify_webhook(&valid_req)
        .await
        .map_err(|err| format!("valid_webhook failed: {err}"))?;
    if event.status != Some(PaymentStatus::Paid) {
        return Err(format!(
            "valid_webhook: expected Paid status, got {:?}",
            event.status
        ));
    }
    Ok(passed + 1)
}

#[cfg(test)]
mod tests {
    use some_payment_core::{PaymentCapabilities, ProviderId};

    use super::*;

    #[tokio::test]
    async fn run_webhook_fixtures_passes_all_seven_cases() {
        let provider = MockPaymentProvider::new(
            ProviderId::try_new("mock").unwrap(),
            PaymentCapabilities::empty(),
        );
        assert_eq!(run_webhook_fixtures(&provider).await.unwrap(), 7);
    }
}
