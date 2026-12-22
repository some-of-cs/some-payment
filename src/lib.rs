//! Provider-agnostic payment orchestrator, thread-safe provider registry,
//! composable lifecycle hooks, deterministic routing engine, distributed
//! idempotency boundary, and unified webhook pipeline for the `some-payment`
//! ecosystem.
//!
//! By default, this crate depends strictly on [`some_payment_core`] and
//! contains zero concrete payment gateway dependencies. Opt-in gateway
//! adapter re-exports are available under [`providers`] when enabling the
//! `stripe`, `moyasar`, `paymob`, or `all-providers` Cargo features.

#![deny(unsafe_code)]
#![warn(missing_docs)]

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
