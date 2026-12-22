//! Actix-web webhook ingestion example enforcing raw-byte body limits
//! (`MAX_WEBHOOK_BYTES`), constant-time signature verification via
//! `WebhookDispatcher`, fail-closed duplicate-header rejection, and generic
//! `401` rejections without secret leakage.
//!
//! Run with:
//! `WEBHOOK_SIGNING_SECRET=<secret> cargo run --example actix_webhooks`

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use actix_web::http::header::HeaderMap;
use actix_web::{App, HttpResponse, HttpServer, post, web};
use async_trait::async_trait;
use serde_json::json;
use some_payment::prelude::*;

type AppDispatcher =
    WebhookDispatcher<BTreeMap<ProviderId, Arc<dyn PaymentProvider>>, InMemoryDedupStore>;

const SIGNATURE_HEADER: &str = "x-webhook-signature";

/// Constant-time byte-slice equality check using length-XOR folding (no early return).
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut diff = left.len() ^ right.len();
    let max_len = left.len().max(right.len());
    for idx in 0..max_len {
        let a = left.get(idx).copied().unwrap_or(0);
        let b = right.get(idx).copied().unwrap_or(0);
        diff |= usize::from(a ^ b);
    }
    diff == 0
}

struct MockWebhookProvider {
    id: ProviderId,
    expected_signature: String,
}

impl fmt::Debug for MockWebhookProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MockWebhookProvider")
            .field("id", &self.id)
            .field("expected_signature", &"[REDACTED]")
            .finish()
    }
}

impl MockWebhookProvider {
    fn new(slug: &str, expected_signature: &str) -> Result<Self, PaymentError> {
        Ok(Self {
            id: ProviderId::try_new(slug)?,
            expected_signature: expected_signature.to_owned(),
        })
    }

    fn verify_signature(&self, raw: &RawWebhookRequest) -> Result<(), PaymentError> {
        let Some(provided) = raw.header(SIGNATURE_HEADER) else {
            return Err(PaymentError::WebhookVerificationFailed {
                provider: self.id.clone(),
                reason: "missing webhook signature".to_owned(),
            });
        };
        if !constant_time_eq(provided.as_bytes(), self.expected_signature.as_bytes()) {
            return Err(PaymentError::WebhookVerificationFailed {
                provider: self.id.clone(),
                reason: "invalid webhook signature".to_owned(),
            });
        }
        Ok(())
    }
}

#[async_trait]
impl PaymentProvider for MockWebhookProvider {
    fn id(&self) -> &ProviderId {
        &self.id
    }

    fn capabilities(&self) -> PaymentCapabilities {
        PaymentCapabilities::empty()
    }

    async fn create_payment(
        &self,
        _req: &CreatePaymentRequest,
    ) -> Result<PaymentResult, PaymentError> {
        Err(PaymentError::unsupported(&self.id, "create_payment"))
    }

    async fn get_payment(
        &self,
        _reference: &ProviderReference,
    ) -> Result<PaymentResult, PaymentError> {
        Err(PaymentError::unsupported(&self.id, "get_payment"))
    }

    async fn parse_and_verify_webhook(
        &self,
        raw: &RawWebhookRequest,
    ) -> Result<NormalizedWebhookEvent, PaymentError> {
        self.verify_signature(raw)?;
        let payload: serde_json::Value = serde_json::from_slice(&raw.raw_body).map_err(|_| {
            PaymentError::WebhookVerificationFailed {
                provider: self.id.clone(),
                reason: "invalid JSON payload".to_owned(),
            }
        })?;
        let event_id = payload
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("evt_unknown")
            .to_owned();
        Ok(NormalizedWebhookEvent {
            provider_id: self.id.clone(),
            event_id: event_id.clone(),
            event_type: "payment.succeeded".to_owned(),
            livemode: false,
            requires_hydration: false,
            reference: None,
            status: Some(PaymentStatus::Paid),
            money: None,
            verification_challenge: None,
            raw_redacted: json!({ "id": event_id }),
        })
    }
}

/// Normalizes HTTP header names to ASCII lowercase and fails closed on any
/// duplicate header name.
fn collect_headers(header_map: &HeaderMap) -> Option<BTreeMap<String, String>> {
    let mut headers = BTreeMap::new();
    for (name, value) in header_map {
        let Ok(text) = value.to_str() else {
            continue;
        };
        let lower = name.as_str().to_ascii_lowercase();
        if headers.insert(lower, text.to_owned()).is_some() {
            return None;
        }
    }
    Some(headers)
}

fn unauthorized_response() -> HttpResponse {
    HttpResponse::Unauthorized().json(json!({ "error": "unauthorized" }))
}

fn build_dispatcher(expected_signature: &str) -> Result<AppDispatcher, PaymentError> {
    let mut providers: BTreeMap<ProviderId, Arc<dyn PaymentProvider>> = BTreeMap::new();
    let provider_id = ProviderId::try_new("mock")?;
    let provider: Arc<dyn PaymentProvider> =
        Arc::new(MockWebhookProvider::new("mock", expected_signature)?);
    providers.insert(provider_id, provider);
    Ok(WebhookDispatcher::new(providers, InMemoryDedupStore::new()))
}

fn outcome_response(outcome: WebhookOutcome) -> HttpResponse {
    let label = match outcome {
        WebhookOutcome::Processed(_) => "processed",
        WebhookOutcome::Duplicate { .. } => "duplicate",
        WebhookOutcome::VerificationHandshake(_) => "handshake",
    };
    HttpResponse::Ok().json(json!({ "status": label }))
}

#[post("/webhooks/payments/{provider}")]
async fn ingest_webhook(
    provider: web::Path<String>,
    body: web::Bytes,
    req: actix_web::HttpRequest,
    dispatcher: web::Data<Arc<AppDispatcher>>,
) -> HttpResponse {
    let Some(headers) = collect_headers(req.headers()) else {
        return unauthorized_response();
    };
    let raw = RawWebhookRequest::new(HttpMethod::Post, body.to_vec(), headers, BTreeMap::new());
    match dispatcher.handle_webhook(provider.as_str(), &raw).await {
        Ok(outcome) => outcome_response(outcome),
        Err(_) => unauthorized_response(),
    }
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let signing_secret = std::env::var("WEBHOOK_SIGNING_SECRET").map_err(|err| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("WEBHOOK_SIGNING_SECRET env var must be set: {err}"),
        )
    })?;
    let dispatcher = Arc::new(build_dispatcher(&signing_secret).map_err(std::io::Error::other)?);
    HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(Arc::clone(&dispatcher)))
            .app_data(web::PayloadConfig::new(MAX_WEBHOOK_BYTES))
            .service(ingest_webhook)
    })
    .bind(("127.0.0.1", 8081))?
    .run()
    .await
}

#[cfg(test)]
mod tests {
    use actix_web::http::StatusCode;
    use actix_web::test;

    use super::*;

    fn test_dispatcher() -> Arc<AppDispatcher> {
        Arc::new(build_dispatcher("sig_valid_token").expect("dispatcher initializes"))
    }

    #[actix_web::test]
    async fn valid_signature_returns_200_and_tampered_returns_401() {
        let dispatcher = test_dispatcher();
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(dispatcher))
                .app_data(web::PayloadConfig::new(MAX_WEBHOOK_BYTES))
                .service(ingest_webhook),
        )
        .await;

        let valid_req = test::TestRequest::post()
            .uri("/webhooks/payments/mock")
            .insert_header((SIGNATURE_HEADER, "sig_valid_token"))
            .set_payload(r#"{"id":"evt_actix_1"}"#)
            .to_request();
        let valid_resp = test::call_service(&app, valid_req).await;
        assert_eq!(valid_resp.status(), StatusCode::OK);

        let tampered_req = test::TestRequest::post()
            .uri("/webhooks/payments/mock")
            .insert_header((SIGNATURE_HEADER, "sig_tampered"))
            .set_payload(r#"{"id":"evt_actix_2"}"#)
            .to_request();
        let tampered_resp = test::call_service(&app, tampered_req).await;
        assert_eq!(tampered_resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[actix_web::test]
    async fn duplicate_signature_header_fails_closed_with_401() {
        let dispatcher = test_dispatcher();
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(dispatcher))
                .app_data(web::PayloadConfig::new(MAX_WEBHOOK_BYTES))
                .service(ingest_webhook),
        )
        .await;

        let dup_req = test::TestRequest::post()
            .uri("/webhooks/payments/mock")
            .append_header((SIGNATURE_HEADER, "sig_valid_token"))
            .append_header((SIGNATURE_HEADER, "sig_valid_token"))
            .set_payload(r#"{"id":"evt_actix_dup"}"#)
            .to_request();
        let dup_resp = test::call_service(&app, dup_req).await;
        assert_eq!(dup_resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[::core::prelude::v1::test]
    fn debug_output_redacts_expected_signature() {
        let provider =
            MockWebhookProvider::new("mock", "super-secret-actix-token").expect("valid provider");
        let dbg = format!("{provider:?}");
        assert!(dbg.contains("[REDACTED]"));
        assert!(!dbg.contains("super-secret-actix-token"));
    }

    #[::core::prelude::v1::test]
    fn constant_time_eq_rejects_mismatched_bytes_and_lengths() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
        assert!(!constant_time_eq(b"", b"a"));
        assert!(constant_time_eq(b"", b""));
    }
}
