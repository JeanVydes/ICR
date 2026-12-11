//! The contribution lifecycle and independent review, through their public
//! boundary.
//!
//! The point of each case is the binding: an approval is for one exact
//! candidate, and an incoherent lifecycle transition is refused rather than
//! represented.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::integration::integrate_now;
use common::{dataset_dir, valid_dataset};
use icr::{
    Registry,
    contribution::{ContributionState, LifecycleError},
    identity::CandidateId,
    integration::{
        EntityRef, ExpectedState, Mutation, PROPOSAL_SCHEMA_VERSION, PropertyPointer, PropertyRef,
        Proposal, ProposalOrigin, ProposalPayload, ProposedChange,
    },
    review::{ReviewError, ReviewFinding, ReviewOutcome, ReviewReport, ReviewerIdentity},
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("contribution");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// The current revision of the fixture.
fn current() -> icr::identity::RevisionId {
    "a".repeat(40).parse().expect("valid")
}

/// A proposal renaming the provider.
fn proposal() -> Proposal {
    let registry = registry();
    let name = serde_json::to_value(
        &registry
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists")
            .name,
    )
    .expect("serializes");
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/contribution-1".parse().expect("valid"),
        base: current(),
        origin: ProposalOrigin::Human {
            contributor: "auditor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes: vec![ProposedChange {
            target: PropertyRef::new(
                EntityRef::Provider("example-cloud".parse().expect("valid")),
                PropertyPointer::parse("/name").expect("valid"),
            ),
            expected: ExpectedState::Present {
                digest: icr::canonical::canonical_digest(&name).expect("canonical"),
            },
            mutation: Mutation::Set {
                payload: ProposalPayload::new(serde_json::json!("Renamed")).expect("bounded"),
            },
        }],
    }
}

/// A review of `candidate` with `findings` and `outcome`.
fn review(
    candidate: &CandidateId,
    findings: Vec<ReviewFinding>,
    outcome: ReviewOutcome,
) -> ReviewReport {
    ReviewReport {
        candidate: candidate.clone(),
        reviewer: ReviewerIdentity {
            reviewer: "reviewer".to_owned(),
            profile: None,
        },
        findings,
        outcome,
    }
}

#[test]
fn an_approval_is_for_one_exact_candidate() {
    let integrated = integrate_now(&registry(), &proposal()).expect("integrates");
    let accepted = review(
        &integrated.identity,
        Vec::new(),
        ReviewOutcome::Accepted {
            reason: "the evidence supports the rename".to_owned(),
        },
    );
    accepted.check(&integrated.identity).expect("coherent");
    assert!(accepted.accepts(&integrated.identity));
    // The same content against another base is another candidate.
    let other = CandidateId::new(
        "b".repeat(40).parse().expect("valid"),
        integrated.identity.digest,
    );
    assert!(!accepted.accepts(&other));
}

#[test]
fn an_accepted_review_cannot_hold_blocking_findings() {
    let integrated = integrate_now(&registry(), &proposal()).expect("integrates");
    let contradictory = review(
        &integrated.identity,
        vec![ReviewFinding::EvidenceIrrelevant {
            property: "providers/example-cloud/name".to_owned(),
            reason: "the source does not name the provider".to_owned(),
        }],
        ReviewOutcome::Accepted {
            reason: "looks fine".to_owned(),
        },
    );
    assert!(matches!(
        contradictory.check(&integrated.identity),
        Err(ReviewError::BlockingFindings(_))
    ));
    assert!(!contradictory.accepts(&integrated.identity));
}

#[test]
fn an_accepted_review_cannot_hold_ambiguous_findings() {
    let integrated = integrate_now(&registry(), &proposal()).expect("integrates");
    let report = review(
        &integrated.identity,
        vec![ReviewFinding::Ambiguous {
            detail: "two observations conflict".to_owned(),
        }],
        ReviewOutcome::Accepted {
            reason: "accepted despite unresolved ambiguity".to_owned(),
        },
    );
    assert!(matches!(
        report.check(&integrated.identity),
        Err(ReviewError::BlockingFindings(_))
    ));
    assert!(!report.accepts(&integrated.identity));
}

#[test]
fn a_review_of_another_candidate_does_not_authorize_this_one() {
    let integrated = integrate_now(&registry(), &proposal()).expect("integrates");
    let elsewhere = CandidateId::new(current(), "c".repeat(64).parse().expect("valid"));
    let accepted = review(
        &elsewhere,
        Vec::new(),
        ReviewOutcome::Accepted {
            reason: "reviewed elsewhere".to_owned(),
        },
    );
    assert!(!accepted.accepts(&integrated.identity));
    assert!(accepted.check(&integrated.identity).is_err());
}

#[test]
fn integration_requires_an_approval_of_the_same_candidate() {
    let integrated = integrate_now(&registry(), &proposal()).expect("integrates");
    let approved = ContributionState::Approved {
        proposal: "example/contribution-1".parse().expect("valid"),
        candidate: integrated.identity.clone(),
        review: Box::new(review(
            &integrated.identity,
            Vec::new(),
            ReviewOutcome::Accepted {
                reason: "verified".to_owned(),
            },
        )),
    };
    let revision: icr::identity::RevisionId = "d".repeat(40).parse().expect("valid");
    let integrated_state = approved
        .clone()
        .integrate(&integrated.identity, revision.clone())
        .expect("integrates");
    assert!(matches!(
        integrated_state,
        ContributionState::Integrated { .. }
    ));
    // A different candidate cannot consume that approval.
    let other = CandidateId::new(current(), "e".repeat(64).parse().expect("valid"));
    assert!(matches!(
        approved.integrate(&other, revision),
        Err(LifecycleError::NotApproved)
    ));
}

#[test]
fn publication_requires_an_integration_of_the_same_revision() {
    let revision: icr::identity::RevisionId = "d".repeat(40).parse().expect("valid");
    let integrated = ContributionState::Integrated {
        proposal: "example/contribution-1".parse().expect("valid"),
        candidate: CandidateId::new(current(), "f".repeat(64).parse().expect("valid")),
        revision: revision.clone(),
    };
    assert!(matches!(
        integrated
            .clone()
            .publish(&revision, "generation-1".to_owned()),
        Ok(ContributionState::Published { .. })
    ));
    let elsewhere: icr::identity::RevisionId = "e".repeat(40).parse().expect("valid");
    assert!(matches!(
        integrated.publish(&elsewhere, "generation-1".to_owned()),
        Err(LifecycleError::NotIntegrated)
    ));
}

#[test]
fn a_reviewed_outcome_is_terminal_but_an_approval_is_not() {
    let candidate = CandidateId::new(current(), "f".repeat(64).parse().expect("valid"));
    let rejected = ContributionState::Rejected {
        proposal: "example/contribution-1".parse().expect("valid"),
        reason: "unsupported".to_owned(),
    };
    assert!(rejected.is_terminal());
    let under_review = ContributionState::UnderReview {
        proposal: "example/contribution-1".parse().expect("valid"),
        candidate,
    };
    assert!(!under_review.is_terminal());
}
