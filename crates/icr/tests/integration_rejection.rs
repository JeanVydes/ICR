//! Proposal rejection and replay: invalid candidates, malformed proposals and
//! deterministic re-execution.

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
    let dir = dataset_dir("integration-reject");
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

/// The expected state matching the provider's name.
fn provider_name_state(registry: &Registry) -> ExpectedState {
    let provider = registry
        .providers()
        .get(&"example-cloud".parse().expect("valid"))
        .expect("the fixture provider exists");
    ExpectedState::Present {
        digest: canonical_digest(&serde_json::to_value(&provider.name).expect("serializes"))
            .expect("canonical"),
    }
}

#[test]
fn a_reference_to_a_nonexistent_entity_fails_the_candidate() {
    let base = registry();
    let change = ProposedChange {
        target: PropertyRef::new(
            EntityRef::Offering("example-cloud/model-x".parse().expect("valid")),
            PropertyPointer::parse("/bindings/0/contract").expect("valid"),
        ),
        expected: ExpectedState::Present {
            digest: canonical_digest(&serde_json::json!("example-cloud/model-x-chat"))
                .expect("canonical"),
        },
        mutation: Mutation::Set {
            payload: ProposalPayload::new(serde_json::json!("example-cloud/unknown-contract"))
                .expect("bounded payload"),
        },
    };
    let error = integrate_now(&base, &proposal(vec![change])).expect_err("fails");
    // The candidate is rejected: either while decoding (a referential error the
    // typed records detect) or during graph validation.
    assert!(
        matches!(
            error,
            IntegrationError::InvalidCandidate(_) | IntegrationError::Decode(_)
        ),
        "{error}"
    );
}

#[test]
fn an_empty_proposal_is_rejected() {
    let base = registry();
    let error = integrate_now(&base, &proposal(Vec::new())).expect_err("fails");
    assert!(matches!(error, IntegrationError::Empty), "{error}");
}

#[test]
fn an_unsupported_schema_version_is_rejected() {
    let base = registry();
    let mut proposal = proposal(vec![rename_provider("X", provider_name_state(&base))]);
    proposal.schema_version = "99".to_owned();
    let error = integrate_now(&base, &proposal).expect_err("fails");
    assert!(
        matches!(error, IntegrationError::UnsupportedSchemaVersion { .. }),
        "{error}"
    );
}

#[test]
fn replaying_a_proposal_is_deterministic() {
    let base = registry();
    let proposal = proposal(vec![rename_provider("Renamed", provider_name_state(&base))]);
    let first = integrate_now(&base, &proposal).expect("integrates");
    let second = integrate_now(&base, &proposal).expect("integrates again");
    assert_eq!(first, second);
    let first_digest =
        canonical_digest(&serde_json::to_value(&first.candidate).expect("serializes"))
            .expect("canonical");
    let second_digest =
        canonical_digest(&serde_json::to_value(&second.candidate).expect("serializes"))
            .expect("canonical");
    assert_eq!(first_digest, second_digest);
}

#[test]
fn a_malformed_pointer_is_rejected() {
    assert!(PropertyPointer::parse("name").is_err());
    assert!(PropertyPointer::parse("/a~2b").is_err());
    assert!(PropertyPointer::parse("/a~0b").is_ok());
    assert_eq!(
        PropertyPointer::from_segments(&["a/b", "c~d"]).as_str(),
        "/a~1b/c~0d"
    );
}
