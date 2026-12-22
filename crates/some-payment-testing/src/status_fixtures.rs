//! Decline and partial-lifecycle status normalization fixtures.

use some_payment_core::{
    CaptureMode, CaptureRequest, CreatePaymentRequest, Money, PaymentCapabilities, PaymentError,
    PaymentProvider, PaymentResult, PaymentStatus, RefundRequest, RefundStatus,
};

/// Decline fixture modeling a gateway failure payload that must never map to
/// [`PaymentStatus::Paid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeclineFixture {
    /// Unique identifier for this fixture.
    pub name: &'static str,
    /// Order identifier triggering the decline path on mock providers.
    pub order_id: &'static str,
    /// Originating gateway label.
    pub source_gateway: &'static str,
    /// Raw vendor status string in the fixture payload.
    pub raw_status: &'static str,
    /// Representative gateway JSON payload for the failure case.
    pub payload_json: &'static str,
}

/// Returns standard decline fixtures covering Moyasar, Stripe, and Paymob.
#[must_use]
pub fn standard_decline_fixtures() -> Vec<DeclineFixture> {
    vec![
        DeclineFixture {
            name: "moyasar_201_failed",
            order_id: "decline_moyasar_201_failed",
            source_gateway: "moyasar",
            raw_status: "failed",
            payload_json: r#"{"http_status":201,"status":"failed","source":{"message":"DECLINED"}}"#,
        },
        DeclineFixture {
            name: "stripe_requires_payment_method",
            order_id: "decline_stripe_requires_payment_method",
            source_gateway: "stripe",
            raw_status: "requires_payment_method",
            payload_json: r#"{"status":"requires_payment_method","last_payment_error":{"code":"card_declined"}}"#,
        },
        DeclineFixture {
            name: "paymob_error_occured",
            order_id: "decline_paymob_error_occured",
            source_gateway: "paymob",
            raw_status: "error_occured",
            payload_json: r#"{"success":false,"error_occured":true,"data":{"message":"Insufficient Funds"}}"#,
        },
        DeclineFixture {
            name: "mock_status_failed",
            order_id: "decline_status_failed_response",
            source_gateway: "mock",
            raw_status: "failed",
            payload_json: r#"{"status":"failed"}"#,
        },
    ]
}

fn verify_decline_fixture(
    name: &str,
    outcome: Result<PaymentResult, PaymentError>,
) -> Result<(), String> {
    match outcome {
        Ok(res) if res.status == PaymentStatus::Paid => {
            Err(format!("{name}: false-positive PaymentStatus::Paid"))
        }
        Ok(_) | Err(PaymentError::CardDeclined { .. } | PaymentError::ThreeDsFailed { .. }) => {
            Ok(())
        }
        Err(err) => Err(format!("{name}: unexpected error variant: {err}")),
    }
}

async fn check_partial_capture(provider: &dyn PaymentProvider) -> Result<usize, String> {
    let caps = provider.capabilities();
    if !caps.contains(PaymentCapabilities::AUTH_CAPTURE | PaymentCapabilities::PARTIAL_CAPTURE) {
        return Ok(0);
    }
    let money = Money::new(10_000, "USD").map_err(|err| err.to_string())?;
    let auth_req = CreatePaymentRequest::new(money, "status_partial_cap")
        .with_capture_mode(CaptureMode::Manual);
    let auth = provider
        .create_payment(&auth_req)
        .await
        .map_err(|err| format!("partial capture auth failed: {err}"))?;
    let partial = Money::new(4_000, "USD").map_err(|err| err.to_string())?;
    let cap = provider
        .capture(&CaptureRequest::new(auth.reference).with_amount(partial))
        .await
        .map_err(|err| format!("partial capture failed: {err}"))?;
    if cap.status != PaymentStatus::PartiallyCaptured {
        return Err(format!("expected PartiallyCaptured, got {:?}", cap.status));
    }
    Ok(1)
}

async fn check_partial_refund(provider: &dyn PaymentProvider) -> Result<usize, String> {
    let caps = provider.capabilities();
    if !caps.contains(PaymentCapabilities::REFUND | PaymentCapabilities::PARTIAL_REFUND) {
        return Ok(0);
    }
    let money = Money::new(10_000, "SAR").map_err(|err| err.to_string())?;
    let paid = provider
        .create_payment(&CreatePaymentRequest::new(money, "status_partial_ref"))
        .await
        .map_err(|err| format!("partial refund setup failed: {err}"))?;
    let partial = Money::new(3_000, "SAR").map_err(|err| err.to_string())?;
    let refund = provider
        .refund(&RefundRequest::new(paid.reference).with_amount(partial))
        .await
        .map_err(|err| format!("partial refund failed: {err}"))?;
    if refund.status == RefundStatus::Failed {
        return Err("partial refund returned RefundStatus::Failed".to_owned());
    }
    Ok(1)
}

/// Runs all [`standard_decline_fixtures`] plus optional partial capture and
/// partial refund checks against `provider`.
///
/// # Errors
///
/// Returns `Err(String)` if any decline fixture falsely reports
/// [`PaymentStatus::Paid`] or if a partial lifecycle status assertion fails.
pub async fn run_status_fixtures(provider: &dyn PaymentProvider) -> Result<usize, String> {
    let money = Money::new(5_000, "USD").map_err(|err| err.to_string())?;
    let mut passed = 0_usize;
    for fixture in &standard_decline_fixtures() {
        let req = CreatePaymentRequest::new(money.clone(), fixture.order_id);
        verify_decline_fixture(fixture.name, provider.create_payment(&req).await)?;
        passed += 1;
    }
    passed += check_partial_capture(provider).await?;
    passed += check_partial_refund(provider).await?;
    Ok(passed)
}

#[cfg(test)]
mod tests {
    use some_payment_core::ProviderId;

    use super::*;
    use crate::mock_transport::MockPaymentProvider;

    #[test]
    fn fixtures_include_moyasar_stripe_and_paymob() {
        let gateways: Vec<&str> = standard_decline_fixtures()
            .into_iter()
            .map(|f| f.source_gateway)
            .collect();
        assert!(gateways.contains(&"moyasar"));
        assert!(gateways.contains(&"stripe"));
        assert!(gateways.contains(&"paymob"));
    }

    #[tokio::test]
    async fn run_status_fixtures_passes_with_full_capabilities() {
        let caps = PaymentCapabilities::DIRECT_PAYMENT
            | PaymentCapabilities::AUTH_CAPTURE
            | PaymentCapabilities::PARTIAL_CAPTURE
            | PaymentCapabilities::REFUND
            | PaymentCapabilities::PARTIAL_REFUND;
        let provider = MockPaymentProvider::new(ProviderId::try_new("mock").unwrap(), caps);
        assert_eq!(run_status_fixtures(&provider).await.unwrap(), 6);
    }
}
