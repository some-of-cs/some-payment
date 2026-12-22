//! Fail-closed capability matrix conformance gate.

use some_payment_core::{
    CaptureMode, CaptureRequest, CheckoutSessionRequest, CreatePaymentRequest, Money,
    PaymentCapabilities, PaymentError, PaymentProvider, ProviderReference, RefundRequest,
    SplitInstruction, VoidRequest,
};

use crate::mock_transport::CountingMockServer;

fn assert_unsupported_zero_calls<T>(
    label: &str,
    result: Result<T, PaymentError>,
    server: &CountingMockServer,
) -> Result<(), String> {
    if !matches!(result, Err(PaymentError::Unsupported { .. })) {
        return Err(format!("{label}: expected PaymentError::Unsupported"));
    }
    if server.call_count() != 0 {
        return Err(format!(
            "{label}: expected 0 transport calls, got {}",
            server.call_count()
        ));
    }
    Ok(())
}

fn sample_reference(provider: &dyn PaymentProvider) -> Result<ProviderReference, String> {
    ProviderReference::builder(provider.id().clone())
        .payment_id("pay_cap_probe")
        .order_id("ord_cap_probe")
        .build()
        .map_err(|err| err.to_string())
}

async fn check_unclaimed_auth_capture(
    provider: &dyn PaymentProvider,
    server: &CountingMockServer,
    money: &Money,
) -> Result<usize, String> {
    if provider
        .capabilities()
        .contains(PaymentCapabilities::AUTH_CAPTURE)
    {
        return Ok(0);
    }
    server.reset();
    let req =
        CreatePaymentRequest::new(money.clone(), "cap_auth").with_capture_mode(CaptureMode::Manual);
    assert_unsupported_zero_calls("AUTH_CAPTURE", provider.create_payment(&req).await, server)?;
    Ok(1)
}

async fn check_unclaimed_partial_capture(
    provider: &dyn PaymentProvider,
    server: &CountingMockServer,
    reference: &ProviderReference,
    money: &Money,
) -> Result<usize, String> {
    if provider
        .capabilities()
        .contains(PaymentCapabilities::PARTIAL_CAPTURE)
    {
        return Ok(0);
    }
    server.reset();
    let req = CaptureRequest::new(reference.clone()).with_amount(money.clone());
    assert_unsupported_zero_calls("PARTIAL_CAPTURE", provider.capture(&req).await, server)?;
    Ok(1)
}

async fn check_unclaimed_void(
    provider: &dyn PaymentProvider,
    server: &CountingMockServer,
    reference: &ProviderReference,
) -> Result<usize, String> {
    let caps = provider.capabilities();
    if caps.contains(PaymentCapabilities::VOID_AUTHORIZED)
        || caps.contains(PaymentCapabilities::VOID_SETTLED_WINDOW)
    {
        return Ok(0);
    }
    server.reset();
    let req = VoidRequest::new(reference.clone());
    assert_unsupported_zero_calls("VOID_AUTHORIZED", provider.void_payment(&req).await, server)?;
    Ok(1)
}

async fn check_unclaimed_refunds(
    provider: &dyn PaymentProvider,
    server: &CountingMockServer,
    reference: &ProviderReference,
    money: &Money,
) -> Result<usize, String> {
    let mut checked = 0_usize;
    let caps = provider.capabilities();
    if !caps.contains(PaymentCapabilities::REFUND) {
        server.reset();
        let req = RefundRequest::new(reference.clone());
        assert_unsupported_zero_calls("REFUND", provider.refund(&req).await, server)?;
        checked += 1;
    }
    if !caps.contains(PaymentCapabilities::PARTIAL_REFUND) {
        server.reset();
        let req = RefundRequest::new(reference.clone()).with_amount(money.clone());
        assert_unsupported_zero_calls("PARTIAL_REFUND", provider.refund(&req).await, server)?;
        checked += 1;
    }
    Ok(checked)
}

async fn check_unclaimed_checkout_and_splits(
    provider: &dyn PaymentProvider,
    server: &CountingMockServer,
    money: &Money,
) -> Result<usize, String> {
    let mut checked = 0_usize;
    let caps = provider.capabilities();
    if !caps.contains(PaymentCapabilities::HOSTED_CHECKOUT) {
        server.reset();
        let req = CheckoutSessionRequest::new(money.clone(), "cap_chk", "https://example.com/ok");
        assert_unsupported_zero_calls(
            "HOSTED_CHECKOUT",
            provider.create_checkout(&req).await,
            server,
        )?;
        checked += 1;
    }
    if !caps.contains(PaymentCapabilities::SPLITS) {
        server.reset();
        let mut req = CreatePaymentRequest::new(money.clone(), "cap_splits");
        req.splits.push(SplitInstruction {
            recipient_id: "acct_split_1".to_owned(),
            amount: 500,
            fee_source: true,
        });
        assert_unsupported_zero_calls("SPLITS", provider.create_payment(&req).await, server)?;
        checked += 1;
    }
    Ok(checked)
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
    let mut checked = 0_usize;
    checked += check_unclaimed_auth_capture(provider, server, &money).await?;
    checked += check_unclaimed_partial_capture(provider, server, &reference, &money).await?;
    checked += check_unclaimed_void(provider, server, &reference).await?;
    checked += check_unclaimed_refunds(provider, server, &reference, &money).await?;
    checked += check_unclaimed_checkout_and_splits(provider, server, &money).await?;
    Ok(checked)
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
