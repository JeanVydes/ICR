//! Public quirk-category replacement behavior.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration fixtures may fail fast"
)]

mod common;

use icr::{
    evidence::EvidenceRefs,
    identity::SurfaceId,
    knowledge::{Applicability, Claim},
    records::{QuirkAssertion, QuirkCategory, effective_for, effective_for_excluding},
};
use norte::InferenceOperation;
use norte_types::{Quirk, StreamFraming};
use std::collections::BTreeSet;

#[test]
fn legacy_numeric_category_and_semantic_category_are_both_available() {
    let quirk = Quirk::StreamFraming(StreamFraming::Sse);

    assert_eq!(icr::records::quirk_category(&quirk), Some(14));
    assert_eq!(
        icr::records::semantic_quirk_category(&quirk),
        Some(QuirkCategory::StreamFraming)
    );
}

#[test]
fn an_explicitly_replaced_category_does_not_inherit_disputed_evidence() {
    let evidence: EvidenceRefs = serde_json::from_value(serde_json::Value::Array(vec![
        common::observation_evidence(),
    ]))
    .expect("evidence");
    let surface: SurfaceId = "example-cloud/chat".parse().expect("surface");
    let scope = Applicability::unrestricted();
    let assertions = [
        QuirkAssertion {
            surface: surface.clone(),
            operation: Some(InferenceOperation::Generation),
            scope: scope.clone(),
            deviation: Claim::new(Quirk::StreamFraming(StreamFraming::Sse), evidence.clone()),
        },
        QuirkAssertion {
            surface,
            operation: Some(InferenceOperation::Generation),
            scope: scope.clone(),
            deviation: Claim::new(Quirk::StreamFraming(StreamFraming::Ndjson), evidence),
        },
    ];
    let as_of: jiff::Timestamp = "2026-01-01T00:00:00Z".parse().expect("timestamp");

    assert!(effective_for(&assertions, &scope, &as_of).is_err());
    let effective = effective_for_excluding(
        &assertions,
        &scope,
        &as_of,
        &BTreeSet::from([QuirkCategory::StreamFraming]),
    )
    .expect("replacement removes the disputed category");
    assert!(effective.is_empty());
}
