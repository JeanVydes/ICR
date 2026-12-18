//! Resolution stability behavior under future-scoped assertions.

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
    knowledge::Applicability,
    resolution::{ResolutionOutcome, ResolutionRequest, resolve},
};

fn request(offering: &str, surface: &str) -> ResolutionRequest {
    ResolutionRequest {
        offering: offering.parse().expect("valid"),
        surface: surface.parse().expect("valid"),
        operation: norte::InferenceOperation::Generation,
        conditions: Applicability::unrestricted(),
        as_of: "2026-06-01T00:00:00Z".parse().expect("valid"),
    }
}

#[test]
fn a_future_inactive_assertion_bounds_stability() {
    let dir = dataset_dir("resolve-future-stability");
    valid_dataset(&dir);
    // This assertion becomes applicable later and therefore bounds stability.
    let path = dir.join("contracts/example-cloud/model-x-chat.json");
    let mut contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("reads")).expect("json");
    contract["quirks"]["assertions"]
        .as_array_mut()
        .expect("quirk assertions")
        .push(serde_json::json!({
            "surface": "example-cloud/chat",
            "operation": "generation",
            "scope": { "validity": { "start": "2026-07-01T00:00:00Z" } },
            "deviation": {
                "value": "no_seed",
                "evidence": [common::evidence()]
            }
        }));
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&contract).expect("json"),
    )
    .expect("writes");

    let registry = Registry::load(&dir).expect("loads");
    let request = request("example-cloud/model-x", "example-cloud/chat");
    let outcome = resolve(&registry, &request).expect("well formed");
    let ResolutionOutcome::Resolved(resolved) = outcome else {
        panic!("expected resolved outcome");
    };
    assert_eq!(
        resolved.stable_until(&registry, &request.conditions, &request.as_of),
        Some("2026-07-01T00:00:00Z".parse().expect("valid"))
    );
}
