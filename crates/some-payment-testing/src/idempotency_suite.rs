//! Offline conformance suite verifying [`IdempotencyBoundary`] invariants.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use some_payment::idempotency::{IdempotencyBoundary, InMemoryIdempotencyStore, MutationContext};
use some_payment_core::{
    IdempotencyEntry, IdempotencyStore, PaymentCapabilities, PaymentError, ProviderId,
    ReserveOutcome,
};

const TEST_SCOPE: &str = "tenant-test:mock:refund";
const TEST_TTL_SECS: u64 = 300;

async fn check_cached_replay() -> Result<(), String> {
    let store = Arc::new(InMemoryIdempotencyStore::new());
    let boundary = IdempotencyBoundary::new(store, TEST_TTL_SECS).map_err(|e| e.to_string())?;
    let ctx = MutationContext::new(TEST_SCOPE, "key_replay_1", PaymentCapabilities::REFUND);
    let calls = Arc::new(AtomicUsize::new(0));

    let first_calls = Arc::clone(&calls);
    let first: String = boundary
        .execute_idempotent_mutation(&ctx, || async move {
            first_calls.fetch_add(1, Ordering::SeqCst);
            Ok("re_123".to_owned())
        })
        .await
        .map_err(|err| format!("cached_replay first call failed: {err}"))?;

    let second_calls = Arc::clone(&calls);
    let second: String = boundary
        .execute_idempotent_mutation(&ctx, || async move {
            second_calls.fetch_add(1, Ordering::SeqCst);
            Ok("re_999".to_owned())
        })
        .await
        .map_err(|err| format!("cached_replay second call failed: {err}"))?;

    if first != "re_123" {
        return Err(format!("cached_replay first value mismatch: {first}"));
    }
    if second != "re_123" {
        return Err(format!("cached_replay second value mismatch: {second}"));
    }
    if calls.load(Ordering::SeqCst) != 1 {
        return Err("cached_replay executed mutation more than once".to_owned());
    }
    Ok(())
}

async fn check_concurrent_conflict() -> Result<(), String> {
    let store = Arc::new(InMemoryIdempotencyStore::new());
    let entry = IdempotencyEntry::new(TEST_SCOPE, "key_conflict_1", TEST_TTL_SECS);
    let reserved = store.reserve(&entry).await.map_err(|e| e.to_string())?;
    if reserved != ReserveOutcome::Acquired {
        return Err("concurrent_conflict setup failed to acquire lock".to_owned());
    }

    let boundary = IdempotencyBoundary::new(store, TEST_TTL_SECS).map_err(|e| e.to_string())?;
    let ctx = MutationContext::new(TEST_SCOPE, "key_conflict_1", PaymentCapabilities::REFUND);
    let outcome = boundary
        .execute_idempotent_mutation(&ctx, || async { Ok::<_, PaymentError>("never".to_owned()) })
        .await;
    if !matches!(outcome, Err(PaymentError::IdempotencyConflict { .. })) {
        return Err("concurrent_conflict expected IdempotencyConflict".to_owned());
    }
    Ok(())
}

async fn check_indeterminate_lock_retention() -> Result<(), String> {
    let store = Arc::new(InMemoryIdempotencyStore::new());
    let boundary = IdempotencyBoundary::new(
        Arc::clone(&store) as Arc<dyn IdempotencyStore>,
        TEST_TTL_SECS,
    )
    .map_err(|e| e.to_string())?;
    let ctx = MutationContext::new(TEST_SCOPE, "key_timeout_1", PaymentCapabilities::REFUND);
    let provider = ProviderId::try_new("mock").map_err(|e| e.to_string())?;

    let err = boundary
        .execute_idempotent_mutation::<String, _, _>(&ctx, || async {
            Err(PaymentError::ProviderUnavailable {
                provider,
                http_status: Some(504),
                indeterminate: true,
                message: "gateway timeout".to_owned(),
            })
        })
        .await;
    if err.is_ok() {
        return Err("indeterminate_timeout expected error".to_owned());
    }
    let entry = IdempotencyEntry::new(TEST_SCOPE, "key_timeout_1", TEST_TTL_SECS);
    let follow_up = store.reserve(&entry).await.map_err(|e| e.to_string())?;
    if follow_up != ReserveOutcome::InProgress {
        return Err(format!(
            "expected InProgress lock retention, got {follow_up:?}"
        ));
    }
    Ok(())
}

/// Runs all 3 offline idempotency boundary invariants: cached replay,
/// concurrent conflict, and indeterminate timeout lock retention.
///
/// # Errors
///
/// Returns `Err(String)` if any invariant check fails.
pub async fn run_idempotency_suite() -> Result<usize, String> {
    check_cached_replay().await?;
    check_concurrent_conflict().await?;
    check_indeterminate_lock_retention().await?;
    Ok(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn run_idempotency_suite_passes_all_three_invariants() {
        assert_eq!(run_idempotency_suite().await.unwrap(), 3);
    }
}
