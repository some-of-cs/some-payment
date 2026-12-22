//! ISO-4217 integer minor-unit money conformance vectors.

use some_payment_core::{CreatePaymentRequest, MinorUnitScale, Money, PaymentProvider};

/// Single ISO-4217 minor-unit test vector exercised against a provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoneyVector {
    /// Uppercase 3-letter ISO-4217 currency code.
    pub currency: &'static str,
    /// Expected decimal minor-unit scale.
    pub expected_scale: MinorUnitScale,
    /// Strictly positive integer minor-unit test amount.
    pub amount: u64,
    /// Short description of the currency scale rule being tested.
    pub label: &'static str,
}

/// Returns the standard 7-currency minor-unit conformance vector suite.
#[must_use]
pub fn standard_money_vectors() -> Vec<MoneyVector> {
    vec![
        MoneyVector {
            currency: "USD",
            expected_scale: MinorUnitScale::Two,
            amount: 1_050,
            label: "US dollar two-decimal",
        },
        MoneyVector {
            currency: "SAR",
            expected_scale: MinorUnitScale::Two,
            amount: 15_000,
            label: "Saudi riyal halalas",
        },
        MoneyVector {
            currency: "EGP",
            expected_scale: MinorUnitScale::Two,
            amount: 25_000,
            label: "Egyptian pound piastres",
        },
        MoneyVector {
            currency: "JPY",
            expected_scale: MinorUnitScale::Zero,
            amount: 500,
            label: "Japanese yen zero-decimal",
        },
        MoneyVector {
            currency: "KWD",
            expected_scale: MinorUnitScale::Three,
            amount: 1_250,
            label: "Kuwaiti dinar fils",
        },
        MoneyVector {
            currency: "ISK",
            expected_scale: MinorUnitScale::Zero,
            amount: 1_000,
            label: "Icelandic krona zero-decimal",
        },
        MoneyVector {
            currency: "UGX",
            expected_scale: MinorUnitScale::Zero,
            amount: 5_000,
            label: "Ugandan shilling zero-decimal",
        },
    ]
}

fn check_currency_invariants(vector: &MoneyVector) -> Result<Money, String> {
    let lower = vector.currency.to_ascii_lowercase();
    let money = Money::new(vector.amount, &lower)
        .map_err(|err| format!("{}: failed to build Money: {err}", vector.currency))?;
    if money.amount() != vector.amount {
        return Err(format!("{}: amount mismatch", vector.currency));
    }
    if money.currency().as_str() != vector.currency {
        return Err(format!("{}: uppercase invariant failed", vector.currency));
    }
    if money.currency().to_lowercase() != lower {
        return Err(format!("{}: lowercase invariant failed", vector.currency));
    }
    if money.currency().scale() != vector.expected_scale {
        return Err(format!("{}: unexpected MinorUnitScale", vector.currency));
    }
    Ok(money)
}

/// Runs all [`standard_money_vectors`] through `provider.create_payment`.
///
/// # Errors
///
/// Returns a diagnostic `Err(String)` on any scale, casing, or minor-unit
/// round-trip mismatch.
pub async fn run_money_vectors(provider: &dyn PaymentProvider) -> Result<usize, String> {
    let mut passed = 0_usize;
    for vector in &standard_money_vectors() {
        let money = check_currency_invariants(vector)?;
        let order_id = format!("money_vec_{}", vector.currency.to_ascii_lowercase());
        let req = CreatePaymentRequest::new(money, order_id);
        let result = provider
            .create_payment(&req)
            .await
            .map_err(|err| format!("{}: create_payment failed: {err}", vector.currency))?;
        if result.money.amount() != vector.amount {
            return Err(format!("{}: altered minor-unit amount", vector.currency));
        }
        if result.money.currency().as_str() != vector.currency {
            return Err(format!("{}: altered currency code", vector.currency));
        }
        passed += 1;
    }
    Ok(passed)
}

#[cfg(test)]
mod tests {
    use some_payment_core::{PaymentCapabilities, ProviderId};

    use super::*;
    use crate::mock_transport::MockPaymentProvider;

    #[test]
    fn standard_vectors_cover_required_currencies() {
        let codes: Vec<&str> = standard_money_vectors()
            .into_iter()
            .map(|v| v.currency)
            .collect();
        assert_eq!(codes, vec!["USD", "SAR", "EGP", "JPY", "KWD", "ISK", "UGX"]);
    }

    #[tokio::test]
    async fn run_money_vectors_passes_on_mock_provider() {
        let provider = MockPaymentProvider::new(
            ProviderId::try_new("mock").unwrap(),
            PaymentCapabilities::DIRECT_PAYMENT,
        );
        assert_eq!(run_money_vectors(&provider).await.unwrap(), 7);
    }
}
