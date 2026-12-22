//! Feature-gated Paymob adapter re-exports (`feature = "paymob"`).
//!
//! Re-exports [`PaymobCredentials`], [`PaymobProvider`],
//! [`PaymobProviderConfig`], [`PaymobRegion`], and [`IntegrationRoutingConfig`]
//! from `some-paymob`'s `some-payment-adapter` module, alongside a convenience
//! constructor [`paymob_provider`].

#![forbid(unsafe_code)]

use some_payment_core::PaymentError;
pub use some_paymob::adapter::paymob_provider::{
    PaymobCredentials, PaymobProvider, PaymobProviderConfig,
};
pub use some_paymob::alignment::integration_validation::IntegrationRoutingConfig;
pub use some_paymob::alignment::region_checkout::PaymobRegion;

/// Validates `config` and constructs a [`PaymobProvider`].
///
/// # Errors
///
/// Returns [`PaymentError::ConfigurationError`] if required Paymob credentials
/// are empty, the base URL violates transport security rules, or HTTP client
/// initialization fails.
///
/// # Examples
///
/// ```
/// use some_payment::providers::paymob::{
///     IntegrationRoutingConfig, PaymobCredentials, PaymobProviderConfig, PaymobRegion,
///     paymob_provider,
/// };
/// use some_payment_core::{PaymentCapabilities, PaymentProvider};
///
/// let routing = IntegrationRoutingConfig::new(vec![1001]).with_auth_integration_id(2002);
/// let credentials = PaymobCredentials::new(
///     "egy_sk_test_example",
///     "api_key_example",
///     "hmac_secret_example",
///     "egy_pk_test_example",
/// );
/// let config = PaymobProviderConfig::new(PaymobRegion::Egypt, routing, credentials);
/// let provider = paymob_provider(config).expect("valid Paymob configuration");
///
/// assert_eq!(provider.id().as_str(), "paymob");
/// assert!(
///     provider
///         .capabilities()
///         .contains(PaymentCapabilities::AUTH_CAPTURE)
/// );
///
/// let debug = format!("{provider:?}");
/// assert!(debug.contains("[REDACTED]"));
/// assert!(!debug.contains("egy_sk_test_example"));
/// assert!(!debug.contains("hmac_secret_example"));
/// ```
pub fn paymob_provider(config: PaymobProviderConfig) -> Result<PaymobProvider, PaymentError> {
    PaymobProvider::new(config)
}

#[cfg(test)]
mod tests {
    use some_payment_core::{PaymentCapabilities, PaymentProvider};

    use super::{
        IntegrationRoutingConfig, PaymobCredentials, PaymobProviderConfig, PaymobRegion,
        paymob_provider,
    };

    #[test]
    fn constructs_paymob_provider_and_redacts_secrets() {
        let routing = IntegrationRoutingConfig::new(vec![1001]).with_auth_integration_id(2002);
        let credentials = PaymobCredentials::new(
            "egy_sk_test_canary",
            "api_key_canary",
            "hmac_secret_canary",
            "egy_pk_test_canary",
        );
        let config = PaymobProviderConfig::new(PaymobRegion::Egypt, routing, credentials);
        let provider = paymob_provider(config).expect("valid Paymob provider config");

        assert_eq!(provider.id().as_str(), "paymob");
        assert!(
            provider
                .capabilities()
                .contains(PaymentCapabilities::AUTH_CAPTURE)
        );
        let debug = format!("{provider:?}");
        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains("egy_sk_test_canary"));
        assert!(!debug.contains("api_key_canary"));
        assert!(!debug.contains("hmac_secret_canary"));
        assert!(!debug.contains("egy_pk_test_canary"));
    }
}
