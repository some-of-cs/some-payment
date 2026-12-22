//! Feature-gated Stripe adapter re-exports (`feature = "stripe"`).
//!
//! Re-exports [`StripeProvider`], [`StripeProviderConfig`],
//! [`DEFAULT_STRIPE_API_BASE`], and [`DEFAULT_STRIPE_API_VERSION`] from
//! `some-stripe`'s `some-payment-adapter` module, alongside a convenience
//! constructor [`stripe_provider`].

#![forbid(unsafe_code)]

use some_payment_core::PaymentError;
pub use some_stripe::adapter::provider::{
    DEFAULT_STRIPE_API_BASE, DEFAULT_STRIPE_API_VERSION, StripeProvider, StripeProviderConfig,
};

/// Validates `config` and constructs a [`StripeProvider`].
///
/// # Errors
///
/// Returns [`PaymentError::ConfigurationError`] if `config` contains an empty
/// or invalid API key, an invalid API base URL, an empty `Stripe-Version`, a
/// negative webhook tolerance, or fails HTTP client initialization.
///
/// # Examples
///
/// ```
/// use some_payment::providers::stripe::{
///     DEFAULT_STRIPE_API_BASE, DEFAULT_STRIPE_API_VERSION, StripeProviderConfig,
///     stripe_provider,
/// };
/// use some_payment_core::PaymentProvider;
///
/// let config = StripeProviderConfig::new("sk_test_example")
///     .with_webhook_secret("whsec_example")
///     .with_api_base(DEFAULT_STRIPE_API_BASE)
///     .with_stripe_version(DEFAULT_STRIPE_API_VERSION);
///
/// let provider = stripe_provider(config).expect("valid Stripe configuration");
/// assert_eq!(provider.id().as_str(), "stripe");
///
/// let debug = format!("{provider:?}");
/// assert!(debug.contains("[REDACTED]"));
/// assert!(!debug.contains("sk_test_example"));
/// assert!(!debug.contains("whsec_example"));
/// ```
pub fn stripe_provider(config: StripeProviderConfig) -> Result<StripeProvider, PaymentError> {
    StripeProvider::new(config)
}

#[cfg(test)]
mod tests {
    use some_payment_core::PaymentProvider;

    use super::{
        DEFAULT_STRIPE_API_BASE, DEFAULT_STRIPE_API_VERSION, StripeProviderConfig, stripe_provider,
    };

    #[test]
    fn constructs_stripe_provider_and_redacts_secrets() {
        let config = StripeProviderConfig::new("sk_test_wiring_canary")
            .with_webhook_secret("whsec_wiring_canary")
            .with_api_base(DEFAULT_STRIPE_API_BASE)
            .with_stripe_version(DEFAULT_STRIPE_API_VERSION);
        let provider = stripe_provider(config).expect("valid Stripe provider config");

        assert_eq!(provider.id().as_str(), "stripe");
        let debug = format!("{provider:?}");
        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains("sk_test_wiring_canary"));
        assert!(!debug.contains("whsec_wiring_canary"));
    }
}
