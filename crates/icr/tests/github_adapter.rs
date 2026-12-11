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

use icr::{
    contribution::github::{AdapterError, ContributionEvent, Delivery, DeliveryLog, origin_for},
    integration::{PROPOSAL_SCHEMA_VERSION, Proposal, ProposalOrigin},
};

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
