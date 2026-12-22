//! Feature-gated first-party payment gateway adapter re-exports.
//!
//! No concrete gateway crates are compiled unless explicitly enabled via
//! Cargo features:
//!
//! | Feature | Re-export module | Underlying crate |
//! | :--- | :--- | :--- |
//! | `stripe` | `providers::stripe` | `some-stripe` (`some-payment-adapter`) |
//! | `moyasar` | `providers::moyasar` | `some-moyasar` (`some-payment-adapter`) |
//! | `paymob` | `providers::paymob` | `some-paymob` (`some-payment-adapter`) |
//! | `all-providers` | all three modules | enables `stripe`, `moyasar`, and `paymob` |

#![forbid(unsafe_code)]

#[cfg(feature = "stripe")]
pub mod stripe;

#[cfg(feature = "moyasar")]
pub mod moyasar;

#[cfg(feature = "paymob")]
pub mod paymob;
