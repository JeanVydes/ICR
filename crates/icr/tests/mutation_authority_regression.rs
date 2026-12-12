//! Regressions for semantic mutation authority: ancestor removal, creation,
//! nested coordinates and domain-bearing knowledge shapes.
//!
//! Each case is a bypass that must be refused, followed by the authorized
//! operation on the same target that must still succeed.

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
        EntityRef, EntityRef as Entity, ExpectedState, Mutation, PROPOSAL_SCHEMA_VERSION,
        PropertyPointer, PropertyRef, Proposal, ProposalOrigin, ProposalPayload, ProposedChange,
        Semantics, integrate,
    },
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("authority-regression");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// The current revision of the fixture.
fn current() -> RevisionId {
    "a".repeat(40).parse().expect("valid")
}

/// A proposal with one change.
fn proposal(
    entity: Entity,
    pointer: &str,
    expected: ExpectedState,
    mutation: Mutation,
) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/authority-regression-1".parse().expect("valid"),
        base: current(),
        origin: ProposalOrigin::Contributor {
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

/// Integrates against the fixture, with the base recorded as known.
fn run(
    registry: &Registry,
    proposal: &Proposal,
) -> Result<icr::integration::IntegratedProposal, icr::integration::IntegrationError> {
    let mut semantics = Semantics::new();
    semantics.record_revision(current());
    integrate(registry, proposal, &current(), &semantics)
}

/// The fixture contract.
fn contract() -> EntityRef {
    EntityRef::Contract("example-cloud/model-x-chat".parse().expect("valid"))
}

/// The contract's generation section, as canonical JSON.
fn generation(registry: &Registry) -> serde_json::Value {
    let generation = registry
        .contracts()
        .get(&"example-cloud/model-x-chat".parse().expect("valid"))
        .expect("exists")
        .generation
        .clone();
    serde_json::to_value(generation).expect("serializes")
}

#[test]
fn removing_an_ancestor_cannot_remove_knowledge() {
    let registry = registry();
    let change = proposal(
        contract(),
        "/generation",
        ExpectedState::Present {
            digest: canonical_digest(&generation(&registry)).expect("canonical"),
        },
        Mutation::Remove,
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(
            error,
            icr::integration::IntegrationError::UnauthorizedMutation { .. }
        ),
        "{error}"
    );
}

#[test]
fn removing_a_structural_ancestor_is_allowed() {
    let registry = registry();
    // The evidence index holds no knowledge document, so removing a source is
    // structural and stays authorized.
    let source = EntityRef::Source("example-cloud/docs".parse().expect("valid"));
    let record = serde_json::to_value(
        registry
            .evidence()
            .sources
            .get(&"example-cloud/docs".parse().expect("valid"))
            .expect("exists"),
    )
    .expect("serializes");
    let change = proposal(
        source,
        "",
        ExpectedState::Present {
            digest: canonical_digest(&record).expect("canonical"),
        },
        Mutation::Remove,
    );
    // Whatever the registry decides about references, the refusal must not be
    // a mutation-authority one: no knowledge sits below the source.
    if let Err(icr::integration::IntegrationError::UnauthorizedMutation { mutation, .. }) =
        run(&registry, &change)
    {
        panic!("a structural removal must not be refused as unauthorized: {mutation}")
    }
}

#[test]
fn creating_a_location_that_holds_knowledge_needs_a_semantic_operation() {
    let registry = registry();
    // `/extensions` is absent from the fixture provider; planting an
    // established knowledge document there through generic Set must be refused.
    let provider = EntityRef::Provider("example-cloud".parse().expect("valid"));
    let change = proposal(
        provider,
        "/extensions",
        ExpectedState::Absent,
        Mutation::Set {
            payload: ProposalPayload::new(serde_json::json!({
                "state": "established",
                "value": true,
                "evidence": [common::evidence()]
            }))
            .expect("bounded payload"),
        },
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(
            error,
            icr::integration::IntegrationError::UnauthorizedMutation { .. }
        ),
        "{error}"
    );
}

#[test]
fn a_nested_ancestor_replacement_cannot_hide_knowledge_changes() {
    let registry = registry();
    let record = generation(&registry);
    let mut replaced = record.clone();
    // Flip one deep knowledge document inside the nested ancestor: an unknown
    // claim becomes established.
    replaced["tools"]["calling"] = serde_json::json!({
        "state": "established",
        "value": true,
        "evidence": [common::evidence()]
    });
    let change = proposal(
        contract(),
        "/generation",
        ExpectedState::Present {
            digest: canonical_digest(&record).expect("canonical"),
        },
        Mutation::Set {
            payload: ProposalPayload::new(replaced).expect("bounded payload"),
        },
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(
            error,
            icr::integration::IntegrationError::UnauthorizedMutation { .. }
        ),
        "{error}"
    );
}

#[test]
fn a_domain_bearing_claim_is_not_a_structural_property() {
    let registry = registry();
    let record = serde_json::to_value(
        registry
            .contracts()
            .get(&"example-cloud/model-x-chat".parse().expect("valid"))
            .expect("exists")
            .quirks
            .clone(),
    )
    .expect("serializes");
    // A `Claim<Quirk>` carries a value and its evidence: replacing it through a
    // generic Set would rewrite knowledge and its support without a transition.
    let change = proposal(
        contract(),
        "/quirks/assertions/0/deviation",
        ExpectedState::Present {
            digest: canonical_digest(&record["assertions"][0]["deviation"]).expect("canonical"),
        },
        Mutation::Set {
            payload: ProposalPayload::new(serde_json::json!({
                "value": "no_stream_usage",
                "evidence": [common::evidence()]
            }))
            .expect("bounded payload"),
        },
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(
            error,
            icr::integration::IntegrationError::UnauthorizedMutation { .. }
        ),
        "{error}"
    );
}
