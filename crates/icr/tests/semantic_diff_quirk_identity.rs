//! Quirk assertion identity: assertions sharing a surface and operation are
//! still distinct when their scope or category differs.
//!
//! The diff must never let one assertion hide another, and it must not report a
//! change when only the array order of equivalent assertions changed.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::diff::{changed, changes_from, only};
use icr::ledger::SemanticChange;
use serde_json::json;

/// The fixture contract with two assertions of one operation under distinct
/// regions, so both are valid and both are semantically different.
fn two_scoped_assertions(name: &str) -> icr::Registry {
    changed(
        name,
        "contracts/example-cloud/model-x-chat.json",
        |contract| {
            contract["quirks"]["assertions"] = json!([
                {
                    "surface": "example-cloud/chat",
                    "operation": "generation",
                    "scope": { "region": "eu-west", "validity": {} },
                    "deviation": { "value": { "stream_framing": "sse" }, "evidence": [common::observation_evidence()] }
                },
                {
                    "surface": "example-cloud/chat",
                    "operation": "generation",
                    "scope": { "region": "us-east", "validity": {} },
                    "deviation": { "value": { "stream_framing": "ndjson" }, "evidence": [common::observation_evidence()] }
                }
            ]);
        },
    )
}

#[test]
fn removing_one_of_two_assertions_of_one_operation_is_reported() {
    // Build the two-assertion contract, then the same with the first removed.
    let both = two_scoped_assertions("quirk-identity-both");
    let dir = common::dataset_dir("quirk-identity-one");
    common::valid_dataset(&dir);
    let after = changed_sharing(&dir, &both);
    let changes = common::diff::changes_between(&both, &after);
    assert_eq!(
        changes.changes.len(),
        1,
        "exactly the removed assertion is reported: {:?}",
        changes.changes
    );
    assert!(
        matches!(
            only(&changes),
            SemanticChange::ValueChanged { after: None, .. }
        ),
        "{:?}",
        changes.changes
    );
}

/// The same registry with the first quirk assertion removed.
fn changed_sharing(dir: &std::path::Path, both: &icr::Registry) -> icr::Registry {
    let mut document = serde_json::to_value(both).expect("serializes");
    let assertions = document["contracts"]["example-cloud/model-x-chat"]["quirks"]["assertions"]
        .as_array_mut()
        .expect("assertions");
    assertions.remove(0);
    std::fs::write(
        dir.join("contracts/example-cloud/model-x-chat.json"),
        serde_json::to_vec_pretty(&document["contracts"]["example-cloud/model-x-chat"])
            .expect("serializes"),
    )
    .expect("writes");
    icr::Registry::load(dir).expect("loads")
}

#[test]
fn reordering_equivalent_assertions_reports_no_change() {
    let before = two_scoped_assertions("quirk-order-before");
    let dir = common::dataset_dir("quirk-order-after");
    common::valid_dataset(&dir);
    let mut document = serde_json::to_value(&before).expect("serializes");
    let assertions = document["contracts"]["example-cloud/model-x-chat"]["quirks"]["assertions"]
        .as_array_mut()
        .expect("assertions");
    assertions.reverse();
    std::fs::write(
        dir.join("contracts/example-cloud/model-x-chat.json"),
        serde_json::to_vec_pretty(&document["contracts"]["example-cloud/model-x-chat"])
            .expect("serializes"),
    )
    .expect("writes");
    let after = icr::Registry::load(&dir).expect("loads");
    let changes = common::diff::changes_between(&before, &after);
    assert_eq!(changes.changes, Vec::new());
}

#[test]
fn a_scope_change_is_reported_on_the_assertion_address() {
    let before = two_scoped_assertions("quirk-scope-before");
    let dir = common::dataset_dir("quirk-scope-after");
    common::valid_dataset(&dir);
    let mut document = serde_json::to_value(&before).expect("serializes");
    document["contracts"]["example-cloud/model-x-chat"]["quirks"]["assertions"][0]["scope"]["region"] =
        json!("ap-south");
    std::fs::write(
        dir.join("contracts/example-cloud/model-x-chat.json"),
        serde_json::to_vec_pretty(&document["contracts"]["example-cloud/model-x-chat"])
            .expect("serializes"),
    )
    .expect("writes");
    let after = icr::Registry::load(&dir).expect("loads");
    let changes = common::diff::changes_between(&before, &after);
    // The scope is part of the assertion's identity, so a moved assertion is
    // one removal and one addition, each on its own address: no assertion is
    // silently overwritten by another sharing its operation.
    assert_eq!(changes.changes.len(), 2, "{:?}", changes.changes);
    let addresses: Vec<String> = changes
        .changes
        .iter()
        .map(|change| match change {
            SemanticChange::ValueChanged { target, .. } => target.address(),
            other => panic!("unexpected change: {other:?}"),
        })
        .collect();
    assert!(addresses.iter().any(|address| address.contains("ap-south")));
    assert!(addresses.iter().any(|address| address.contains("eu-west")));
}

#[test]
fn the_fixture_contract_itself_has_one_assertion() {
    let registry = common::diff::registry();
    let changes = changes_from(&registry);
    assert_eq!(changes.changes, Vec::new());
}
