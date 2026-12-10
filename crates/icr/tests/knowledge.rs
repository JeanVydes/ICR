#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

//! The invariants of `Knowledge`, `Claim` and `DisputedClaim`, enforced by both
//! the constructors and deserialization.

use icr::{
    evidence::{EvidenceRef, EvidenceRefs, SourceLocator},
    identity::SourceRevisionId,
    knowledge::{Claim, Knowledge, KnowledgeError},
};

fn evidence(revision: &str) -> EvidenceRefs {
    let revision: SourceRevisionId = revision.parse().expect("valid revision id");
    EvidenceRefs::new([EvidenceRef::Source {
        revision,
        locator: SourceLocator::Section {
            heading: "Context limits".to_owned(),
        },
    }])
    .expect("non-empty")
}

fn claim(value: u32, revision: &str) -> Claim<u32> {
    Claim::new(value, evidence(revision))
}

#[test]
fn established_knowledge_round_trips_as_a_tagged_state() {
    let knowledge = Knowledge::Established(claim(131_072, "example/context-limits-r1"));
    let json = serde_json::to_value(&knowledge).expect("serializes");
    assert_eq!(json["state"], "established");
    assert_eq!(json["value"], 131_072);
    assert_eq!(json["evidence"][0]["kind"], "source");
    let parsed: Knowledge<u32> = serde_json::from_value(json).expect("deserializes");
    assert_eq!(parsed, knowledge);
}

#[test]
fn unknown_round_trips() {
    let knowledge: Knowledge<u32> = Knowledge::Unknown;
    let json = serde_json::to_value(&knowledge).expect("serializes");
    assert_eq!(json, serde_json::json!({ "state": "unknown" }));
    let parsed: Knowledge<u32> = serde_json::from_value(json).expect("deserializes");
    assert_eq!(parsed, Knowledge::Unknown);
}

#[test]
fn a_dispute_needs_two_distinct_values() {
    assert_eq!(
        Knowledge::disputed([claim(1, "example/a")]).expect_err("one value"),
        KnowledgeError::InsufficientAlternatives
    );
    assert_eq!(
        Knowledge::disputed([claim(1, "example/a"), claim(1, "example/b")]).expect_err("equal"),
        KnowledgeError::InsufficientAlternatives
    );
}

#[test]
fn identical_values_consolidate_their_evidence() {
    let knowledge = Knowledge::disputed([
        claim(1, "example/a"),
        claim(2, "example/b"),
        claim(1, "example/c"),
    ])
    .expect("two distinct values");
    let Knowledge::Disputed(dispute) = knowledge else {
        panic!("expected a dispute");
    };
    let alternatives = dispute.alternatives();
    assert_eq!(alternatives.len(), 2);
    assert_eq!(alternatives[0].value(), &1);
    assert_eq!(alternatives[0].evidence().len(), 2);
    assert_eq!(alternatives[1].value(), &2);
}

#[test]
fn a_dispute_is_independent_of_submission_order() {
    let forward = Knowledge::disputed([
        claim(2, "example/b"),
        claim(1, "example/a"),
        claim(1, "example/c"),
    ])
    .expect("valid");
    let backward = Knowledge::disputed([
        claim(1, "example/c"),
        claim(1, "example/a"),
        claim(2, "example/b"),
    ])
    .expect("valid");
    assert_eq!(forward, backward);
}

#[test]
fn deserialization_rejects_a_single_alternative() {
    let json = serde_json::json!({
        "state": "disputed",
        "alternatives": [
            { "value": 1, "evidence": [source("example/a")] }
        ]
    });
    assert!(serde_json::from_value::<Knowledge<u32>>(json).is_err());
}

#[test]
fn deserialization_rejects_equal_alternatives() {
    let json = serde_json::json!({
        "state": "disputed",
        "alternatives": [
            { "value": 1, "evidence": [source("example/a")] },
            { "value": 1, "evidence": [source("example/b")] }
        ]
    });
    assert!(serde_json::from_value::<Knowledge<u32>>(json).is_err());
}

#[test]
fn deserialization_rejects_empty_evidence() {
    let json = serde_json::json!({ "state": "established", "value": 1, "evidence": [] });
    assert!(serde_json::from_value::<Knowledge<u32>>(json).is_err());
}

#[test]
fn deserialization_rejects_unknown_fields() {
    let json = serde_json::json!({ "state": "unknown", "value": 1 });
    assert!(serde_json::from_value::<Knowledge<u32>>(json).is_err());
}

#[test]
fn knowledge_schema_requires_two_alternatives() {
    let schema = icr::schema::schema_value_for::<Knowledge<u32>>().expect("schema");
    let states: Vec<&serde_json::Value> =
        schema["oneOf"].as_array().expect("oneOf").iter().collect();
    assert_eq!(states.len(), 3);
    let disputed = states
        .iter()
        .find(|state| state["properties"]["state"]["const"] == "disputed")
        .expect("disputed state");
    assert_eq!(disputed["properties"]["alternatives"]["minItems"], 2);
}

#[test]
fn a_source_reference_is_a_displayed_dependency() {
    let reference = source("example/a");
    assert_eq!(reference["kind"], "source");
    assert_eq!(reference["revision"], "example/a");
    assert_eq!(reference["locator"]["kind"], "section");
}

fn source(revision: &str) -> serde_json::Value {
    serde_json::json!({
        "kind": "source",
        "revision": revision,
        "locator": { "kind": "section", "heading": "Context limits" }
    })
}
