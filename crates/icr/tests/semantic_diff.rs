//! Semantic diffs: meaning, not text.
//!
//! A formatting-only change produces no change, entities are matched by identity
//! rather than position, and the same inputs always produce the same diff.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::{
    dataset_dir,
    diff::{changed, changes_from, only, registry, revision},
    valid_dataset,
};

use icr::{
    Registry,
    ledger::{SemanticChange, diff},
};

use serde_json::{Value, json};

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
    let value: Value = serde_json::from_str(&text).expect("parses");
    std::fs::write(&path, value.to_string()).expect("writes compactly");
    let left = Registry::load(&first).expect("loads");
    let right = Registry::load(&second).expect("loads");
    assert_eq!(left, right);
    let changes = diff(&left, &right, revision('a'), revision('b')).expect("diffs");
    assert!(changes.changes.is_empty(), "{:?}", changes.changes);
}

#[test]
fn a_value_change_is_reported_as_one() {
    let after = changed("diff-value", "providers/example-cloud.json", |provider| {
        provider["name"] = json!("Example Cloud Renamed");
    });
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::ValueChanged { target, before: Some(before), after: Some(after) }
                if target.address() == "providers/example-cloud/name"
                    && before == "\"Example Cloud\"" && after == "\"Example Cloud Renamed\""
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_entity_addition_is_reported() {
    let dir = dataset_dir("diff-entity");
    valid_dataset(&dir);
    common::write(
        &dir,
        "providers/other-cloud.json",
        &json!({
            "id": "other-cloud",
            "name": "Other Cloud",
            "documentation": { "sources": [] },
            "lifecycle": { "state": "unknown" }
        }),
    );
    let after = Registry::load(&dir).expect("loads");
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::EntityAdded { target }
                if target.address() == "providers/other-cloud"
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn inserting_a_record_does_not_renumber_later_ones() {
    let after = changed("diff-insert", "evidence.json", |evidence| {
        evidence["sources"]["aaa-cloud/docs"] = json!({
            "id": "aaa-cloud/docs",
            "publisher": { "name": "AAA Cloud" },
            "location": { "kind": "web", "url": "https://aaa.example.invalid/docs" }
        });
    });
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::EntityAdded { target }
                if target.address() == "evidence.sources/aaa-cloud/docs"
        ),
        "an insertion must be one addition: {:?}",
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
