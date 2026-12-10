//! Semantic diffs: meaning, not text.
//!
//! A formatting-only change produces no change; an evidence-only change is not
//! a value change; a value change is reported as one.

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
    ledger::{SemanticChange, diff},
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("diff");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// A revision identifier for tests.
fn revision(byte: char) -> icr::identity::RevisionId {
    std::iter::repeat_n(byte, 40)
        .collect::<String>()
        .parse()
        .expect("valid")
}

#[test]
fn identical_registries_have_no_semantic_changes() {
    let registry = registry();
    let changes = diff(&registry, &registry, revision('a'), revision('b')).expect("diffs");
    assert!(changes.changes.is_empty(), "{:?}", changes.changes);
}

#[test]
fn a_formatting_only_difference_is_not_a_change() {
    // The same records written with different whitespace load equal.
    let first = dataset_dir("diff-format-a");
    valid_dataset(&first);
    let second = dataset_dir("diff-format-b");
    valid_dataset(&second);
    let path = second.join("providers/example-cloud.json");
    let text = std::fs::read_to_string(&path).expect("reads");
    let value: serde_json::Value = serde_json::from_str(&text).expect("parses");
    std::fs::write(&path, value.to_string()).expect("writes compactly");
    let left = Registry::load(&first).expect("loads");
    let right = Registry::load(&second).expect("loads");
    assert_eq!(left, right);
    let changes = diff(&left, &right, revision('a'), revision('b')).expect("diffs");
    assert!(changes.changes.is_empty(), "{:?}", changes.changes);
}

#[test]
fn a_value_change_is_reported_as_one() {
    let before = registry();
    let dir = dataset_dir("diff-value");
    valid_dataset(&dir);
    common::write(
        &dir,
        "providers/example-cloud.json",
        &serde_json::json!({
            "id": "example-cloud",
            "name": "Example Cloud Renamed",
            "website": "https://example.invalid",
            "documentation": { "sources": ["example-cloud/docs"] },
            "lifecycle": { "state": "established", "value": "active", "evidence": [common::evidence()] }
        }),
    );
    let after = Registry::load(&dir).expect("loads");
    let changes = diff(&before, &after, revision('a'), revision('b')).expect("diffs");
    assert_eq!(changes.changes.len(), 1, "{:?}", changes.changes);
    assert!(
        matches!(
            changes.changes.first(),
            Some(SemanticChange::ValueChanged { target, before, after })
                if target == "providers/example-cloud/name"
                    && before.contains("Example Cloud\"") && after.contains("Renamed")
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_evidence_only_change_is_not_a_value_change() {
    let before = registry();
    let dir = dataset_dir("diff-evidence");
    valid_dataset(&dir);
    common::write(
        &dir,
        "providers/example-cloud.json",
        &serde_json::json!({
            "id": "example-cloud",
            "name": "Example Cloud",
            "website": "https://example.invalid",
            "documentation": { "sources": ["example-cloud/docs"] },
            "lifecycle": {
                "state": "established",
                "value": "active",
                "evidence": [common::evidence(), common::observation_evidence()]
            }
        }),
    );
    let after = Registry::load(&dir).expect("loads");
    let changes = diff(&before, &after, revision('a'), revision('b')).expect("diffs");
    assert_eq!(changes.changes.len(), 1, "{:?}", changes.changes);
    assert!(
        matches!(
            changes.changes.first(),
            Some(SemanticChange::EvidenceAdded { target, added })
                if target == "providers/example-cloud/lifecycle/evidence" && *added == 1
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_entity_addition_is_reported() {
    let before = registry();
    let dir = dataset_dir("diff-entity");
    valid_dataset(&dir);
    common::write(
        &dir,
        "providers/other-cloud.json",
        &serde_json::json!({
            "id": "other-cloud",
            "name": "Other Cloud",
            "documentation": { "sources": [] },
            "lifecycle": { "state": "unknown" }
        }),
    );
    let after = Registry::load(&dir).expect("loads");
    let changes = diff(&before, &after, revision('a'), revision('b')).expect("diffs");
    assert!(
        changes
            .changes
            .iter()
            .any(|change| matches!(change, SemanticChange::EntityAdded { target } if target == "providers/other-cloud")),
        "{:?}",
        changes.changes
    );
}

#[test]
fn the_same_inputs_produce_the_same_diff() {
    let before = registry();
    let dir = dataset_dir("diff-deterministic");
    valid_dataset(&dir);
    let after = Registry::load(&dir).expect("loads");
    let first = diff(&before, &after, revision('a'), revision('b')).expect("diffs");
    let second = diff(&before, &after, revision('a'), revision('b')).expect("diffs");
    assert_eq!(first, second);
}
