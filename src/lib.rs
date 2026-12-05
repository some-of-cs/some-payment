//! Provider-agnostic payment orchestrator, thread-safe provider registry,
//! composable lifecycle hooks, deterministic routing engine, distributed
//! idempotency boundary, and unified webhook pipeline for the `some-payment`
//! ecosystem.
//!
//! This crate depends strictly on [`some_payment_core`] and contains zero
//! references to concrete payment gateway implementations.

#![deny(unsafe_code)]
#![warn(missing_docs)]

pub use some_payment_core;

pub mod builder;
pub mod hooks;
pub mod idempotency;
pub mod orchestrator;
pub mod registry;
pub mod routing;
pub mod webhooks;
