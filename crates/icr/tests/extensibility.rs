//! Provider extensibility: new providers arrive as records, not code.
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
    resolution::{ResolutionOutcome, ResolutionRequest, resolve},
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
fn an_additional_provider_is_introduced_through_data_alone() {
    let dir = dataset_dir("resolve-second-provider");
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
    let contract = contract_for(
        &dir,
        "other-cloud/model-y-chat",
        "other-cloud/chat",
        "other-cloud",
        "model-y-1",
    );
    write(&dir, "contracts/other-cloud/model-y-chat.json", &contract);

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
    let contract = contract_for(
        &dir,
        "other-cloud/model-x-chat",
        "other-cloud/chat",
        "other-cloud",
        "mx",
    );
    write(&dir, "contracts/other-cloud/model-x-chat.json", &contract);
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

/// A contract for one provider/model/surface, sharing the fixture's wire description.
fn contract_for(
    dataset: &std::path::Path,
    id: &str,
    surface: &str,
    provider: &str,
    model_id: &str,
) -> serde_json::Value {
    let base = dataset_dir("contract-base");
    valid_dataset(&base);
    let mut contract: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(base.join("contracts/example-cloud/model-x-chat.json"))
            .expect("reads"),
    )
    .expect("parses");
    contract["id"] = serde_json::json!(id);
    contract["surface"] = serde_json::json!(surface);
    contract["applicability"] = serde_json::json!({});
    contract["quirks"]["assertions"] = serde_json::json!([]);
    let observation_id = format!("{provider}/fixture-probe");
    rewrite_observation_refs(&mut contract, &observation_id);
    let mut evidence = common::evidence_index();
    let mut observation = evidence
        .observations
        .get(&"example-cloud/probe-1".parse().expect("valid"))
        .cloned()
        .expect("fixture observation exists");
    observation.id = observation_id.parse().expect("valid observation id");
    observation.target.provider = provider.parse().expect("valid provider id");
    observation.target.surface = surface.parse().expect("valid surface id");
    observation.target.model_id = Some(model_id.parse().expect("valid model id"));
    evidence
        .observations
        .insert(observation.id.clone(), observation);
    write(
        dataset,
        "evidence.json",
        &serde_json::to_value(evidence).expect("serializes evidence"),
    );
    contract
}

fn rewrite_observation_refs(value: &mut serde_json::Value, observation_id: &str) {
    match value {
        serde_json::Value::Array(items) => {
            for item in items {
                rewrite_observation_refs(item, observation_id);
            }
        }
        serde_json::Value::Object(fields) => {
            if fields.get("kind").and_then(serde_json::Value::as_str) == Some("observation") {
                fields.insert(
                    "observation".to_owned(),
                    serde_json::Value::String(observation_id.to_owned()),
                );
            }
            for value in fields.values_mut() {
                rewrite_observation_refs(value, observation_id);
            }
        }
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => {}
    }
}
