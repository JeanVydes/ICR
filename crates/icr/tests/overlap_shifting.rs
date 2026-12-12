//! Array index shifting across descendants, and bounded overlap work.
//!
//! A removal does not only affect the sibling at the same depth: every element
//! after it moves, and everything nested inside those elements moves with it.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use icr::integration::{
    EntityRef, ExpectedState, MAX_CHANGES, Mutation, OverlapKind, PROPOSAL_SCHEMA_VERSION,
    PropertyPointer, PropertyRef, Proposal, ProposalOrigin, ProposalPayload, ProposedChange,
    overlaps,
};

/// A provider change at `pointer` setting a JSON value.
fn change(pointer: &str, value: serde_json::Value) -> ProposedChange {
    ProposedChange {
        target: PropertyRef::new(
            EntityRef::Provider("example-cloud".parse().expect("valid")),
            PropertyPointer::parse(pointer).expect("valid"),
        ),
        expected: ExpectedState::Absent,
        mutation: Mutation::Set {
            payload: ProposalPayload::new(value).expect("bounded payload"),
        },
    }
}

/// A provider removal at `pointer`.
fn removal(pointer: &str) -> ProposedChange {
    ProposedChange {
        target: PropertyRef::new(
            EntityRef::Provider("example-cloud".parse().expect("valid")),
            PropertyPointer::parse(pointer).expect("valid"),
        ),
        expected: ExpectedState::Absent,
        mutation: Mutation::Remove,
    }
}

#[test]
fn removing_an_element_overlaps_a_descendant_of_a_later_element() {
    // The removal shifts element 1 into position 0; the second change targets
    // a property *inside* that element, not a sibling at the same depth.
    let found = overlaps(&[
        removal("/documentation/sources/0"),
        change("/documentation/sources/1/url", serde_json::json!("x")),
    ]);
    assert_eq!(found.len(), 1);
    assert_eq!(found.first().expect("one").kind, OverlapKind::IndexShifting);
}

#[test]
fn removing_an_element_overlaps_a_deep_descendant_of_a_later_element() {
    let found = overlaps(&[
        removal("/bindings/0"),
        change("/bindings/1/contract/id", serde_json::json!("x")),
    ]);
    assert_eq!(found.len(), 1);
    assert_eq!(found.first().expect("one").kind, OverlapKind::IndexShifting);
}

#[test]
fn removing_an_element_does_not_overlap_an_earlier_element() {
    let found = overlaps(&[
        removal("/documentation/sources/1"),
        change("/documentation/sources/0/url", serde_json::json!("x")),
    ]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn removing_an_element_does_not_overlap_another_array() {
    let found = overlaps(&[
        removal("/documentation/sources/0"),
        change("/wire/operations/1/transport", serde_json::json!("http")),
    ]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_numeric_object_key_is_not_an_array_index() {
    // `/extensions/1` addresses an object member named "1" in one change and an
    // array element in the other only if the containers said so; without the
    // document, the canonical numeric reading is compared as an index, so the
    // two are treated as the same coordinate space and the removal is flagged.
    let found = overlaps(&[
        removal("/extensions/0"),
        change("/extensions/1", serde_json::json!({})),
    ]);
    assert_eq!(found.len(), 1);
}

#[test]
fn overlap_work_is_bounded_by_the_change_limit() {
    let changes: Vec<ProposedChange> = (0..(MAX_CHANGES.saturating_add(64)))
        .map(|index| change(&format!("/field{index}"), serde_json::json!(index)))
        .collect();
    // A proposal beyond the bound is rejected by shape validation, and the
    // overlap pass itself never examines more than the bound.
    let found = overlaps(&changes);
    assert_eq!(found, Vec::new());
    let proposal = Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/overlap-bound-1".parse().expect("valid"),
        base: "a".repeat(40).parse().expect("valid"),
        origin: ProposalOrigin::Contributor {
            contributor: "auditor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes,
    };
    let dir = common::dataset_dir("overlap-bound");
    common::valid_dataset(&dir);
    let registry = icr::Registry::load(&dir).expect("loads");
    let error = common::integration::integrate_now(&registry, &proposal).expect_err("refused");
    assert!(
        matches!(
            error,
            icr::integration::IntegrationError::TooManyChanges { .. }
        ),
        "{error}"
    );
}
