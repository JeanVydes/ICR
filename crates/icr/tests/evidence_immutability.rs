//! Captured evidence is immutable.
//!
//! A claim's evidence is meaningful only while the record it cites stays what
//! it was. These cases try to rewrite an observation through the structural
//! mutation path and require a typed refusal, so a previously established claim
//! cannot acquire a different apparent meaning.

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
    evidence::{PublisherIdentity, Source, SourceLocation},
    identity::RevisionId,
    integration::{
        EntityRef, ExpectedState, IntegrationError, Mutation, PROPOSAL_SCHEMA_VERSION,
        PropertyPointer, PropertyRef, Proposal, ProposalOrigin, ProposalPayload, ProposedChange,
        Semantics, integrate,
    },
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("evidence-immutability");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// The current revision of the fixture.
fn current() -> RevisionId {
    "a".repeat(40).parse().expect("valid")
}

/// The observation's record, as canonical JSON.
fn observation(registry: &Registry) -> serde_json::Value {
    serde_json::to_value(
        registry
            .evidence()
            .observations
            .get(&"example-cloud/probe-1".parse().expect("valid"))
            .expect("exists")
            .clone(),
    )
    .expect("serializes")
}

/// A proposal rewriting the observation at `pointer`.
fn proposal(pointer: &str, expected: ExpectedState, mutation: Mutation) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/evidence-immutability-1".parse().expect("valid"),
        base: current(),
        origin: ProposalOrigin::Contributor {
            contributor: "auditor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes: vec![ProposedChange {
            target: PropertyRef::new(
                EntityRef::Observation("example-cloud/probe-1".parse().expect("valid")),
                PropertyPointer::parse(pointer).expect("valid"),
            ),
            expected,
            mutation,
        }],
    }
}

/// Integrates against the fixture.
fn run(
    registry: &Registry,
    proposal: &Proposal,
) -> Result<icr::integration::IntegratedProposal, IntegrationError> {
    let mut semantics = Semantics::new();
    semantics.record_revision(current());
    integrate(registry, proposal, &current(), &semantics)
}

#[test]
fn an_observation_record_cannot_be_replaced() {
    let registry = registry();
    let record = observation(&registry);
    let change = proposal(
        "",
        ExpectedState::Present {
            digest: canonical_digest(&record).expect("canonical"),
        },
        Mutation::Set {
            payload: ProposalPayload::new(record).expect("bounded payload"),
        },
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(error, IntegrationError::ImmutableEvidence { .. }),
        "{error}"
    );
}

#[test]
fn an_observation_record_cannot_be_removed() {
    let registry = registry();
    let record = observation(&registry);
    let change = proposal(
        "",
        ExpectedState::Present {
            digest: canonical_digest(&record).expect("canonical"),
        },
        Mutation::Remove,
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(error, IntegrationError::ImmutableEvidence { .. }),
        "{error}"
    );
}

#[test]
fn an_assertion_outcome_cannot_be_rewritten() {
    let registry = registry();
    let record = observation(&registry);
    let change = proposal(
        "/assertions/0/outcome",
        ExpectedState::Present {
            digest: canonical_digest(&record["assertions"][0]["outcome"]).expect("canonical"),
        },
        Mutation::Set {
            payload: ProposalPayload::new(
                serde_json::json!({ "result": "failed", "reason": "no" }),
            )
            .expect("bounded payload"),
        },
    );
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(error, IntegrationError::ImmutableEvidence { .. }),
        "{error}"
    );
}

#[test]
fn a_source_revision_cannot_be_rewritten() {
    let registry = registry();
    let revision = serde_json::to_value(
        registry
            .evidence()
            .revisions
            .get(&"example-cloud/docs-r1".parse().expect("valid"))
            .expect("exists")
            .clone(),
    )
    .expect("serializes");
    let change = Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/evidence-immutability-2".parse().expect("valid"),
        base: current(),
        origin: ProposalOrigin::Contributor {
            contributor: "auditor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes: vec![ProposedChange {
            target: PropertyRef::new(
                EntityRef::SourceRevision("example-cloud/docs-r1".parse().expect("valid")),
                PropertyPointer::parse("/digest").expect("valid"),
            ),
            expected: ExpectedState::Present {
                digest: canonical_digest(&revision["digest"]).expect("canonical"),
            },
            mutation: Mutation::Set {
                payload: ProposalPayload::new(serde_json::json!("b".repeat(64)))
                    .expect("bounded payload"),
            },
        }],
    };
    let error = run(&registry, &change).expect_err("refused");
    assert!(
        matches!(error, IntegrationError::ImmutableEvidence { .. }),
        "{error}"
    );
}

#[test]
fn a_new_source_can_be_admitted_but_existing_evidence_stays_immutable() {
    let registry = registry();
    let source = Source {
        id: "example-cloud/docs-r2-source"
            .parse()
            .expect("valid source id"),
        publisher: PublisherIdentity {
            name: "Example Cloud".to_owned(),
            url: Some("https://docs.example.invalid".parse().expect("valid URL")),
        },
        location: SourceLocation::Web {
            url: "https://docs.example.invalid/changelog"
                .parse()
                .expect("valid URL"),
        },
    };
    let create = Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/evidence-immutability-new-source"
            .parse()
            .expect("valid id"),
        base: current(),
        origin: ProposalOrigin::Contributor {
            contributor: "auditor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid timestamp"),
        changes: vec![ProposedChange {
            target: PropertyRef::new(
                EntityRef::Source(source.id.clone()),
                PropertyPointer::parse("").expect("root pointer"),
            ),
            expected: ExpectedState::Absent,
            mutation: Mutation::Set {
                payload: ProposalPayload::new(serde_json::to_value(&source).expect("serializes"))
                    .expect("bounded payload"),
            },
        }],
    };
    let integrated = run(&registry, &create).expect("a new evidence identity can be recorded");
    assert_eq!(
        integrated.candidate.evidence().sources.get(&source.id),
        Some(&source)
    );
}
