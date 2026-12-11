//! Semantic diffs of knowledge states.
//!
//! Each state transition is one change: a dispute is not field noise, and a
//! resolution is distinguished from a value change.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::diff::{changed, changes_from, changes_to, disputed_base_url, only, revision};

use icr::ledger::{SemanticChange, diff};

use serde_json::json;

#[test]
fn unknown_to_established_is_one_transition() {
    let before = changed(
        "diff-unknown-before",
        "surfaces/example-cloud/chat.json",
        |surface| surface["base_url"] = json!({ "state": "unknown" }),
    );
    let after = changed(
        "diff-unknown-after",
        "surfaces/example-cloud/chat.json",
        |surface| {
            surface["base_url"] = json!({
                "state": "established",
                "value": "https://api.example.invalid/v1",
                "evidence": [common::evidence()]
            });
        },
    );
    let changes = diff(&before, &after, revision('a'), revision('b')).expect("diffs");
    assert!(
        matches!(
            only(&changes),
            SemanticChange::UnknownToEstablished { target, value }
                if target.address() == "surfaces/example-cloud/chat/base_url"
                    && value.contains("api.example.invalid")
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn established_to_unknown_is_one_transition() {
    let after = changed(
        "diff-established-unknown",
        "surfaces/example-cloud/chat.json",
        |surface| surface["base_url"] = json!({ "state": "unknown" }),
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::EstablishedToUnknown { target, value }
                if target.address() == "surfaces/example-cloud/chat/base_url"
                    && value.contains("api.example.invalid")
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn established_to_disputed_is_one_transition_not_field_noise() {
    let after = changed(
        "diff-established-disputed",
        "surfaces/example-cloud/chat.json",
        |surface| {
            disputed_base_url(
                surface,
                &[
                    ("https://api.example.invalid/v1", common::evidence()),
                    (
                        "https://alt.example.invalid/v1",
                        common::observation_evidence(),
                    ),
                ],
            );
        },
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::EstablishedToDisputed { target, alternatives }
                if target.address() == "surfaces/example-cloud/chat/base_url"
                    && alternatives.len() == 2
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn disputed_to_established_is_a_resolution() {
    let before = changed(
        "diff-dispute-resolved",
        "surfaces/example-cloud/chat.json",
        |surface| {
            disputed_base_url(
                surface,
                &[
                    ("https://api.example.invalid/v1", common::evidence()),
                    (
                        "https://alt.example.invalid/v1",
                        common::observation_evidence(),
                    ),
                ],
            );
        },
    );
    let changes = changes_to(&before);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::DisputeResolved { target, value }
                if target.address() == "surfaces/example-cloud/chat/base_url"
                    && value == "\"https://api.example.invalid/v1\""
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn a_new_dispute_alternative_is_reported() {
    let after = changed(
        "diff-alternative-added",
        "offerings/example-cloud/model-x.json",
        |offering| {
            offering["lifecycle"]["alternatives"]
                .as_array_mut()
                .expect("array")
                .push(json!({ "value": "retired", "evidence": [common::evidence()] }));
        },
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::DisputeAlternativeAdded { target, alternative }
                if target.address() == "offerings/example-cloud/model-x/lifecycle"
                    && alternative == "\"retired\""
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn a_removed_dispute_alternative_is_reported() {
    // A dispute keeps at least two alternatives, so one is added to the
    // fixture and then removed again.
    let before = changed(
        "diff-alternative-removed",
        "offerings/example-cloud/model-x.json",
        |offering| {
            offering["lifecycle"]["alternatives"]
                .as_array_mut()
                .expect("array")
                .push(json!({ "value": "retired", "evidence": [common::evidence()] }));
        },
    );
    let changes = changes_to(&before);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::DisputeAlternativeRemoved { target, alternative }
                if target.address() == "offerings/example-cloud/model-x/lifecycle"
                    && alternative == "\"retired\""
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn an_established_claim_value_change_keeps_both_values() {
    let after = changed(
        "diff-claim-value",
        "surfaces/example-cloud/chat.json",
        |surface| surface["base_url"]["value"] = json!("https://api.example.invalid/v2"),
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::ClaimValueChanged { target, before, after }
                if target.address() == "surfaces/example-cloud/chat/base_url"
                    && before == "\"https://api.example.invalid/v1\""
                    && after == "\"https://api.example.invalid/v2\""
        ),
        "{:?}",
        changes.changes
    );
}

#[test]
fn a_lifecycle_change_is_reported() {
    let after = changed(
        "diff-lifecycle",
        "providers/example-cloud.json",
        |provider| {
            provider["lifecycle"]["value"] = json!("deprecated");
        },
    );
    let changes = changes_from(&after);
    assert!(
        matches!(
            only(&changes),
            SemanticChange::LifecycleChanged { target, .. }
                if target.address() == "providers/example-cloud/lifecycle"
        ),
        "{:?}",
        changes.changes
    );
}
