//! Semantic diffs of contracts: applicability, operations and wire support.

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

#[test]
fn an_applicability_change_is_reported() {
    let after = changed(
        "diff-applicability",
        "contracts/example-cloud/model-x-chat.json",
        |contract| contract["applicability"] = json!({ "region": "eu-west" }),
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::ApplicabilityChanged { target, before, after }
                if target.address() == "contracts/example-cloud/model-x-chat/applicability"
                    && before.contains("null")
                    && after.contains("eu-west")
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn a_validity_change_is_reported_separately_from_applicability() {
    let after = changed(
        "diff-validity",
        "contracts/example-cloud/model-x-chat.json",
        |contract| {
            contract["applicability"] = json!({ "validity": { "start": "2026-01-01T00:00:00Z" } });
        },
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::ValidityChanged { target, before, after }
                if target.address() == "contracts/example-cloud/model-x-chat/applicability/validity"
                    && before == "{}"
                    && after.contains("2026-01-01")
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_operation_added_to_a_contract_is_reported() {
    let after = changed(
        "diff-operation",
        "contracts/example-cloud/model-x-chat.json",
        |contract| {
            contract["operations"] = json!(["generation", "embeddings"]);
            let generation = contract["wire"]["operations"][0].clone();
            let mut embeddings = generation.clone();
            embeddings["operation"] = json!("embeddings");
            contract["wire"]["operations"] = json!([generation, embeddings]);
        },
    );
    let changes = changes_from(&after);
    // Adding an operation changes both what the contract exposes and what its
    // wire describes; both are reported, under their own addresses.
    assert_eq!(changes.changes.len(), 2, "{:?}", changes.changes);
    assert!(
        changes.changes.iter().any(|change| matches!(
            change,
            SemanticChange::OperationSupportChanged { target, operation, supported }
                if target.address() == "contracts/example-cloud/model-x-chat/operations"
                    && operation == "embeddings" && *supported
        )),
        "{:?}",
        changes.changes
    );
    assert!(
        changes.changes.iter().any(|change| matches!(
            change,
            SemanticChange::WireSupportChanged { target, .. }
                if target.address()
                    == "contracts/example-cloud/model-x-chat/wire/operations/embeddings"
        )),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_execution_mode_added_to_a_wire_operation_is_reported() {
    let after = changed(
        "diff-wire",
        "contracts/example-cloud/model-x-chat.json",
        |contract| {
            contract["wire"]["operations"][0]["execution"]
                .as_array_mut()
                .expect("array")
                .push(json!({
                    "state": "established",
                    "value": { "mode": "duplex" },
                    "evidence": [common::evidence()]
                }));
        },
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::WireSupportChanged { target, before: None, after: Some(after) }
                if target.address()
                    == "contracts/example-cloud/model-x-chat/wire/operations/generation/execution/duplex"
                    && after.contains("duplex")
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_output_mode_claim_changes_only_its_own_canonical_path() {
    let after = changed(
        "diff-structured-output-preview",
        "contracts/example-cloud/model-x-chat.json",
        |contract| {
            contract["generation"]["structured_outputs"] = json!({
                "json_schema": {"state":"established","value":"preview","evidence":[common::evidence()]}
            });
        },
    );
    let changes = changes_from(&after);
    assert!(
        matches!(only(&changes), SemanticChange::ValueChanged {target,..}
        if target.address() == "contracts/example-cloud/model-x-chat/generation/structured_outputs/json_schema")
    );
}
