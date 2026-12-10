//! Resolution: deterministic effective contracts, and provider extensibility
//! through data alone.
//!
//! Every entity here is fictitious and illustrative.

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
    resolution::{
        NotApplicableReason, ResolutionOutcome, ResolutionRequest, resolve, route_endpoint,
    },
};

fn request(offering: &str, surface: &str) -> ResolutionRequest {
    ResolutionRequest {
        offering: offering.parse().expect("valid"),
        surface: surface.parse().expect("valid"),
        operation: norte_types::InferenceOperation::Generation,
        conditions: Applicability::unrestricted(),
        as_of: "2026-06-01T00:00:00Z".parse().expect("valid"),
    }
}

#[test]
fn a_valid_dataset_resolves_its_offering() {
    let dir = dataset_dir("resolve-valid");
    valid_dataset(&dir);
    let registry = Registry::load(&dir).expect("loads");
    let outcome = resolve(
        &registry,
        &request("example-cloud/model-x", "example-cloud/chat"),
    )
    .expect("well formed");
    let ResolutionOutcome::Resolved(contract) = outcome else {
        panic!("expected a resolved contract, got {outcome:?}");
    };
    assert_eq!(contract.offering.as_str(), "example-cloud/model-x");
    assert_eq!(contract.surface.as_str(), "example-cloud/chat");
    assert_eq!(contract.contract.as_str(), "example-cloud/model-x-chat");
    assert_eq!(contract.model_id.as_str(), "model-x-2026-01-01");
    assert_eq!(contract.wire.as_str(), "example-chat");
    assert_eq!(
        contract
            .route
            .as_established()
            .map(icr::knowledge::Claim::value),
        Some(&"/chat/completions".to_owned())
    );
    assert_eq!(contract.quirks.len(), 1);
}

#[test]
fn resolution_is_deterministic() {
    let dir = dataset_dir("resolve-deterministic");
    valid_dataset(&dir);
    let registry = Registry::load(&dir).expect("loads");
    let first = resolve(
        &registry,
        &request("example-cloud/model-x", "example-cloud/chat"),
    )
    .expect("well formed");
    let second = resolve(
        &registry,
        &request("example-cloud/model-x", "example-cloud/chat"),
    )
    .expect("well formed");
    assert_eq!(first, second);
}

#[test]
fn an_unknown_offering_is_not_applicable() {
    let dir = dataset_dir("resolve-unknown");
    valid_dataset(&dir);
    let registry = Registry::load(&dir).expect("loads");
    let outcome = resolve(
        &registry,
        &request("example-cloud/missing", "example-cloud/chat"),
    )
    .expect("well formed");
    assert!(matches!(
        outcome,
        ResolutionOutcome::NotApplicable(NotApplicableReason::UnknownOffering { .. })
    ));
}

#[test]
fn an_unbound_surface_is_not_applicable() {
    let dir = dataset_dir("resolve-unbound");
    valid_dataset(&dir);
    let registry = Registry::load(&dir).expect("loads");
    let outcome = resolve(
        &registry,
        &request("example-cloud/model-x", "example-cloud/other"),
    )
    .expect("well formed");
    assert!(matches!(
        outcome,
        ResolutionOutcome::NotApplicable(NotApplicableReason::NoBinding { .. })
    ));
}

#[test]
fn a_time_outside_the_contract_applicability_is_not_applicable() {
    let dir = dataset_dir("resolve-time");
    valid_dataset(&dir);
    write(
        &dir,
        "contracts/example-cloud/model-x-chat.json",
        &restricted_contract(serde_json::json!({
            "validity": {
                "start": "2026-01-01T00:00:00Z",
                "end": "2026-03-01T00:00:00Z"
            }
        })),
    );
    let registry = Registry::load(&dir).expect("loads");
    let outcome = resolve(
        &registry,
        &request("example-cloud/model-x", "example-cloud/chat"),
    )
    .expect("well formed");
    assert!(matches!(
        outcome,
        ResolutionOutcome::NotApplicable(NotApplicableReason::OutsideApplicability { .. })
    ));
}

#[test]
fn a_requested_scope_wider_than_the_contract_is_not_applicable() {
    let dir = dataset_dir("resolve-scope");
    valid_dataset(&dir);
    write(
        &dir,
        "contracts/example-cloud/model-x-chat.json",
        &restricted_contract(serde_json::json!({ "region": "us-east" })),
    );
    let registry = Registry::load(&dir).expect("loads");
    let mut wider = request("example-cloud/model-x", "example-cloud/chat");
    wider.conditions.region = Some("eu-west".parse().expect("valid"));
    let outcome = resolve(&registry, &wider).expect("well formed");
    assert!(matches!(
        outcome,
        ResolutionOutcome::NotApplicable(NotApplicableReason::OutsideApplicability { .. })
    ));

    let mut narrower = request("example-cloud/model-x", "example-cloud/chat");
    narrower.conditions.region = Some("us-east".parse().expect("valid"));
    let outcome = resolve(&registry, &narrower).expect("well formed");
    assert!(matches!(outcome, ResolutionOutcome::Resolved(_)));
}

#[test]
fn an_unsupported_operation_is_not_applicable() {
    let dir = dataset_dir("resolve-operation");
    valid_dataset(&dir);
    let registry = Registry::load(&dir).expect("loads");
    let mut request = request("example-cloud/model-x", "example-cloud/chat");
    request.operation = norte_types::InferenceOperation::Embeddings;
    let outcome = resolve(&registry, &request).expect("well formed");
    assert!(matches!(
        outcome,
        ResolutionOutcome::NotApplicable(NotApplicableReason::UnsupportedOperation { .. })
    ));
}

#[test]
fn an_additional_provider_is_introduced_through_data_alone() {
    let dir = dataset_dir("resolve-second-provider");
    valid_dataset(&dir);
    // A second provider speaks the same wire; only records are added.
    write(
        &dir,
        "providers/other-cloud.json",
        &serde_json::json!({
            "id": "other-cloud",
            "name": "Other Cloud",
            "documentation": { "sources": [] },
            "lifecycle": { "state": "unknown" }
        }),
    );
    write(
        &dir,
        "surfaces/other-cloud/chat.json",
        &serde_json::json!({
            "id": "other-cloud/chat",
            "provider": "other-cloud",
            "wire": "example-chat",
            "base_url": { "state": "established", "value": "https://other.example.invalid/v1", "evidence": [common::evidence()] },
            "routes": {
                "inference": { "state": "established", "value": "/v1/chat", "evidence": [common::evidence()] }
            }
        }),
    );
    write(
        &dir,
        "offerings/other-cloud/model-y.json",
        &serde_json::json!({
            "id": "other-cloud/model-y",
            "provider": "other-cloud",
            "model": { "state": "unknown" },
            "bindings": [{
                "surface": "other-cloud/chat",
                "model_id": "model-y-1",
                "contract": "other-cloud/model-y-chat"
            }],
            "lifecycle": { "state": "unknown" }
        }),
    );
    write(
        &dir,
        "contracts/other-cloud/model-y-chat.json",
        &restricted_contract_owned(
            "other-cloud/model-y-chat",
            "other-cloud/chat",
            serde_json::json!({}),
        ),
    );

    let registry = Registry::load(&dir).expect("loads without code changes");
    let outcome = resolve(
        &registry,
        &request("other-cloud/model-y", "other-cloud/chat"),
    )
    .expect("well formed");
    let ResolutionOutcome::Resolved(contract) = outcome else {
        panic!("expected a resolved contract, got {outcome:?}");
    };
    assert_eq!(contract.model_id.as_str(), "model-y-1");
    assert_eq!(contract.wire.as_str(), "example-chat");
}

#[test]
fn the_same_model_through_two_providers_is_two_offerings() {
    let dir = dataset_dir("resolve-two-offerings");
    valid_dataset(&dir);
    write(
        &dir,
        "providers/other-cloud.json",
        &serde_json::json!({
            "id": "other-cloud",
            "name": "Other Cloud",
            "documentation": { "sources": [] },
            "lifecycle": { "state": "unknown" }
        }),
    );
    write(
        &dir,
        "surfaces/other-cloud/chat.json",
        &serde_json::json!({
            "id": "other-cloud/chat",
            "provider": "other-cloud",
            "wire": "example-chat",
            "base_url": { "state": "unknown" },
            "routes": {}
        }),
    );
    write(
        &dir,
        "offerings/other-cloud/model-x.json",
        &serde_json::json!({
            "id": "other-cloud/model-x",
            "provider": "other-cloud",
            "model": { "state": "established", "value": "example-lab/model-x", "evidence": [common::evidence()] },
            "bindings": [{
                "surface": "other-cloud/chat",
                "model_id": "mx",
                "contract": "other-cloud/model-x-chat"
            }],
            "lifecycle": { "state": "unknown" }
        }),
    );
    write(
        &dir,
        "contracts/other-cloud/model-x-chat.json",
        &restricted_contract_owned(
            "other-cloud/model-x-chat",
            "other-cloud/chat",
            serde_json::json!({}),
        ),
    );
    let registry = Registry::load(&dir).expect("loads");
    let first = resolve(
        &registry,
        &request("example-cloud/model-x", "example-cloud/chat"),
    )
    .expect("well formed");
    let second = resolve(
        &registry,
        &request("other-cloud/model-x", "other-cloud/chat"),
    )
    .expect("well formed");
    assert_ne!(
        first, second,
        "the same model through two providers differs"
    );
}

/// The shared fixture's contract with its applicability restricted.
fn restricted_contract(applicability: serde_json::Value) -> serde_json::Value {
    restricted_contract_owned(
        "example-cloud/model-x-chat",
        "example-cloud/chat",
        applicability,
    )
}

/// A contract for `id` on `surface`, with `applicability`.
fn restricted_contract_owned(
    id: &str,
    surface: &str,
    applicability: serde_json::Value,
) -> serde_json::Value {
    let dir = dataset_dir(&format!("contract-base-{}", std::process::id()));
    valid_dataset(&dir);
    let shared: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("contracts/example-cloud/model-x-chat.json"))
            .expect("reads"),
    )
    .expect("parses");
    let mut contract = shared;
    contract["id"] = serde_json::json!(id);
    contract["surface"] = serde_json::json!(surface);
    contract["applicability"] = applicability;
    contract["quirks"]["assertions"] = serde_json::json!([]);
    contract
}

#[test]
fn route_endpoints_reuse_norte_vocabulary() {
    assert_eq!(
        route_endpoint(norte_types::InferenceOperation::Generation),
        norte_types::Endpoint::Inference
    );
    assert_eq!(
        route_endpoint(norte_types::InferenceOperation::Embeddings),
        norte_types::Endpoint::Embedding
    );
    assert_eq!(
        route_endpoint(norte_types::InferenceOperation::CountTokens),
        norte_types::Endpoint::CountTokens
    );
}
