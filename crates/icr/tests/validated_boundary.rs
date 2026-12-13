//! Validated construction through public serialization boundaries.
//!
//! A derived `Deserialize` would let an invalid value in through JSON even when
//! its constructor refuses it. Each case below feeds an invalid document to the
//! public deserializer and asserts rejection, and a valid one and asserts
//! acceptance.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use icr::{
    Registry,
    evidence::{EvidenceRef, EvidenceRefs},
    identity::{ModelKey, RevisionId},
    integration::{PropertyPointer, ProposalId},
    ledger::RegistrySchemaVersion,
};

#[test]
fn an_invalid_registry_document_is_rejected() {
    // An offering that names absent entities is well typed but not a valid graph.
    let invalid = serde_json::json!({
        "providers": {},
        "models": {},
        "offerings": { "example-cloud/model-x": {
            "id": "example-cloud/model-x",
            "provider": "missing-provider",
            "model": { "state": "unknown" },
            "bindings": [
                { "surface": "missing/surface", "model_id": "x", "contract": "missing/contract" }
            ],
            "lifecycle": { "state": "unknown" }
        } },
        "surfaces": {},
        "contracts": {},
        "evidence": { "sources": {}, "revisions": {}, "observations": {} }
    });
    let error = serde_json::from_value::<Registry>(invalid).expect_err("rejected");
    assert!(error.to_string().contains("missing"), "{error}");
}

#[test]
fn a_valid_registry_document_round_trips() {
    let dir = common::dataset_dir("validated-boundary");
    common::valid_dataset(&dir);
    let registry = Registry::load(&dir).expect("loads");
    let document = serde_json::to_value(&registry).expect("serializes");
    let reparsed: Registry = serde_json::from_value(document).expect("validates on parse");
    assert_eq!(registry, reparsed);
}

#[test]
fn invalid_identifiers_are_rejected_when_deserialized() {
    assert!(serde_json::from_str::<ModelIdHolder>("\"../escape\"").is_err());
    assert!(serde_json::from_str::<ProposalId>("\"Bad Id\"").is_err());
    assert!(serde_json::from_str::<ProposalId>("\"example/ok\"").is_ok());
    assert!(serde_json::from_str::<RegistrySchemaVersion>("\"0.1\"").is_err());
    assert!(serde_json::from_str::<RegistrySchemaVersion>("\"0.1.0\"").is_ok());
    assert!(serde_json::from_str::<RevisionId>("\"not-hex\"").is_err());
}

#[test]
fn an_invalid_pointer_is_rejected_when_deserialized() {
    assert!(serde_json::from_str::<PropertyPointer>("\"no-leading-slash\"").is_err());
    assert!(serde_json::from_str::<PropertyPointer>("\"/a~2b\"").is_err());
    assert!(serde_json::from_str::<PropertyPointer>("\"/a~0b\"").is_ok());
}

#[test]
fn empty_evidence_is_rejected_when_deserialized() {
    assert!(serde_json::from_str::<EvidenceRefs>("[]").is_err());
    let one = serde_json::json!([{
        "kind": "source",
        "revision": "example-cloud/docs-r1",
        "locator": { "kind": "section", "heading": "Models" }
    }]);
    let refs: EvidenceRefs = serde_json::from_value(one).expect("accepted");
    assert_eq!(refs.len(), 1);
    let _ = serde_json::from_value::<EvidenceRef>(serde_json::json!({
        "kind": "source",
        "revision": "example-cloud/docs-r1",
        "locator": { "kind": "section", "heading": "Models" }
    }))
    .expect("a valid reference parses");
}

/// A holder so the identifier's own deserialization is exercised through a type.
#[derive(serde::Deserialize)]
struct ModelIdHolder {
    #[allow(dead_code, reason = "only its deserialization is under test")]
    key: ModelKey,
}
