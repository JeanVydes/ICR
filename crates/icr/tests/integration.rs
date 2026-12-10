//! Proposal integration through its public boundary.
//!
//! Each case checks the effect, not the configuration: a rejected proposal
//! must leave the base unchanged, and an accepted one must produce a validated
//! candidate.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::integration::{integrate_now, integrate_replay};
use common::{dataset_dir, valid_dataset};
use icr::{
    Registry,
    canonical::canonical_digest,
    integration::{
        EntityRef, ExpectedState, IntegrationError, Mutation, PROPOSAL_SCHEMA_VERSION,
        PropertyPointer, PropertyRef, Proposal, ProposalOrigin, ProposalPayload, ProposedChange,
    },
};

/// A proposal with `changes` against the fixture.
fn proposal(changes: Vec<ProposedChange>) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/research-1".parse().expect("valid"),
        base: "a".repeat(40).parse().expect("valid"),
        origin: ProposalOrigin::Research {
            agent: "research".to_owned(),
            run: "run-1".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes,
    }
}

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("integration");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// A change that sets the provider's name.
fn rename_provider(name: &str, expected: ExpectedState) -> ProposedChange {
    ProposedChange {
        target: PropertyRef::new(
            EntityRef::Provider("example-cloud".parse().expect("valid")),
            PropertyPointer::parse("/name").expect("valid"),
        ),
        expected,
        mutation: Mutation::Set {
            payload: ProposalPayload::new(serde_json::json!(name)).expect("bounded payload"),
        },
    }
}

/// The provider's current name, as a value.
fn provider_name(registry: &Registry) -> serde_json::Value {
    let provider = registry
        .providers()
        .get(&"example-cloud".parse().expect("valid"))
        .expect("the fixture provider exists");
    serde_json::to_value(&provider.name).expect("serializes")
}

/// The expected state matching the provider's name.
fn provider_name_state(registry: &Registry) -> ExpectedState {
    ExpectedState::Present {
        digest: canonical_digest(&provider_name(registry)).expect("canonical"),
    }
}

#[test]
fn a_valid_proposal_integrates_atomically() {
    let base = registry();
    let change = rename_provider("Example Cloud Renamed", provider_name_state(&base));
    let integrated = integrate_now(&base, &proposal(vec![change])).expect("integrates");
    let provider = integrated
        .candidate
        .providers()
        .get(&"example-cloud".parse().expect("valid"))
        .expect("exists");
    assert_eq!(provider.name, "Example Cloud Renamed");
    // The base is untouched.
    assert_eq!(provider_name(&base), serde_json::json!("Example Cloud"));
}

#[test]
fn a_failure_in_the_last_change_leaves_no_partial_mutation() {
    let base = registry();
    let good = rename_provider("Applied First", provider_name_state(&base));
    // A second change to a different property whose digest does not match, so
    // the first change would have been accepted before it fails.
    let bad = ProposedChange {
        target: PropertyRef::new(
            EntityRef::Provider("example-cloud".parse().expect("valid")),
            PropertyPointer::parse("/website").expect("valid"),
        ),
        expected: ExpectedState::Present {
            digest: "b".repeat(64).parse().expect("valid digest"),
        },
        mutation: Mutation::Set {
            payload: ProposalPayload::new(serde_json::json!("https://changed.invalid"))
                .expect("bounded payload"),
        },
    };
    let error = integrate_now(&base, &proposal(vec![good, bad])).expect_err("fails");
    match error {
        IntegrationError::StalePrecondition { accepted, .. } => {
            assert_eq!(
                accepted.len(),
                1,
                "the first change would have been accepted"
            );
        }
        other => panic!("expected a stale precondition, got {other}"),
    }
    assert_eq!(provider_name(&base), serde_json::json!("Example Cloud"));
}

#[test]
fn a_stale_record_digest_is_rejected() {
    let base = registry();
    let change = rename_provider(
        "Renamed",
        ExpectedState::Present {
            digest: canonical_digest(&serde_json::json!("Old Name")).expect("canonical"),
        },
    );
    let error = integrate_now(&base, &proposal(vec![change])).expect_err("fails");
    assert!(
        matches!(error, IntegrationError::StalePrecondition { .. }),
        "{error}"
    );
}

#[test]
fn a_duplicate_target_is_rejected() {
    let base = registry();
    let state = provider_name_state(&base);
    let proposal = proposal(vec![
        rename_provider("First", state.clone()),
        rename_provider("Second", state),
    ]);
    let error = integrate_now(&base, &proposal).expect_err("fails");
    assert!(
        matches!(error, IntegrationError::OverlappingTargets { .. }),
        "{error}"
    );
}

#[test]
fn conflicting_target_modifications_are_rejected() {
    let base = registry();
    let first = proposal(vec![rename_provider("A", provider_name_state(&base))]);
    let integrated = integrate_now(&base, &first).expect("integrates");
    // The second proposal still expects the original name.
    let second = proposal(vec![rename_provider("B", provider_name_state(&base))]);
    let error = integrate_now(&integrated.candidate, &second).expect_err("fails");
    assert!(
        matches!(error, IntegrationError::StalePrecondition { .. }),
        "{error}"
    );
}

#[test]
fn independent_changes_both_integrate() {
    let base = registry();
    let rename = rename_provider("Renamed", provider_name_state(&base));
    let set_model_name = ProposedChange {
        target: PropertyRef::new(
            EntityRef::Model("example-lab/model-x".parse().expect("valid")),
            PropertyPointer::parse("/name").expect("valid"),
        ),
        expected: ExpectedState::Present {
            digest: canonical_digest(&serde_json::json!("Model X")).expect("canonical"),
        },
        mutation: Mutation::Set {
            payload: ProposalPayload::new(serde_json::json!("Model X Renamed"))
                .expect("bounded payload"),
        },
    };
    let integrated =
        integrate_now(&base, &proposal(vec![rename, set_model_name])).expect("integrates");
    assert_eq!(integrated.reports.len(), 2);
    assert_eq!(
        integrated
            .candidate
            .models()
            .get(&"example-lab/model-x".parse().expect("valid"))
            .expect("exists")
            .name,
        "Model X Renamed"
    );
}

#[test]
fn an_already_applied_proposal_is_idempotent() {
    let base = registry();
    let change = rename_provider("Renamed", provider_name_state(&base));
    let first = proposal(vec![change]);
    integrate_now(&base, &first).expect("integrates");
    let error = integrate_replay(&base, &first).expect_err("reports replay");
    assert!(
        matches!(error, IntegrationError::AlreadyIntegrated { .. }),
        "{error}"
    );
}

#[test]
fn setting_the_same_value_reports_already_applied() {
    let base = registry();
    let change = rename_provider("Example Cloud", provider_name_state(&base));
    let integrated = integrate_now(&base, &proposal(vec![change])).expect("integrates");
    assert_eq!(
        integrated.reports.first().expect("one").disposition,
        icr::integration::ChangeDisposition::AlreadyApplied
    );
}

#[test]
fn equivalent_claims_consolidate_their_evidence() {
    let base = registry();
    let change = ProposedChange {
        target: PropertyRef::new(
            EntityRef::Provider("example-cloud".parse().expect("valid")),
            PropertyPointer::parse("/lifecycle").expect("valid"),
        ),
        expected: ExpectedState::Present {
            digest: canonical_digest(
                &serde_json::to_value(
                    base.providers()
                        .get(&"example-cloud".parse().expect("valid"))
                        .expect("exists")
                        .lifecycle
                        .clone(),
                )
                .expect("serializes"),
            )
            .expect("canonical"),
        },
        mutation: Mutation::AttachEvidence {
            evidence: icr::evidence::EvidenceRefs::new([serde_json::from_value(
                common::observation_evidence(),
            )
            .expect("valid reference")])
            .expect("non-empty"),
            alternative: None,
        },
    };
    let integrated = integrate_now(&base, &proposal(vec![change])).expect("integrates");
    let provider = integrated
        .candidate
        .providers()
        .get(&"example-cloud".parse().expect("valid"))
        .expect("exists");
    let established = provider.lifecycle.as_established().expect("established");
    assert!(
        established.evidence().len() >= 2,
        "the new evidence is added to the existing one"
    );
    assert_eq!(
        integrated.reports.first().expect("one").disposition,
        icr::integration::ChangeDisposition::EvidenceConsolidated
    );
}
