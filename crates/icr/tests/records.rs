//! Deterministic loading, identifier validation and record semantics.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use common::records::provider_record;
use common::{dataset_dir, evidence, valid_dataset, write};

use icr::{
    Registry,
    identity::{ModelKey, OfferingId, SourceId, SourceRevisionId, SurfaceId},
    knowledge::{Claim, Knowledge, Lifecycle},
    records::{Offering, OfferingBinding},
    registry::RegistryError,
};

mod common;

#[test]
fn ordering_of_records_on_disk_does_not_matter() {
    let left = dataset_dir("order-left");
    let right = dataset_dir("order-right");
    valid_dataset(&left);
    valid_dataset(&right);
    let left = Registry::load(&left).expect("loads");
    let right = Registry::load(&right).expect("loads");
    assert_eq!(left, right);
}

#[test]
fn identifiers_are_validated_while_loading() {
    let dir = dataset_dir("invalid-id");
    valid_dataset(&dir);
    write(
        &dir,
        "surfaces/example-cloud/chat.json",
        &serde_json::json!({
            "id": "../traversal",
            "provider": "example-cloud",
            "wire": "example-chat",
            "base_url": { "state": "unknown" },
            "routes": {}
        }),
    );
    let error = Registry::load(&dir).expect_err("fails");
    assert!(matches!(error, RegistryError::Malformed { .. }), "{error}");
}

#[test]
fn established_lifecycle_parses_from_a_tagged_state() {
    let provider = provider_record();
    assert_eq!(provider.lifecycle, Knowledge::Unknown);
    let established: Knowledge<Lifecycle> = serde_json::from_value(serde_json::json!({
        "state": "established",
        "value": "preview",
        "evidence": [evidence()]
    }))
    .expect("parses");
    assert!(matches!(established, Knowledge::Established(Claim { .. })));
}

#[test]
fn model_keys_and_surface_ids_remain_distinct_types() {
    let model: ModelKey = "example-lab/model-x".parse().expect("valid");
    let surface: SurfaceId = "example-cloud/chat".parse().expect("valid");
    let offering: OfferingId = "example-cloud/model-x".parse().expect("valid");
    assert_ne!(model.as_str(), surface.as_str());
    assert_ne!(surface.as_str(), offering.as_str());
    let _: SourceId = "example-cloud/docs".parse().expect("valid");
    let _: SourceRevisionId = "example-cloud/docs-r1".parse().expect("valid");
}

#[test]
fn bindings_remain_per_surface() {
    let offering: Offering = serde_json::from_value(serde_json::json!({
        "id": "example-cloud/model-x",
        "provider": "example-cloud",
        "model": { "state": "unknown" },
        "bindings": [
            { "surface": "example-cloud/chat", "model_id": "model-x", "contract": "example-cloud/a" },
            { "surface": "example-cloud/responses", "model_id": "mx-2", "contract": "example-cloud/b" }
        ],
        "lifecycle": { "state": "unknown" }
    }))
    .expect("parses");
    let model_ids: Vec<&norte_core::ModelId> = offering
        .bindings
        .iter()
        .map(|binding: &OfferingBinding| &binding.model_id)
        .collect();
    assert_eq!(model_ids.len(), 2);
    assert_ne!(model_ids[0].as_str(), model_ids[1].as_str());
}
