//! Feature-gated Moyasar adapter re-exports (`feature = "moyasar"`).
//!
//! Re-exports [`MoyasarProvider`] and [`MoyasarProviderConfig`] from
//! `some-moyasar`'s `some-payment-adapter` module, alongside a convenience
//! constructor [`moyasar_provider`].

#![forbid(unsafe_code)]

pub use some_moyasar::adapter::moyasar_provider::{MoyasarProvider, MoyasarProviderConfig};
use some_payment_core::PaymentError;

/// Validates `config` and constructs a [`MoyasarProvider`].
///
/// # Errors
///
/// Returns [`PaymentError::ConfigurationError`] if the configured API key fails
/// prefix validation or required provider invariants are not met.
///
/// # Examples
///
/// ```
/// use some_payment::providers::moyasar::{MoyasarProviderConfig, moyasar_provider};
/// use some_payment_core::PaymentProvider;
///
/// let config = MoyasarProviderConfig::new("sk_test_example123")
///     .expect("valid Moyasar test key prefix")
///     .with_webhook_secret("wh_secret_example");
///
/// let provider = moyasar_provider(config).expect("valid Moyasar configuration");
/// assert_eq!(provider.id().as_str(), "moyasar");
/// assert!(!provider.livemode());
///
/// let debug = format!("{provider:?}");
/// assert!(debug.contains("[REDACTED]"));
/// assert!(!debug.contains("sk_test_example123"));
/// assert!(!debug.contains("wh_secret_example"));
/// ```
pub fn moyasar_provider(config: MoyasarProviderConfig) -> Result<MoyasarProvider, PaymentError> {
    MoyasarProvider::new(config)
}

#[cfg(test)]
mod tests {
    use some_payment_core::PaymentProvider;

    use super::{MoyasarProviderConfig, moyasar_provider};

    #[test]
    fn constructs_moyasar_provider_and_redacts_secrets() {
        let config = MoyasarProviderConfig::new("sk_test_moyasar_canary")
            .expect("valid key prefix")
            .with_webhook_secret("wh_moyasar_canary");
        let provider = moyasar_provider(config).expect("valid Moyasar provider config");

        assert_eq!(provider.id().as_str(), "moyasar");
        assert!(!provider.livemode());
        let debug = format!("{provider:?}");
        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains("sk_test_moyasar_canary"));
        assert!(!debug.contains("wh_moyasar_canary"));
    }
}
