//! Mutation authority: generic writes cannot bypass semantic knowledge
//! transitions, directly, nested, or through an ancestor.
//!
//! Each case attempts a bypass and asserts it is refused; the authorized
//! operation on the same target is then shown to succeed.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::{dataset_dir, valid_dataset};
use icr::{
    Registry,
    canonical::canonical_digest,
    evidence::EvidenceRefs,
    identity::RevisionId,
    integration::{
        EntityRef, ExpectedState, IntegrationError, Mutation, PROPOSAL_SCHEMA_VERSION,
        PropertyPointer, PropertyRef, Proposal, ProposalOrigin, ProposalPayload, ProposedChange,
        Semantics, integrate,
    },
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("authority");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// The current revision of the fixture.
fn current() -> RevisionId {
    "a".repeat(40).parse().expect("valid")
}

/// A proposal with one change.
fn proposal(
    entity: EntityRef,
    pointer: &str,
    expected: ExpectedState,
    mutation: Mutation,
) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/authority-1".parse().expect("valid"),
        base: current(),
        origin: ProposalOrigin::Human {
            contributor: "auditor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes: vec![ProposedChange {
            target: PropertyRef::new(entity, PropertyPointer::parse(pointer).expect("valid")),
            expected,
            mutation,
        }],
    }
}

/// The provider entity reference.
fn provider() -> EntityRef {
    EntityRef::Provider("example-cloud".parse().expect("valid"))
}

/// The provider's lifecycle, as canonical JSON.
fn lifecycle(registry: &Registry) -> serde_json::Value {
    serde_json::to_value(
        &registry
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists")
            .lifecycle,
    )
    .expect("serializes")
}

/// Evidence from the observation fixture.
fn observation_evidence() -> EvidenceRefs {
    EvidenceRefs::new([
        serde_json::from_value(common::observation_evidence()).expect("valid reference")
    ])
    .expect("non-empty")
}

/// The expected state matching `value`.
fn state(value: &serde_json::Value) -> ExpectedState {
    ExpectedState::Present {
        digest: canonical_digest(value).expect("canonical"),
    }
}

/// Integrates against the fixture, with the base recorded as known.
fn run(
    registry: &Registry,
    proposal: &Proposal,
) -> Result<icr::integration::IntegratedProposal, IntegrationError> {
    let mut semantics = Semantics::new();
    semantics.record_revision(current());
    integrate(registry, proposal, &current(), &semantics)
}

#[test]
fn set_cannot_replace_a_knowledge_document() {
    let registry = registry();
    let change = proposal(
        provider(),
        "/lifecycle",
        state(&lifecycle(&registry)),
        Mutation::Set {
            payload: ProposalPayload::new(serde_json::json!({
                "state": "established", "value": "retired",
                "evidence": [common::evidence()]
            })),
        },
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(error, IntegrationError::UnauthorizedMutation { .. }),
        "{error}"
    );
}

#[test]
fn remove_cannot_withdraw_knowledge() {
    let registry = registry();
    let change = proposal(
        provider(),
        "/lifecycle",
        state(&lifecycle(&registry)),
        Mutation::Remove,
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(error, IntegrationError::UnauthorizedMutation { .. }),
        "{error}"
    );
}

#[test]
fn nested_writes_cannot_modify_knowledge_internals() {
    let registry = registry();
    for pointer in [
        "/lifecycle/value",
        "/lifecycle/evidence",
        "/lifecycle/evidence/0",
    ] {
        let change = proposal(
            provider(),
            pointer,
            ExpectedState::Absent,
            Mutation::Set {
                payload: ProposalPayload::new(serde_json::json!("retired")),
            },
        );
        let error = run(&registry, &change).expect_err("refused");
        assert!(
            matches!(error, IntegrationError::UnauthorizedMutation { .. }),
            "{pointer}: {error}"
        );
    }
}

#[test]
fn an_ancestor_replacement_cannot_bypass_knowledge() {
    let registry = registry();
    let provider_record = serde_json::to_value(
        registry
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists"),
    )
    .expect("serializes");
    let mut replaced = provider_record.clone();
    replaced["lifecycle"] = serde_json::json!({
        "state": "established", "value": "retired", "evidence": [common::evidence()]
    });
    let change = proposal(
        provider(),
        "",
        state(&provider_record),
        Mutation::Set {
            payload: ProposalPayload::new(replaced),
        },
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(error, IntegrationError::UnauthorizedMutation { .. }),
        "{error}"
    );
}

#[test]
fn an_ancestor_replacement_that_preserves_knowledge_is_allowed() {
    let registry = registry();
    let provider_record = serde_json::to_value(
        registry
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists"),
    )
    .expect("serializes");
    let mut replaced = provider_record.clone();
    replaced["name"] = serde_json::json!("Renamed Structurally");
    let change = proposal(
        provider(),
        "",
        state(&provider_record),
        Mutation::Set {
            payload: ProposalPayload::new(replaced),
        },
    );
    let integrated = run(&registry, &change).expect("integrates");
    let provider = integrated
        .candidate
        .providers()
        .get(&"example-cloud".parse().expect("valid"))
        .expect("exists");
    assert_eq!(provider.name, "Renamed Structurally");
    assert_eq!(
        serde_json::to_value(&provider.lifecycle).expect("serializes"),
        lifecycle(&registry)
    );
}

#[test]
fn a_scalar_removal_is_structural() {
    let registry = registry();
    let change = proposal(
        provider(),
        "/website",
        ExpectedState::Present {
            // `url` serializes a bare host with a trailing slash.
            digest: canonical_digest(&serde_json::json!("https://example.invalid/"))
                .expect("canonical"),
        },
        Mutation::Remove,
    );
    let integrated = run(&registry, &change).expect("integrates");
    assert!(
        integrated
            .candidate
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists")
            .website
            .is_none()
    );
}

#[test]
fn the_authorized_operations_change_the_same_target() {
    let registry = registry();
    let establish = proposal(
        provider(),
        "/lifecycle",
        state(&lifecycle(&registry)),
        Mutation::AttachEvidence {
            evidence: observation_evidence(),
            alternative: None,
        },
    );
    let integrated = run(&registry, &establish).expect("integrates");
    assert!(integrated.base_matched, "the proposal's base is current");
    let after = serde_json::to_value(
        &integrated
            .candidate
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists")
            .lifecycle,
    )
    .expect("serializes");
    assert!(after["evidence"].as_array().expect("evidence").len() >= 2);
}

#[test]
fn establishing_over_a_different_established_value_is_refused() {
    let registry = registry();
    let change = proposal(
        provider(),
        "/lifecycle",
        state(&lifecycle(&registry)),
        Mutation::Establish {
            payload: ProposalPayload::new(serde_json::json!("retired")),
            evidence: observation_evidence(),
        },
    );
    let error = run(&registry, &change).expect_err("refused");
    match error {
        IntegrationError::Rejected { reason, .. } => {
            assert!(reason.contains("dispute"), "{reason}");
        }
        other => panic!("expected a rejection, got {other}"),
    }
}

#[test]
fn superseding_an_established_value_is_explicit() {
    let registry = registry();
    let change = proposal(
        provider(),
        "/lifecycle",
        state(&lifecycle(&registry)),
        Mutation::Supersede {
            payload: ProposalPayload::new(serde_json::json!("retired")),
            evidence: observation_evidence(),
        },
    );
    let integrated = run(&registry, &change).expect("integrates");
    let after = serde_json::to_value(
        &integrated
            .candidate
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists")
            .lifecycle,
    )
    .expect("serializes");
    assert_eq!(after["value"], "retired");
}

#[test]
fn withdrawing_knowledge_is_explicit_and_leaves_unknown() {
    let registry = registry();
    let change = proposal(
        provider(),
        "/lifecycle",
        state(&lifecycle(&registry)),
        Mutation::Withdraw {
            evidence: observation_evidence(),
        },
    );
    let integrated = run(&registry, &change).expect("integrates");
    let after = serde_json::to_value(
        &integrated
            .candidate
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists")
            .lifecycle,
    )
    .expect("serializes");
    assert_eq!(after, serde_json::json!({ "state": "unknown" }));
}

#[test]
fn a_human_and_an_automated_contribution_obey_the_same_authority() {
    let registry = registry();
    let base = proposal(
        provider(),
        "/lifecycle",
        state(&lifecycle(&registry)),
        Mutation::Set {
            payload: ProposalPayload::new(serde_json::json!({ "state": "unknown" })),
        },
    );
    let mut automated = base.clone();
    automated.origin = ProposalOrigin::Research {
        agent: "research".to_owned(),
        run: "run-1".to_owned(),
    };
    let human_error = run(&registry, &base).expect_err("refused");
    let automated_error = run(&registry, &automated).expect_err("refused");
    assert!(matches!(
        human_error,
        IntegrationError::UnauthorizedMutation { .. }
    ));
    assert!(matches!(
        automated_error,
        IntegrationError::UnauthorizedMutation { .. }
    ));
}
