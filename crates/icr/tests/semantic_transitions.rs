//! Semantic transitions: a change's disposition describes what actually
//! happened, not whether the JSON text happened to differ.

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
    identity::RevisionId,
    integration::{
        ChangeDisposition, EntityRef, ExpectedState, Mutation, PROPOSAL_SCHEMA_VERSION,
        PropertyPointer, PropertyRef, Proposal, ProposalOrigin, ProposalPayload, ProposedChange,
        Semantics, integrate,
    },
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("transitions");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// The current revision of the fixture.
fn current() -> RevisionId {
    "a".repeat(40).parse().expect("valid")
}

/// A proposal with one change.
fn proposal(pointer: &str, expected: ExpectedState, mutation: Mutation) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/transitions-1".parse().expect("valid"),
        base: current(),
        origin: ProposalOrigin::Human {
            contributor: "auditor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes: vec![ProposedChange {
            target: PropertyRef::new(
                EntityRef::Provider("example-cloud".parse().expect("valid")),
                PropertyPointer::parse(pointer).expect("valid"),
            ),
            expected,
            mutation,
        }],
    }
}

/// The provider lifecycle, as canonical JSON.
fn lifecycle(registry: &Registry) -> serde_json::Value {
    serde_json::to_value(
        registry
            .providers()
            .get(&"example-cloud".parse().expect("valid"))
            .expect("exists")
            .lifecycle
            .clone(),
    )
    .expect("serializes")
}

/// Integrates against the fixture, with the base recorded as known.
fn run(
    registry: &Registry,
    proposal: &Proposal,
) -> Result<icr::integration::IntegratedProposal, icr::integration::IntegrationError> {
    let mut semantics = Semantics::new();
    semantics.record_revision(current());
    integrate(registry, proposal, &current(), &semantics)
}

#[test]
fn disputing_an_already_held_value_is_evidence_not_a_conflict() {
    let registry = registry();
    let lifecycle = lifecycle(&registry);
    let value = lifecycle.get("value").expect("established").clone();
    let change = proposal(
        "/lifecycle",
        ExpectedState::Present {
            digest: canonical_digest(&lifecycle).expect("canonical"),
        },
        Mutation::Dispute {
            payload: ProposalPayload::new(value).expect("bounded payload"),
            evidence: icr::evidence::EvidenceRefs::new([serde_json::from_value(
                common::observation_evidence(),
            )
            .expect("valid reference")])
            .expect("non-empty"),
        },
    );
    let integrated = run(&registry, &change).expect("integrates");
    assert_eq!(
        integrated.reports.first().expect("one").disposition,
        ChangeDisposition::EvidenceConsolidated,
        "an equal-value dispute records no new contradiction"
    );
}

#[test]
fn establishing_unknown_knowledge_is_reported_as_establishment() {
    let registry = registry();
    let model_lifecycle = serde_json::to_value(
        registry
            .models()
            .get(&"example-lab/model-x".parse().expect("valid"))
            .expect("exists")
            .lifecycle
            .clone(),
    )
    .expect("serializes");
    let change = Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/transitions-2".parse().expect("valid"),
        base: current(),
        origin: ProposalOrigin::Research {
            agent: "research".to_owned(),
            run: "run-1".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes: vec![ProposedChange {
            target: PropertyRef::new(
                EntityRef::Model("example-lab/model-x".parse().expect("valid")),
                PropertyPointer::parse("/lifecycle").expect("valid"),
            ),
            expected: ExpectedState::Present {
                digest: canonical_digest(&model_lifecycle).expect("canonical"),
            },
            mutation: Mutation::Establish {
                payload: ProposalPayload::new(serde_json::json!("active"))
                    .expect("bounded payload"),
                evidence: icr::evidence::EvidenceRefs::new([serde_json::from_value(
                    common::evidence(),
                )
                .expect("valid reference")])
                .expect("non-empty"),
            },
        }],
    };
    let integrated = run(&registry, &change).expect("integrates");
    assert_eq!(
        integrated.reports.first().expect("one").disposition,
        ChangeDisposition::Established
    );
}
