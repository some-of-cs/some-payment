//! End-to-end conformance suite runner and structured gate report.

use crate::capability_matrix::run_capability_matrix;
use crate::idempotency_suite::run_idempotency_suite;
use crate::mock_transport::{CountingMockServer, MockPaymentProvider};
use crate::money_vectors::run_money_vectors;
use crate::redaction_audit::audit_secret_redaction;
use crate::status_fixtures::run_status_fixtures;
use crate::webhook_fixtures::run_webhook_fixtures;

/// Outcome of a single conformance gate executed by [`ProviderConformanceSuite`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateOutcome {
    /// Static gate identifier.
    pub gate: &'static str,
    /// Whether the gate passed all assertions.
    pub passed: bool,
    /// Concise human-readable pass count or failure diagnostic.
    pub detail: String,
}

impl GateOutcome {
    fn from_result(gate: &'static str, result: Result<usize, String>) -> Self {
        match result {
            Ok(checks) => Self {
                gate,
                passed: true,
                detail: format!("{checks} checks passed"),
            },
            Err(err) => Self {
                gate,
                passed: false,
                detail: err,
            },
        }
    }
}

/// Aggregated report across all gates executed by [`ProviderConformanceSuite`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConformanceReport {
    /// Ordered outcomes for each conformance gate.
    pub gates: Vec<GateOutcome>,
}

impl ConformanceReport {
    /// Returns `true` if every gate in this report passed.
    #[must_use]
    pub fn all_passed(&self) -> bool {
        !self.gates.is_empty() && self.gates.iter().all(|g| g.passed)
    }

    /// Returns the number of gates that passed.
    #[must_use]
    pub fn passed_count(&self) -> usize {
        self.gates.iter().filter(|g| g.passed).count()
    }

    /// Returns the total number of gates executed.
    #[must_use]
    pub fn total_count(&self) -> usize {
        self.gates.len()
    }
}

/// Offline runner executing all 6 conformance suites in a deterministic order.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProviderConformanceSuite;

impl ProviderConformanceSuite {
    /// Runs money vectors, status fixtures, capability matrix, webhook
    /// fixtures, secret redaction audit, and idempotency invariants.
    pub async fn run(
        provider: &MockPaymentProvider,
        server: &CountingMockServer,
    ) -> ConformanceReport {
        let gates = vec![
            GateOutcome::from_result("money_vectors", run_money_vectors(provider).await),
            GateOutcome::from_result("status_fixtures", run_status_fixtures(provider).await),
            GateOutcome::from_result(
                "capability_matrix",
                run_capability_matrix(provider, server).await,
            ),
            GateOutcome::from_result("webhook_fixtures", run_webhook_fixtures(provider).await),
            GateOutcome::from_result("redaction_audit", audit_secret_redaction(provider).await),
            GateOutcome::from_result("idempotency_suite", run_idempotency_suite().await),
        ];
        ConformanceReport { gates }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use some_payment_core::{PaymentCapabilities, ProviderId};

    use super::*;

    #[tokio::test]
    async fn full_conformance_suite_passes_end_to_end() {
        let server = Arc::new(CountingMockServer::new());
        let provider = MockPaymentProvider::new(
            ProviderId::try_new("mock").unwrap(),
            PaymentCapabilities::DIRECT_PAYMENT,
        )
        .with_server(Arc::clone(&server));

        let report = ProviderConformanceSuite::run(&provider, &server).await;
        assert_eq!(report.total_count(), 6);
        assert_eq!(report.passed_count(), 6);
        assert!(report.all_passed(), "report failed: {report:?}");
    }
}
