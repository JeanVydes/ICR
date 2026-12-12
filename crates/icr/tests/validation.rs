//! Cross-entity validation: provider consistency between offerings and
//! surfaces, and per-surface bindings.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use std::collections::BTreeMap;

use common::records::{provider_record, surface_record};
use common::{dataset_dir, valid_dataset, write};

use icr::{Registry, evidence::EvidenceIndex, records::Offering, registry::RegistryError};

mod common;

#[test]
fn an_offering_cannot_bind_another_providers_surface() {
    let dir = dataset_dir("cross-provider");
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
    let offering: Offering = serde_json::from_value(serde_json::json!({
        "id": "example-cloud/model-x",
        "provider": "example-cloud",
        "model": { "state": "unknown" },
        "bindings": [{
            "surface": "other-cloud/chat",
            "model_id": "model-x",
            "contract": "example-cloud/model-x-chat"
        }],
        "lifecycle": { "state": "unknown" }
    }))
    .expect("parses");
    let error = Registry::validate(
        [(("example-cloud").parse().expect("valid"), provider_record())].into(),
        BTreeMap::new(),
        [(offering.id.clone(), offering)].into(),
        [(
            "other-cloud/chat".parse().expect("valid"),
            surface_record("other-cloud/chat", "other-cloud"),
        )]
        .into(),
        BTreeMap::new(),
        EvidenceIndex::default(),
    )
    .expect_err("fails");
    assert!(
        matches!(error, RegistryError::ProviderMismatch { .. }),
        "{error}"
    );
}

#[test]
fn a_duplicate_binding_is_rejected() {
    let dir = dataset_dir("duplicate-binding");
    valid_dataset(&dir);
    let offering: Offering = serde_json::from_value(serde_json::json!({
        "id": "example-cloud/model-x",
        "provider": "example-cloud",
        "model": { "state": "unknown" },
        "bindings": [
            { "surface": "example-cloud/chat", "model_id": "a", "contract": "example-cloud/a" },
            { "surface": "example-cloud/chat", "model_id": "b", "contract": "example-cloud/b" }
        ],
        "lifecycle": { "state": "unknown" }
    }))
    .expect("parses");
    let error = Registry::validate(
        [(("example-cloud").parse().expect("valid"), provider_record())].into(),
        BTreeMap::new(),
        [(offering.id.clone(), offering)].into(),
        [(
            "example-cloud/chat".parse().expect("valid"),
            surface_record("example-cloud/chat", "example-cloud"),
        )]
        .into(),
        BTreeMap::new(),
        EvidenceIndex::default(),
    )
    .expect_err("fails");
    assert!(
        matches!(error, RegistryError::DuplicateBinding { .. }),
        "{error}"
    );
}

#[test]
fn duplicate_exposed_operations_are_rejected() {
    let dir = dataset_dir("duplicate-exposed-operation");
    valid_dataset(&dir);
    let path = dir.join("contracts/example-cloud/model-x-chat.json");
    let mut contract: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("reads contract"))
            .expect("parses contract");
    contract["operations"] = serde_json::json!(["generation", "generation"]);
    std::fs::write(
        path,
        serde_json::to_vec(&contract).expect("serializes contract"),
    )
    .expect("writes contract");

    let error = Registry::load(&dir).expect_err("duplicate operation is ambiguous");
    assert!(
        matches!(
            error,
            RegistryError::DuplicateOperation {
                collection: "operations",
                ..
            }
        ),
        "{error}"
    );
}

#[test]
fn duplicate_wire_operations_are_rejected() {
    let dir = dataset_dir("duplicate-wire-operation");
    valid_dataset(&dir);
    let path = dir.join("contracts/example-cloud/model-x-chat.json");
    let mut contract: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("reads contract"))
            .expect("parses contract");
    let operation = contract["wire"]["operations"][0].clone();
    contract["wire"]["operations"] = serde_json::json!([operation.clone(), operation]);
    std::fs::write(
        path,
        serde_json::to_vec(&contract).expect("serializes contract"),
    )
    .expect("writes contract");

    let error = Registry::load(&dir).expect_err("duplicate operation is ambiguous");
    assert!(
        matches!(
            error,
            RegistryError::DuplicateOperation {
                collection: "wire.operations",
                ..
            }
        ),
        "{error}"
    );
}
