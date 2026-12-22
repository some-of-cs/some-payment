//! Ergonomic prelude re-exporting core SPI primitives, orchestrator builders,
//! routing policies, webhook ingestion types, and any enabled gateway adapters.
//!
//! # Examples
//!
//! ```
//! use some_payment::prelude::*;
//!
//! let amount = Money::new(10_000, "SAR").expect("valid SAR amount");
//! let provider_id = ProviderId::try_new("moyasar").expect("valid provider slug");
//! let request = CreatePaymentRequest::new(amount, "ORD-PRELUDE-1")
//!     .with_provider_id(provider_id);
//!
//! assert_eq!(request.money.amount(), 10_000);
//! assert_eq!(request.money.currency().as_str(), "SAR");
//! ```

#![forbid(unsafe_code)]

pub use some_payment_core::{
    CaptureMode, CaptureRequest, CheckoutSessionRequest, CreatePaymentRequest, CurrencyCode,
    ErrorKind, HttpMethod, IdempotencyEntry, IdempotencyStore, MinorUnitScale, Money, NextAction,
    NormalizedWebhookEvent, PaymentCapabilities, PaymentError, PaymentProvider, PaymentResult,
    PaymentStatus, ProviderId, ProviderReference, ProviderReferenceBuilder, RawWebhookRequest,
    RefundRequest, RefundResult, RefundStatus, ReserveOutcome, SplitInstruction,
    VerificationChallenge, VoidRequest,
};

pub use crate::builder::PaymentOrchestratorBuilder;
pub use crate::hooks::{HookChain, HookContext, HookDecision, LifecycleHook, PaymentOperation};
pub use crate::idempotency::{
    DEFAULT_LOCK_TTL_SECS, DEFAULT_MAX_CAPACITY, IdempotencyBoundary, IdempotencyScope,
    InMemoryIdempotencyStore, MutationContext,
};
pub use crate::orchestrator::{PaymentHub, PaymentOrchestrator, RouteResolver};
pub use crate::registry::ProviderRegistry;
#[cfg(feature = "country-router")]
pub use crate::routing::country_router::{
    CountryRoutingPolicy, CountryRoutingPolicyBuilder, RegionalCurrencyRouter,
};
pub use crate::routing::policy::{
    DefaultOnlyPolicy, RoutingContext, RoutingPolicy, resolve_provider,
};
pub use crate::webhooks::{
    DEFAULT_DEDUP_CAPACITY, DEFAULT_DEDUP_TTL_SECS, DEFAULT_MAX_WEBHOOK_BYTES, InMemoryDedupStore,
    MAX_WEBHOOK_BYTES, ValidatedRawWebhook, WebhookDeduplicationStore, WebhookDispatcher,
    WebhookOutcome, WebhookProviderLookup,
};

#[cfg(feature = "stripe")]
pub use crate::providers::stripe::{
    DEFAULT_STRIPE_API_BASE, DEFAULT_STRIPE_API_VERSION, StripeProvider, StripeProviderConfig,
    stripe_provider,
};

#[cfg(feature = "moyasar")]
pub use crate::providers::moyasar::{MoyasarProvider, MoyasarProviderConfig, moyasar_provider};

#[cfg(feature = "paymob")]
pub use crate::providers::paymob::{
    IntegrationRoutingConfig, PaymobCredentials, PaymobProvider, PaymobProviderConfig,
    PaymobRegion, paymob_provider,
};
