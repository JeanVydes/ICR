//! Overlapping mutation targets, through the public boundary.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::integration::integrate_now;
use common::{dataset_dir, valid_dataset};
use icr::{
    Registry,
    integration::{
        EntityRef, ExpectedState, IntegrationError, Mutation, OverlapKind, PROPOSAL_SCHEMA_VERSION,
        PropertyPointer, PropertyRef, Proposal, ProposalOrigin, ProposalPayload, ProposedChange,
        overlaps,
    },
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("overlap");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// A change at `pointer` setting a JSON value.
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

/// A proposal with `changes`.
fn proposal(changes: Vec<ProposedChange>) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/overlap-1".parse().expect("valid"),
        base: "a".repeat(40).parse().expect("valid"),
        origin: ProposalOrigin::Contributor {
            contributor: "auditor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes,
    }
}

#[test]
fn a_parent_and_its_child_overlap() {
    let found = overlaps(&[
        change("/documentation", serde_json::json!({ "sources": [] })),
        change("/documentation/sources", serde_json::json!([])),
    ]);
    assert_eq!(found.len(), 1);
    assert_eq!(found.first().expect("one").kind, OverlapKind::Nested);
}

#[test]
fn the_same_segments_are_identical_however_they_were_written() {
    // Two pointers with equal segments are one target, whatever their text.
    let first = change("/documentation/sources", serde_json::json!([]));
    let second = change("/documentation/sources", serde_json::json!("x"));
    let found = overlaps(&[first, second]);
    assert_eq!(found.len(), 1);
    assert_eq!(found.first().expect("one").kind, OverlapKind::Identical);
}

#[test]
fn one_unescaping_pass_is_applied() {
    // `~01` decodes to `~0` followed by a literal `1`, so the segment text is
    // `documentation~01sources`; a single pass never turns it into `/`.
    let pointer = PropertyPointer::parse("/documentation~001sources").expect("valid");
    assert_eq!(
        pointer.segments(),
        vec!["documentation~01sources".to_owned()]
    );
}

#[test]
fn the_root_contains_every_pointer_but_is_not_the_same_as_an_empty_key() {
    let root = change("", serde_json::json!({}));
    let empty_key = change("/", serde_json::json!({}));
    let found = overlaps(&[root, empty_key]);
    assert_eq!(found.first().expect("one").kind, OverlapKind::Nested);
}

#[test]
fn independent_targets_do_not_overlap() {
    let found = overlaps(&[
        change("/name", serde_json::json!("a")),
        change("/website", serde_json::json!("https://a.invalid")),
    ]);
    assert_eq!(found, Vec::new());
}

#[test]
fn a_removal_shifts_the_indices_after_it() {
    let remove = ProposedChange {
        target: PropertyRef::new(
            EntityRef::Provider("example-cloud".parse().expect("valid")),
            PropertyPointer::parse("/documentation/sources/0").expect("valid"),
        ),
        expected: ExpectedState::Absent,
        mutation: Mutation::Remove,
    };
    let later = change("/documentation/sources/1", serde_json::json!("x"));
    let found = overlaps(&[remove, later]);
    assert_eq!(found.first().expect("one").kind, OverlapKind::IndexShifting);
}

#[test]
fn an_overlapping_proposal_is_rejected_before_any_write() {
    let registry = registry();
    let error = integrate_now(
        &registry,
        &proposal(vec![
            change("/documentation", serde_json::json!({ "sources": [] })),
            change("/documentation/sources", serde_json::json!([])),
        ]),
    )
    .expect_err("refused");
    assert!(
        matches!(error, IntegrationError::OverlappingTargets { .. }),
        "{error}"
    );
}

#[test]
fn the_verdict_does_not_depend_on_change_order() {
    let first = change("/name", serde_json::json!("a"));
    let second = change("/website", serde_json::json!("https://a.invalid"));
    let parent = change("/documentation", serde_json::json!({}));
    let child = change("/documentation/sources", serde_json::json!([]));
    assert_eq!(
        overlaps(&[first.clone(), second.clone()]),
        overlaps(&[second, first])
    );
    // The overlapping pair is the same whichever order it is written in;
    // only its position in the report follows the input.
    let forward = overlaps(&[parent.clone(), child.clone()]);
    let backward = overlaps(&[child, parent]);
    assert_eq!(forward.len(), 1);
    assert_eq!(backward.len(), 1);
    assert_eq!(
        forward.first().expect("one").kind,
        backward.first().expect("one").kind
    );
}
