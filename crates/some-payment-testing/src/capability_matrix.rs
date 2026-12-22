//! Fail-closed capability matrix conformance gate.

use std::future::Future;

use some_payment_core::{
    CaptureMode, CaptureRequest, CheckoutSessionRequest, CreatePaymentRequest, Money,
    PaymentCapabilities, PaymentError, PaymentProvider, ProviderReference, RefundRequest,
    SplitInstruction, VoidRequest,
};

use crate::mock_transport::CountingMockServer;

struct CapProbe<'a> {
    provider: &'a dyn PaymentProvider,
    server: &'a CountingMockServer,
}

impl CapProbe<'_> {
    fn assert_unsupported_zero_calls<T>(
        &self,
        label: &str,
        result: Result<T, PaymentError>,
    ) -> Result<(), String> {
        if !matches!(result, Err(PaymentError::Unsupported { .. })) {
            return Err(format!("{label}: expected PaymentError::Unsupported"));
        }
        if self.server.call_count() != 0 {
            return Err(format!(
                "{label}: expected 0 transport calls, got {}",
                self.server.call_count()
            ));
        }
        Ok(())
    }

    async fn verify_unclaimed<T, F, Fut>(
        &self,
        flag: PaymentCapabilities,
        label: &str,
        op: F,
    ) -> Result<usize, String>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, PaymentError>>,
    {
        if self.provider.capabilities().intersects(flag) {
            return Ok(0);
        }
        self.server.reset();
        self.assert_unsupported_zero_calls(label, op().await)?;
        Ok(1)
    }
}

fn sample_reference(provider: &dyn PaymentProvider) -> Result<ProviderReference, String> {
    ProviderReference::builder(provider.id().clone())
        .payment_id("pay_cap_probe")
        .order_id("ord_cap_probe")
        .build()
        .map_err(|err| err.to_string())
}

fn split_payment_request(money: &Money) -> CreatePaymentRequest {
    let mut req = CreatePaymentRequest::new(money.clone(), "cap_splits");
    req.splits.push(SplitInstruction {
        recipient_id: "acct_split_1".to_owned(),
        amount: 500,
        fee_source: true,
    });
    req
}

async fn check_capture_and_void_caps(
    probe: &CapProbe<'_>,
    reference: &ProviderReference,
    money: &Money,
) -> Result<usize, String> {
    let auth_req =
        CreatePaymentRequest::new(money.clone(), "cap_auth").with_capture_mode(CaptureMode::Manual);
    let partial_cap_req = CaptureRequest::new(reference.clone()).with_amount(money.clone());
    let void_req = VoidRequest::new(reference.clone());
    let void_flags =
        PaymentCapabilities::VOID_AUTHORIZED | PaymentCapabilities::VOID_SETTLED_WINDOW;
    let c1 = probe
        .verify_unclaimed(PaymentCapabilities::AUTH_CAPTURE, "AUTH_CAPTURE", || {
            probe.provider.create_payment(&auth_req)
        })
        .await?;
    let c2 = probe
        .verify_unclaimed(
            PaymentCapabilities::PARTIAL_CAPTURE,
            "PARTIAL_CAPTURE",
            || probe.provider.capture(&partial_cap_req),
        )
        .await?;
    let c3 = probe
        .verify_unclaimed(void_flags, "VOID_AUTHORIZED", || {
            probe.provider.void_payment(&void_req)
        })
        .await?;
    Ok(c1 + c2 + c3)
}

async fn check_refund_checkout_and_splits(
    probe: &CapProbe<'_>,
    reference: &ProviderReference,
    money: &Money,
) -> Result<usize, String> {
    let refund_req = RefundRequest::new(reference.clone());
    let partial_ref_req = RefundRequest::new(reference.clone()).with_amount(money.clone());
    let checkout_req =
        CheckoutSessionRequest::new(money.clone(), "cap_chk", "https://example.com/ok");
    let splits_req = split_payment_request(money);
    let c1 = probe
        .verify_unclaimed(PaymentCapabilities::REFUND, "REFUND", || {
            probe.provider.refund(&refund_req)
        })
        .await?;
    let c2 = probe
        .verify_unclaimed(
            PaymentCapabilities::PARTIAL_REFUND,
            "PARTIAL_REFUND",
            || probe.provider.refund(&partial_ref_req),
        )
        .await?;
    let c3 = probe
        .verify_unclaimed(
            PaymentCapabilities::HOSTED_CHECKOUT,
            "HOSTED_CHECKOUT",
            || probe.provider.create_checkout(&checkout_req),
        )
        .await?;
    let c4 = probe
        .verify_unclaimed(PaymentCapabilities::SPLITS, "SPLITS", || {
            probe.provider.create_payment(&splits_req)
        })
        .await?;
    Ok(c1 + c2 + c3 + c4)
}

/// Verifies every unclaimed capability fails closed with
/// [`PaymentError::Unsupported`] and zero calls recorded on `server`.
///
/// # Errors
///
/// Returns `Err(String)` if any unclaimed capability succeeds, returns an
/// unexpected error variant, or triggers a transport call.
pub async fn run_capability_matrix(
    provider: &dyn PaymentProvider,
    server: &CountingMockServer,
) -> Result<usize, String> {
    let money = Money::new(1_000, "USD").map_err(|err| err.to_string())?;
    let reference = sample_reference(provider)?;
    let probe = CapProbe { provider, server };
    let a = check_capture_and_void_caps(&probe, &reference, &money).await?;
    let b = check_refund_checkout_and_splits(&probe, &reference, &money).await?;
    Ok(a + b)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use some_payment_core::ProviderId;

    use super::*;
    use crate::mock_transport::MockPaymentProvider;

    #[tokio::test]
    async fn empty_capabilities_verify_all_seven_unclaimed_gates() {
        let server = Arc::new(CountingMockServer::new());
        let provider = MockPaymentProvider::new(
            ProviderId::try_new("mock").unwrap(),
            PaymentCapabilities::DIRECT_PAYMENT,
        )
        .with_server(Arc::clone(&server));
        let checked = run_capability_matrix(&provider, &server).await.unwrap();
        assert_eq!(checked, 7);
        assert_eq!(server.call_count(), 0);
    }
}
