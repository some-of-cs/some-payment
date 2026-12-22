//! Secret-leak and canary redaction audit across debug, display, and webhooks.

use std::collections::BTreeMap;

use some_payment_core::{HttpMethod, PaymentError, PaymentProvider, RawWebhookRequest};

use crate::mock_transport::{DEFAULT_REFERENCE_TIMESTAMP, MockPaymentProvider};

/// Synthetic canary secret checked for zero leakage across all surfaces.
pub const CANARY_SECRET: &str = "CANARY_SECRET_KEY_999";

fn assert_absent(surface: &str, haystack: &str) -> Result<(), String> {
    if haystack.contains(CANARY_SECRET) {
        return Err(format!("{surface}: leaked canary secret"));
    }
    Ok(())
}

/// Audits that [`CANARY_SECRET`] never appears in provider `Debug`,
/// [`PaymentError::WebhookVerificationFailed`] `Debug`/`Display`, or a
/// normalized webhook's `raw_redacted` JSON.
///
/// # Errors
///
/// Returns `Err(String)` if any audited surface exposes [`CANARY_SECRET`] or
/// if the canary webhook fixture fails verification.
pub async fn audit_secret_redaction(provider: &MockPaymentProvider) -> Result<usize, String> {
    let provider_dbg = format!("{provider:?}");
    assert_absent("provider Debug", &provider_dbg)?;

    // `some-payment-core` intentionally redacts `reason` in both `Display` and `Debug`
    // (verified by `display_and_debug_redact_secret_payloads`).
    let err = PaymentError::WebhookVerificationFailed {
        provider: provider.id().clone(),
        reason: CANARY_SECRET.to_owned(),
    };
    assert_absent("WebhookVerificationFailed Debug", &format!("{err:?}"))?;
    assert_absent("WebhookVerificationFailed Display", &format!("{err}"))?;

    let body = format!(
        r#"{{"event_id":"evt_canary","type":"payment.paid","status":"paid","secret_token":"{CANARY_SECRET}"}}"#
    );
    let mut headers = BTreeMap::new();
    headers.insert(
        "x-mock-signature".to_owned(),
        provider.sign_webhook(DEFAULT_REFERENCE_TIMESTAMP, body.as_bytes()),
    );
    let req = RawWebhookRequest::new(
        HttpMethod::Post,
        body.into_bytes(),
        headers,
        BTreeMap::new(),
    );
    let event = provider
        .parse_and_verify_webhook(&req)
        .await
        .map_err(|err| format!("canary webhook verification failed: {err}"))?;
    assert_absent("raw_redacted JSON", &event.raw_redacted.to_string())?;
    Ok(4)
}

#[cfg(test)]
mod tests {
    use some_payment_core::{PaymentCapabilities, ProviderId};

    use super::*;

    #[tokio::test]
    async fn audit_secret_redaction_passes_with_canary_configured() {
        let provider = MockPaymentProvider::new(
            ProviderId::try_new("mock").unwrap(),
            PaymentCapabilities::empty(),
        )
        .with_webhook_secret(CANARY_SECRET)
        .with_api_key(CANARY_SECRET);
        assert_eq!(audit_secret_redaction(&provider).await.unwrap(), 4);
    }
}
