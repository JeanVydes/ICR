//! Dataset loading and validation, over an illustrative dataset.
//!
//! The entities are fictitious and exist only to exercise the loader. Shared
//! fixtures live in `common`, so each test file stays focused.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use common::{dataset_dir, evidence, valid_dataset, write};

use icr::{Registry, registry::RegistryError};

mod common;

#[test]
fn a_disputed_model_reference_must_still_exist() {
    let dir = dataset_dir("disputed-model");
    valid_dataset(&dir);
    write(
        &dir,
        "offerings/example-cloud/model-x.json",
        &serde_json::json!({
            "id": "example-cloud/model-x",
            "provider": "example-cloud",
            "model": {
                "state": "disputed",
                "alternatives": [
                    { "value": "example-lab/model-x", "evidence": [evidence()] },
                    { "value": "example-lab/model-y", "evidence": [evidence()] }
                ]
            },
            "bindings": [{
                "surface": "example-cloud/chat",
                "model_id": "model-x-2026-01-01",
                "contract": "example-cloud/model-x-chat"
            }],
            "lifecycle": { "state": "unknown" }
        }),
    );
    let error = Registry::load(&dir).expect_err("fails");
    match error {
        RegistryError::MissingReference { to, .. } => {
            assert!(to.contains("example-lab/model-y"), "{to}");
        }
        other => panic!("expected a missing reference, got {other}"),
    }
}
