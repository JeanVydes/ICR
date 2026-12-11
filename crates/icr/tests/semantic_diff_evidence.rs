//! Semantic diffs of evidence: references, sources, revisions and observations.
//!
//! An evidence-only change is never a value change, and an addition and a
//! removal that happen together are both reported.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::diff::{changed, changes_from, changes_to, only};

use icr::ledger::SemanticChange;

use serde_json::json;

#[test]
fn an_evidence_only_change_is_not_a_value_change() {
    let after = changed(
        "diff-evidence",
        "providers/example-cloud.json",
        |provider| {
            provider["lifecycle"]["evidence"] =
                json!([common::evidence(), common::observation_evidence()]);
        },
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::EvidenceAdded { target, evidence }
                if target.address() == "providers/example-cloud/lifecycle/evidence"
                    && evidence.contains("example-cloud/probe-1")
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn simultaneous_evidence_addition_and_removal_are_both_preserved() {
    let after = changed(
        "diff-evidence-both",
        "providers/example-cloud.json",
        |provider| {
            provider["lifecycle"]["evidence"] = json!([common::observation_evidence()]);
        },
    );
    let changes = changes_from(&after);
    assert_eq!(changes.changes.len(), 2, "{:?}", changes.changes);
    assert!(
        changes.changes.iter().any(|change| matches!(
            change,
            SemanticChange::EvidenceRemoved { target, evidence }
                if target.address() == "providers/example-cloud/lifecycle/evidence"
                    && evidence.contains("example-cloud/docs-r1")
        )),
        "{:?}",
        changes.changes
    );
    assert!(
        changes.changes.iter().any(|change| matches!(
            change,
            SemanticChange::EvidenceAdded { target, evidence }
                if target.address() == "providers/example-cloud/lifecycle/evidence"
                    && evidence.contains("example-cloud/probe-1")
        )),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_entity_removal_is_reported() {
    // An unreferenced source can be removed without leaving a dangling claim.
    let before = changed("diff-entity-removed", "evidence.json", |evidence| {
        evidence["sources"]["example-cloud/extra"] = json!({
            "id": "example-cloud/extra",
            "publisher": { "name": "Example Cloud" },
            "location": { "kind": "web", "url": "https://docs.example.invalid/extra" }
        });
    });
    let changes = changes_to(&before);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::EntityRemoved { target }
                if target.address() == "evidence.sources/example-cloud/extra"
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn a_source_creation_is_reported() {
    let after = changed("diff-source", "evidence.json", |evidence| {
        evidence["sources"]["example-cloud/changelog"] = json!({
            "id": "example-cloud/changelog",
            "publisher": { "name": "Example Cloud" },
            "location": { "kind": "web", "url": "https://docs.example.invalid/changelog" }
        });
    });
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::EntityAdded { target }
                if target.address() == "evidence.sources/example-cloud/changelog"
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn a_source_revision_creation_is_reported() {
    let after = changed("diff-revision", "evidence.json", |evidence| {
        evidence["revisions"]["example-cloud/docs-r2"] = json!({
            "id": "example-cloud/docs-r2",
            "source": "example-cloud/docs",
            "retrieved_at": "2026-02-02T03:04:05Z",
            "digest": "b".repeat(64),
            "effective_url": "https://docs.example.invalid/models"
        });
    });
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::EntityAdded { target }
                if target.address() == "evidence.revisions/example-cloud/docs-r2"
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn a_source_revision_change_is_reported() {
    let after = changed("diff-revision-change", "evidence.json", |evidence| {
        evidence["revisions"]["example-cloud/docs-r1"]["digest"] = json!("b".repeat(64));
    });
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::ValueChanged { target, before: Some(_), after: Some(after) }
                if target.address() == "evidence.revisions/example-cloud/docs-r1/digest"
                    && after.contains(&"b".repeat(64))
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_observation_assertion_outcome_change_is_reported() {
    // A second assertion is added with another outcome: changing the cited
    // assertion to a non-passing one would make the fixture's claims cite a
    // result that does not support them, which validation correctly rejects.
    let after = changed("diff-observation", "evidence.json", |evidence| {
        evidence["observations"]["example-cloud/probe-1"]["assertions"]
            .as_array_mut()
            .expect("assertions")
            .push(json!({ "id": "stream-framing", "outcome": { "result": "inconclusive", "reason": "stream ended early" } }));
    });
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::ObservationAssertionChanged { target, assertion, before, after }
                if target.address()
                    == "evidence.observations/example-cloud/probe-1/assertions/stream-framing"
                    && assertion == "stream-framing"
                    && before.is_none() && after.as_ref().is_some_and(|after| after.contains("inconclusive"))
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_alternative_evidence_change_names_the_alternative() {
    let after = changed(
        "diff-alternative-evidence",
        "offerings/example-cloud/model-x.json",
        |offering| {
            offering["lifecycle"]["alternatives"][0]["evidence"] =
                json!([common::evidence(), common::observation_evidence()]);
        },
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::EvidenceAdded { target, evidence }
                if target.address()
                    == "offerings/example-cloud/model-x/lifecycle/alternatives/\"active\"/evidence"
                    && evidence.contains("example-cloud/probe-1")
        ),
        "{:?}",
        changes.changes
    );
}
