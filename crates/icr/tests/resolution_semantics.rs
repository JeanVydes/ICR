//! Resolution semantics beyond the generation happy path.
//!
//! - a non-generation operation resolves without requiring generation knowledge;
//! - provenance never presents one property's evidence as another's support;
//! - incompatible applicable quirks produce a typed property ambiguity that
//!   names the alternatives, their scopes and their evidence.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::{dataset_dir, valid_dataset, write};
use icr::{
    Registry,
    knowledge::Applicability,
    resolution::{Ambiguity, NotApplicableReason, ResolutionOutcome, ResolutionRequest, resolve},
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("semantics");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// A request for `operation` on the fixture offering and surface.
fn request(operation: norte::InferenceOperation) -> ResolutionRequest {
    ResolutionRequest {
        offering: "example-cloud/model-x".parse().expect("valid"),
        surface: "example-cloud/chat".parse().expect("valid"),
        operation,
        conditions: Applicability::unrestricted(),
        as_of: "2026-06-01T00:00:00Z".parse().expect("valid"),
    }
}

/// The fixture's contract record, as JSON.
fn fixture_contract(dir: &std::path::Path) -> serde_json::Value {
    serde_json::from_str(
        &std::fs::read_to_string(dir.join("contracts/example-cloud/model-x-chat.json"))
            .expect("reads"),
    )
    .expect("parses")
}

/// The fixture's contract with its operations and generation replaced.
fn contract_with(
    operations: &[&str],
    generation: serde_json::Value,
    quirks: serde_json::Value,
) -> serde_json::Value {
    let dir = dataset_dir("semantics-base");
    valid_dataset(&dir);
    let mut contract = fixture_contract(&dir);
    contract["operations"] = serde_json::json!(operations);
    // The wire describes exactly the operations the contract exposes: a
    // contract cannot list an operation it has no route or transport for.
    let described = contract["wire"]["operations"]
        .as_array()
        .expect("operations")
        .first()
        .cloned()
        .expect("one operation");
    contract["wire"]["operations"] = serde_json::json!(
        operations
            .iter()
            .map(|operation| {
                let mut entry = described.clone();
                entry["operation"] = serde_json::json!(operation);
                entry
            })
            .collect::<Vec<_>>()
    );
    contract["generation"] = generation;
    contract["quirks"]["assertions"] = quirks;
    contract
}

/// One quirk assertion of a framing value under `scope`.
fn framing(value: &str, scope: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "surface": "example-cloud/chat",
        "operation": "generation",
        "scope": scope,
        "deviation": {
            "value": { "stream_framing": value },
            "evidence": [common::observation_evidence()]
        }
    })
}

#[test]
fn a_non_generation_operation_resolves_without_generation_knowledge() {
    let dir = dataset_dir("semantics-embeddings");
    valid_dataset(&dir);
    write(
        &dir,
        "contracts/example-cloud/model-x-chat.json",
        &contract_with(
            &["embeddings"],
            serde_json::Value::Null,
            serde_json::json!([]),
        ),
    );
    let registry = Registry::load(&dir).expect("loads");
    let outcome =
        resolve(&registry, &request(norte::InferenceOperation::Embeddings)).expect("well formed");
    let ResolutionOutcome::Resolved(contract) = outcome else {
        panic!("expected a resolved contract, got {outcome:?}");
    };
    assert_eq!(contract.operation, norte::InferenceOperation::Embeddings);
    let selected = contract
        .operation_description
        .as_ref()
        .expect("wire details");
    assert_eq!(selected.operation, norte::InferenceOperation::Embeddings);
    assert_eq!(
        selected.transport.as_established().unwrap().value(),
        &norte::OperationTransport::Http
    );
    assert!(
        contract.generation.is_none(),
        "nothing is fabricated for a non-generation operation"
    );
}

#[test]
fn generation_still_requires_generation_knowledge() {
    let dir = dataset_dir("semantics-generation-required");
    valid_dataset(&dir);
    write(
        &dir,
        "contracts/example-cloud/model-x-chat.json",
        &contract_with(
            &["generation"],
            serde_json::Value::Null,
            serde_json::json!([]),
        ),
    );
    let registry = Registry::load(&dir).expect("loads");
    let outcome =
        resolve(&registry, &request(norte::InferenceOperation::Generation)).expect("well formed");
    assert!(matches!(
        outcome,
        ResolutionOutcome::NotApplicable(NotApplicableReason::UnsupportedOperation { .. })
    ));
}

#[test]
fn provenance_does_not_lend_evidence_between_properties() {
    let registry = registry();
    let outcome =
        resolve(&registry, &request(norte::InferenceOperation::Generation)).expect("well formed");
    let ResolutionOutcome::Resolved(contract) = outcome else {
        panic!("expected a resolved contract, got {outcome:?}");
    };
    let operations = contract
        .provenance
        .iter()
        .find(|property| property.property == "contract.operations")
        .expect("operations are reported");
    // A structurally declared list is not an evidence-backed claim.
    assert!(
        matches!(operations.knowledge, icr::knowledge::Knowledge::Unknown),
        "operations must not inherit quirk evidence"
    );
    assert!(operations.declared.is_some());
}

#[test]
fn incompatible_applicable_quirks_are_a_typed_property_ambiguity() {
    let dir = dataset_dir("semantics-quirk-ambiguity");
    valid_dataset(&dir);
    let shared = fixture_contract(&dir);
    write(
        &dir,
        "contracts/example-cloud/model-x-chat.json",
        &contract_with(
            &["generation"],
            shared["generation"].clone(),
            serde_json::json!([
                framing(
                    "sse",
                    &serde_json::json!({ "region": "us-east", "validity": {} })
                ),
                framing(
                    "ndjson",
                    &serde_json::json!({ "region": "us-west", "validity": {} })
                )
            ]),
        ),
    );
    let registry = Registry::load(&dir).expect("loads: the conflict is knowledge");
    let outcome =
        resolve(&registry, &request(norte::InferenceOperation::Generation)).expect("well formed");
    let ResolutionOutcome::Ambiguous(Ambiguity::Property(ambiguity)) = outcome else {
        panic!("expected a property ambiguity, got {outcome:?}");
    };
    assert_eq!(ambiguity.property, "quirks/stream_framing");
    assert_eq!(ambiguity.alternatives.len(), 2);
    let values: Vec<String> = ambiguity
        .alternatives
        .iter()
        .map(|alternative| alternative.value.to_string())
        .collect();
    assert!(
        values.iter().any(|value| value.contains("sse")),
        "{values:?}"
    );
    assert!(
        values.iter().any(|value| value.contains("ndjson")),
        "{values:?}"
    );
    for alternative in &ambiguity.alternatives {
        assert!(!alternative.evidence.is_empty());
    }
    assert!(ambiguity.reason.contains("incompatible"));
}

#[test]
fn a_disputed_knowledge_property_still_resolves_descriptively() {
    let registry = registry();
    let outcome =
        resolve(&registry, &request(norte::InferenceOperation::Generation)).expect("well formed");
    let ResolutionOutcome::Resolved(contract) = outcome else {
        panic!("expected a resolved contract, got {outcome:?}");
    };
    // The fixture's offering lifecycle is disputed, but that does not prevent
    // the contract from being described.
    assert_eq!(contract.disputed_properties().len(), 0);
}
