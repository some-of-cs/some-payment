//! Unified, provider-agnostic payment orchestration for Rust.
//!
//! `some-payment` sits on top of [`some_payment_core`] and coordinates payment
//! creation, checkout, capture, void, refund, and webhook verification across
//! pluggable providers without introducing circular dependencies or closed
//! provider enums.
//!
//! ## Architecture Overview
//!
//! The orchestration layer is organized around five core runtime modules:
//!
//! 1. **[`orchestrator`]** — Executes the uniform five-step pipeline (resolve
//!    target provider, enforce capability/money guards, run `before` hooks,
//!    invoke the provider inside an idempotency boundary, and run `after` /
//!    `on_error` hooks).
//! 2. **[`registry`]** — Thread-safe `ProviderId -> Arc<dyn PaymentProvider>`
//!    registry supporting runtime registration, default fallback selection,
//!    and capability lookup.
//! 3. **[`routing`]** — Deterministic routing policies selecting a target
//!    provider from request context (e.g., country/currency rules) while
//!    keeping explicit per-call overrides highest priority.
//! 4. **[`hooks`]** — Composable `before`, `after`, and `on_error` lifecycle
//!    hooks for audit logging, telemetry, fraud checks, and post-charge
//!    notifications.
//! 5. **[`idempotency`] & [`webhooks`]** — Distributed mutation idempotency
//!    boundaries (for providers without native capture/void/refund idempotency)
//!    and raw-body webhook signature verification with deduplication.
//!
//! Supporting modules re-export the fluent [`builder`], ergonomic [`prelude`],
//! and feature-gated built-in [`providers`] adapters.
//!
//! ## Feature Flags
//!
//! `default = ["country-router", "composable-pipelines"]`
//!
//! | Feature | Default | Description |
//! | :--- | :--- | :--- |
//! | `default` | — | Enables `country-router` and `composable-pipelines`. |
//! | `country-router` | Yes | Enables `CountryRoutingPolicy` and country/currency routing helpers. |
//! | `composable-pipelines` | Yes | Enables `PaymentPipeline` and composable hook helpers. |
//! | `stripe` | No | Enables the optional `providers::stripe` adapter (`dep:some-stripe`). |
//! | `moyasar` | No | Enables the optional `providers::moyasar` adapter (`dep:some-moyasar`). |
//! | `paymob` | No | Enables the optional `providers::paymob` adapter (`dep:some-paymob`). |
//! | `all-providers` | No | Convenience meta-feature enabling `stripe`, `moyasar`, and `paymob`. |
//!
//! ## Quick Start (Feature-Independent)
//!
//! ```rust
//! use some_payment::prelude::*;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let provider_id = ProviderId::try_new("mock")?;
//! let amount = Money::new(5000, "USD")?;
//! let request = CreatePaymentRequest::new(amount, "ORD-1001");
//! request.validate()?;
//!
//! // Build an orchestrator once you register one or more `PaymentProvider` implementations:
//! let _builder = PaymentOrchestrator::builder().default_provider(provider_id);
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub use some_payment_core;

pub mod builder;
pub mod hooks;
pub mod idempotency;
pub mod orchestrator;
pub mod prelude;
pub mod providers;
pub mod registry;
pub mod routing;
pub mod webhooks;
