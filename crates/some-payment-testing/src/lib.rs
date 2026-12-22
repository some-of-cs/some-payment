//! Offline conformance testing harness, counting mock transport, and fixture
//! suites for [`some_payment_core::PaymentProvider`] implementations.
//!
//! Every test gate executes deterministically with zero live network or DNS
//! traffic and asserts fail-closed capability checks, integer minor-unit money
//! invariants, decline status normalization, webhook signature verification,
//! idempotency behavior, and secret redaction.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod capability_matrix;
pub mod idempotency_suite;
pub mod mock_transport;
pub mod money_vectors;
pub mod redaction_audit;
pub mod runner;
pub mod status_fixtures;
pub mod webhook_fixtures;

pub use capability_matrix::run_capability_matrix;
pub use idempotency_suite::run_idempotency_suite;
pub use mock_transport::{CountingMockServer, MockPaymentProvider};
pub use money_vectors::run_money_vectors;
pub use redaction_audit::audit_secret_redaction;
pub use runner::{ConformanceReport, GateOutcome, ProviderConformanceSuite};
pub use status_fixtures::run_status_fixtures;
pub use webhook_fixtures::run_webhook_fixtures;
