//! The GitHub adapter is an interface to the same pipeline, not an authority.
//!
//! Duplicate deliveries are idempotent, a replayed identity with different
//! content is refused, and a proposal built against another revision is not the
//! contribution under review. No case here can accept a contribution.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use hmac::{Hmac, Mac};
use icr::{
    contribution::github::{AdapterError, ContributionEvent, Delivery, DeliveryLog, origin_for},
    contribution::github_webhook::{WebhookError, authenticate_pull_request, ingest_pull_request},
    integration::{PROPOSAL_SCHEMA_VERSION, Proposal, ProposalOrigin},
    maintenance::{DeliveryAdmission, SqliteTaskStore},
};
use sha2::Sha256;

/// A revision of `byte`.
fn revision(byte: &str) -> icr::identity::RevisionId {
    byte.repeat(40).parse().expect("valid")
}

/// A proposal based on `base`.
fn proposal(base: icr::identity::RevisionId) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/github-1".parse().expect("valid"),
        base,
        origin: ProposalOrigin::Human {
            contributor: "contributor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes: Vec::new(),
    }
}

/// An event for delivery `delivery` at head `head`.
fn event(delivery: &str, head: &str) -> ContributionEvent {
    ContributionEvent {
        repository: "example/registry".to_owned(),
        delivery: delivery.to_owned(),
        pull_request: 7,
        head: revision(head),
        base: revision("a"),
        actor: "contributor".to_owned(),
        proposal: proposal(revision("a")),
    }
}

#[test]
fn a_duplicate_delivery_is_idempotent() {
    let mut log = DeliveryLog::new();
    let event = event("delivery-1", "b");
    assert_eq!(log.admit(&event), Ok(Delivery::Admitted));
    assert_eq!(log.admit(&event), Ok(Delivery::Duplicate));
}

#[test]
fn a_replayed_identity_with_other_content_is_conflicting() {
    let mut log = DeliveryLog::new();
    assert_eq!(log.admit(&event("delivery-1", "b")), Ok(Delivery::Admitted));
    assert_eq!(
        log.admit(&event("delivery-1", "c")),
        Ok(Delivery::Conflicting {
            admitted: revision("b")
        })
    );
}

#[test]
fn a_proposal_for_another_base_is_not_this_contribution() {
    let mut log = DeliveryLog::new();
    let mut event = event("delivery-1", "b");
    event.proposal = proposal(revision("d"));
    assert!(matches!(
        log.admit(&event),
        Err(AdapterError::BaseMismatch { .. })
    ));
}

#[test]
fn attribution_differs_but_the_proposal_kind_does_not() {
    let event = event("delivery-1", "b");
    let human = origin_for(&event, false);
    let automated = origin_for(&event, true);
    assert!(matches!(human, ProposalOrigin::Human { .. }));
    assert!(matches!(automated, ProposalOrigin::Research { .. }));
}

fn webhook() -> Vec<u8> {
    br#"{"action":"opened","number":7,"repository":{"full_name":"example/registry"},"pull_request":{"head":{"sha":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},"base":{"sha":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"user":{"login":"contributor"}}}"#.to_vec()
}

fn signature(body: &[u8], secret: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("key");
    mac.update(body);
    format!("sha256={:x}", mac.finalize().into_bytes())
}

#[test]
fn webhook_requires_valid_signature_and_allowlisted_repository() {
    let body = webhook();
    let signature = signature(&body, b"secret");
    let allowed = vec!["example/registry".to_owned()];
    let event = authenticate_pull_request(
        &body,
        "pull_request",
        &signature,
        "delivery-1",
        b"secret",
        &allowed,
    )
    .expect("authenticated event");
    assert_eq!(event.number, 7);
    assert_eq!(event.actor, "contributor");
    assert_eq!(
        authenticate_pull_request(
            &body,
            "pull_request",
            &signature,
            "delivery-1",
            b"wrong",
            &allowed
        ),
        Err(WebhookError::Signature)
    );
    assert_eq!(
        authenticate_pull_request(
            &body,
            "pull_request",
            &signature,
            "delivery-1",
            b"secret",
            &["other/repo".to_owned()]
        ),
        Err(WebhookError::Repository)
    );
    assert_eq!(
        authenticate_pull_request(
            &body,
            "issues",
            &signature,
            "delivery-1",
            b"secret",
            &allowed
        ),
        Err(WebhookError::Payload)
    );
}

#[test]
fn sqlite_delivery_and_task_admission_are_atomic_and_durable() {
    let body = webhook();
    let allowed = vec!["example/registry".to_owned()];
    let path =
        std::env::temp_dir().join(format!("icr-github-delivery-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let store = SqliteTaskStore::open(&path).expect("store opens");
    let sig = signature(&body, b"secret");
    let (event, admitted) = ingest_pull_request(
        &store,
        &body,
        "pull_request",
        &sig,
        "durable-1",
        b"secret",
        &allowed,
    )
    .expect("webhook admitted");
    assert_eq!(admitted, DeliveryAdmission::Admitted);
    let task_id = format!("github/{}/{}", event.repository, event.delivery);
    drop(store);
    assert_eq!(
        ingest_pull_request(
            &SqliteTaskStore::open(&path).expect("store reopens"),
            &body,
            "pull_request",
            &sig,
            "durable-1",
            b"secret",
            &allowed,
        )
        .expect("replayed")
        .1,
        DeliveryAdmission::Duplicate
    );
    assert!(
        SqliteTaskStore::open(&path)
            .expect("query store")
            .get(&task_id)
            .expect("task")
            .is_some()
    );
    let _ = std::fs::remove_file(path);
}
