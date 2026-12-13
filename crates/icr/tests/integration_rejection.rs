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
    evidence::{EvidenceRef, EvidenceRefs, SourceLocator},
    integration::{
        EntityRef, ExpectedState, IntegrationError, Mutation, PROPOSAL_SCHEMA_VERSION,
        PropertyPointer, PropertyRef, Proposal, ProposalOrigin, ProposalPayload, ProposedChange,
    },
    knowledge::{Claim, Knowledge, Lifecycle},
    records::{Documentation, Provider},
};

/// A proposal with `changes` against the fixture.
fn proposal(changes: Vec<ProposedChange>) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/research-1".parse().expect("valid"),
        base: "a".repeat(40).parse().expect("valid"),
        origin: ProposalOrigin::Contributor {
            contributor: "external-contributor".to_owned(),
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

fn create_provider(provider: Provider) -> ProposedChange {
    ProposedChange {
        target: PropertyRef::new(
            EntityRef::Provider(provider.id.clone()),
            PropertyPointer::parse("").expect("valid root pointer"),
        ),
        expected: ExpectedState::Absent,
        mutation: Mutation::Set {
            payload: ProposalPayload::new(serde_json::to_value(provider).expect("serializes"))
                .expect("bounded payload"),
        },
    }
}

#[test]
fn proposal_base_must_be_the_current_git_revision() {
    let base = registry();
    let mut stale = proposal(vec![rename_provider(
        "stale base proposal",
        provider_name_state(&base),
    )]);
    stale.base = "b".repeat(40).parse().expect("valid revision id");
    let semantics = icr::integration::Semantics::new();
    let error = icr::integration::integrate(
        &base,
        &stale,
        &common::integration::fixture_revision(),
        &semantics,
    )
    .expect_err("a process-local admission set cannot authorize a historic Git base");
    assert!(
        matches!(error, IntegrationError::UnknownBase { .. }),
        "{error}"
    );
}

#[test]
fn changing_the_git_base_reuses_neither_a_proposal_identity_nor_admission() {
    let first = proposal(vec![rename_provider("new base", ExpectedState::Absent)]);
    let mut changed_base = first.clone();
    changed_base.base = "b".repeat(40).parse().expect("valid revision id");
    let mut admissions = icr::integration::Semantics::new();
    admissions.admit(&first).expect("admits the first proposal");
    assert!(matches!(
        admissions.admit(&changed_base),
        Err(IntegrationError::ProposalIdentityReused { .. })
    ));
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
fn a_new_entity_may_contain_only_unknown_knowledge() {
    let base = registry();
    let provider = Provider {
        id: "new-cloud".parse().expect("valid provider id"),
        name: "New Cloud".to_owned(),
        website: None,
        documentation: Documentation::default(),
        lifecycle: Knowledge::Unknown,
    };
    let integrated = integrate_now(&base, &proposal(vec![create_provider(provider.clone())]))
        .expect("new provider with unknown lifecycle is valid");
    assert_eq!(
        integrated.candidate.providers().get(&provider.id),
        Some(&provider)
    );
}

#[test]
fn a_structural_creation_cannot_invent_an_established_claim() {
    let base = registry();
    let evidence = EvidenceRefs::new([EvidenceRef::Source {
        revision: "example-cloud/docs-r1".parse().expect("known revision"),
        locator: SourceLocator::Section {
            heading: "Availability".to_owned(),
        },
    }])
    .expect("non-empty evidence");
    let provider = Provider {
        id: "new-cloud".parse().expect("valid provider id"),
        name: "New Cloud".to_owned(),
        website: None,
        documentation: Documentation::default(),
        lifecycle: Knowledge::Established(Claim::new(Lifecycle::Active, evidence)),
    };
    let error = integrate_now(&base, &proposal(vec![create_provider(provider)]))
        .expect_err("structural creation cannot establish knowledge");
    assert!(
        matches!(error, IntegrationError::UnauthorizedMutation { .. }),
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
