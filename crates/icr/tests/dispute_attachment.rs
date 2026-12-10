//! Evidence attachment and explicit dispute resolution.
//!
//! Attachment names its alternative; resolution is authorized and keeps the
//! selected evidence.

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
    canonical::canonical_digest,
    evidence::EvidenceRefs,
    integration::{
        ChangeDisposition, EntityRef, ExpectedState, IntegrationError, Mutation,
        PROPOSAL_SCHEMA_VERSION, PropertyPointer, PropertyRef, Proposal, ProposalOrigin,
        ProposalPayload, ProposedChange,
    },
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("dispute");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// The provider's lifecycle, as canonical JSON.
fn provider_lifecycle(registry: &Registry) -> serde_json::Value {
    serde_json::to_value(
        &registry
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists")
            .lifecycle,
    )
    .expect("serializes")
}

/// The offering's lifecycle, as canonical JSON.
fn offering_lifecycle(registry: &Registry) -> serde_json::Value {
    serde_json::to_value(
        &registry
            .offerings()
            .get(&"example-cloud/model-x".parse().expect("valid"))
            .expect("exists")
            .lifecycle,
    )
    .expect("serializes")
}

/// A proposal changing one entity's `/lifecycle`.
fn proposal(entity: EntityRef, mutation: Mutation, expected: ExpectedState) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/dispute-1".parse().expect("valid"),
        base: "a".repeat(40).parse().expect("valid"),
        origin: ProposalOrigin::Research {
            agent: "research".to_owned(),
            run: "run-1".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes: vec![ProposedChange {
            target: PropertyRef::new(entity, PropertyPointer::parse("/lifecycle").expect("valid")),
            expected,
            mutation,
        }],
    }
}

/// The provider entity reference.
fn provider() -> EntityRef {
    EntityRef::Provider("example-cloud".parse().expect("valid"))
}

/// The offering entity reference.
fn offering() -> EntityRef {
    EntityRef::Offering("example-cloud/model-x".parse().expect("valid"))
}

/// Evidence from the observation fixture.
fn observation_evidence() -> EvidenceRefs {
    EvidenceRefs::new([
        serde_json::from_value(common::observation_evidence()).expect("valid reference")
    ])
    .expect("non-empty")
}

/// Evidence from the source fixture.
fn source_evidence() -> EvidenceRefs {
    EvidenceRefs::new([serde_json::from_value(common::evidence()).expect("valid reference")])
        .expect("non-empty")
}

/// The expected state matching `value`.
fn state(value: &serde_json::Value) -> ExpectedState {
    ExpectedState::Present {
        digest: canonical_digest(value).expect("canonical"),
    }
}

#[test]
fn a_contradictory_value_disputes_an_established_claim() {
    let base = registry();
    let before = provider_lifecycle(&base);
    let mutation = Mutation::Dispute {
        payload: ProposalPayload::new(serde_json::json!("deprecated")).expect("bounded payload"),
        evidence: observation_evidence(),
    };
    let integrated =
        integrate_now(&base, &proposal(provider(), mutation, state(&before))).expect("integrates");
    assert_eq!(
        integrated.reports.first().expect("one").disposition,
        ChangeDisposition::ConflictRecorded
    );
    let after = provider_lifecycle(&integrated.candidate);
    let alternatives = after["alternatives"].as_array().expect("alternatives");
    assert_eq!(alternatives.len(), 2, "{after}");
    // The previously established alternative survives with its evidence.
    assert!(
        alternatives.contains(&before["evidence"].as_array().map_or_else(
            || serde_json::json!({ "value": before["value"], "evidence": before["evidence"] }),
            |_| serde_json::json!({ "value": before["value"], "evidence": before["evidence"] })
        )),
        "{after}"
    );
    // No winner was chosen.
    assert_eq!(after["state"], "disputed");
}

#[test]
fn a_contradictory_value_joins_an_existing_dispute() {
    let base = registry();
    let before = offering_lifecycle(&base);
    let mutation = Mutation::Dispute {
        payload: ProposalPayload::new(serde_json::json!("deprecated")).expect("bounded payload"),
        evidence: observation_evidence(),
    };
    let integrated =
        integrate_now(&base, &proposal(offering(), mutation, state(&before))).expect("integrates");
    let after = offering_lifecycle(&integrated.candidate);
    let alternatives = after["alternatives"].as_array().expect("alternatives");
    assert_eq!(alternatives.len(), 3, "{after}");
    for earlier in before["alternatives"].as_array().expect("alternatives") {
        assert!(alternatives.contains(earlier), "lost {earlier}");
    }
}

#[test]
fn an_equal_value_consolidates_instead_of_disputing() {
    let base = registry();
    // The provider's evidence already cites the source, so the observation,
    // which is new for this claim, is what must consolidate.
    let mutation = Mutation::Dispute {
        payload: ProposalPayload::new(serde_json::json!("active")).expect("bounded payload"),
        evidence: observation_evidence(),
    };
    let integrated = integrate_now(
        &base,
        &proposal(provider(), mutation, state(&provider_lifecycle(&base))),
    )
    .expect("integrates");
    let after = provider_lifecycle(&integrated.candidate);
    assert_eq!(after["state"], "established", "{after}");
    assert_eq!(
        after["evidence"].as_array().expect("evidence").len(),
        2,
        "{after}"
    );
}

#[test]
fn disputing_unknown_knowledge_is_an_invalid_mutation() {
    let base = registry();
    // The model's lifecycle is unknown.
    let entity = EntityRef::Model("example-lab/model-x".parse().expect("valid"));
    let unknown = serde_json::json!({ "state": "unknown" });
    let mutation = Mutation::Dispute {
        payload: ProposalPayload::new(serde_json::json!("active")).expect("bounded payload"),
        evidence: source_evidence(),
    };
    let error =
        integrate_now(&base, &proposal(entity, mutation, state(&unknown))).expect_err("fails");
    match error {
        IntegrationError::Rejected { reason, .. } => {
            assert!(reason.contains("unknown"), "{reason}");
        }
        other => panic!("expected a rejection, got {other}"),
    }
}

#[test]
fn a_stale_precondition_is_not_a_dispute() {
    let base = registry();
    let mutation = Mutation::Dispute {
        payload: ProposalPayload::new(serde_json::json!("deprecated")).expect("bounded payload"),
        evidence: observation_evidence(),
    };
    let stale = ExpectedState::Present {
        digest: "b".repeat(64).parse().expect("valid digest"),
    };
    let error = integrate_now(&base, &proposal(provider(), mutation, stale)).expect_err("fails");
    assert!(
        matches!(error, IntegrationError::StalePrecondition { .. }),
        "{error}"
    );
}

#[test]
fn attaching_evidence_to_a_dispute_requires_an_explicit_alternative() {
    let base = registry();
    let mutation = Mutation::AttachEvidence {
        evidence: observation_evidence(),
        alternative: None,
    };
    let error = integrate_now(
        &base,
        &proposal(offering(), mutation, state(&offering_lifecycle(&base))),
    )
    .expect_err("fails");
    match error {
        IntegrationError::Rejected { reason, .. } => {
            assert!(reason.contains("alternative"), "{reason}");
        }
        other => panic!("expected a rejection, got {other}"),
    }
}

#[test]
fn attaching_evidence_to_the_named_alternative_leaves_the_others() {
    let base = registry();
    let before = offering_lifecycle(&base);
    let mutation = Mutation::AttachEvidence {
        evidence: source_evidence(),
        alternative: Some("\"preview\"".to_owned()),
    };
    let integrated =
        integrate_now(&base, &proposal(offering(), mutation, state(&before))).expect("integrates");
    let after = offering_lifecycle(&integrated.candidate);
    let alternative = |document: &serde_json::Value, value: &str| -> serde_json::Value {
        document["alternatives"]
            .as_array()
            .expect("alternatives")
            .iter()
            .find(|alternative| alternative["value"] == value)
            .expect("the alternative exists")
            .clone()
    };
    // The other alternative is untouched.
    assert_eq!(
        alternative(&after, "active"),
        alternative(&before, "active")
    );
    // The named one gains evidence.
    let preview_before = alternative(&before, "preview");
    let preview_after = alternative(&after, "preview");
    assert_eq!(
        preview_after["evidence"]
            .as_array()
            .expect("evidence")
            .len(),
        preview_before["evidence"]
            .as_array()
            .expect("evidence")
            .len()
            + 1
    );
}
