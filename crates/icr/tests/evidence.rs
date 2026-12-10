//! Evidence integrity: every cited reference must exist in the validated
//! Registry, and observations keep their scope and outcomes.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::{dataset_dir, valid_dataset, write};
use icr::{Registry, registry::RegistryError};

#[test]
fn an_unknown_source_revision_is_rejected() {
    let dir = dataset_dir("unknown-revision");
    valid_dataset(&dir);
    write(
        &dir,
        "providers/example-cloud.json",
        &serde_json::json!({
            "id": "example-cloud",
            "name": "Example Cloud",
            "documentation": { "sources": [] },
            "lifecycle": {
                "state": "established",
                "value": "active",
                "evidence": [{
                    "kind": "source",
                    "revision": "example-cloud/missing-r9",
                    "locator": { "kind": "section", "heading": "Models" }
                }]
            }
        }),
    );
    let error = Registry::load(&dir).expect_err("fails");
    match error {
        RegistryError::MissingEvidence { to, .. } => {
            assert!(to.contains("example-cloud/missing-r9"), "{to}");
        }
        other => panic!("expected missing evidence, got {other}"),
    }
}

#[test]
fn an_unknown_observation_assertion_is_rejected() {
    let dir = dataset_dir("unknown-assertion");
    valid_dataset(&dir);
    write(
        &dir,
        "models/example-lab/model-x.json",
        &serde_json::json!({
            "key": "example-lab/model-x",
            "name": "Model X",
            "lifecycle": {
                "state": "established",
                "value": "active",
                "evidence": [{
                    "kind": "observation",
                    "observation": "example-cloud/probe-1",
                    "assertion": "not-recorded"
                }]
            }
        }),
    );
    let error = Registry::load(&dir).expect_err("fails");
    match error {
        RegistryError::MissingEvidence { to, .. } => {
            assert!(to.contains("not-recorded"), "{to}");
        }
        other => panic!("expected missing evidence, got {other}"),
    }
}

#[test]
fn a_source_revision_must_name_a_known_source() {
    let dir = dataset_dir("orphan-revision");
    valid_dataset(&dir);
    write(
        &dir,
        "offerings/example-cloud/model-x.json",
        &serde_json::json!({
            "id": "example-cloud/model-x",
            "provider": "example-cloud",
            "model": { "state": "unknown" },
            "bindings": [{
                "surface": "example-cloud/chat",
                "model_id": "model-x-2026-01-01",
                "contract": "example-cloud/model-x-chat"
            }],
            "lifecycle": { "state": "unknown" }
        }),
    );
    write(
        &dir,
        "evidence.json",
        &serde_json::json!({
            "sources": {},
            "revisions": {
                "example-cloud/docs-r1": {
                    "id": "example-cloud/docs-r1",
                    "source": "example-cloud/docs",
                    "retrieved_at": "2026-01-02T03:04:05Z",
                    "digest": "a".repeat(64),
                    "effective_url": "https://docs.example.invalid/models"
                }
            },
            "observations": {}
        }),
    );
    let error = Registry::load(&dir).expect_err("fails");
    assert!(
        matches!(error, RegistryError::MissingSource { .. }),
        "{error}"
    );
}

#[test]
fn an_evidence_index_key_must_match_its_record() {
    let dir = dataset_dir("evidence-key");
    valid_dataset(&dir);
    let mut evidence = common::evidence_index();
    let revision = evidence
        .revisions
        .remove(&"example-cloud/docs-r1".parse().expect("valid"))
        .expect("present");
    evidence
        .revisions
        .insert("example-cloud/other-r1".parse().expect("valid"), revision);
    write(
        &dir,
        "evidence.json",
        &serde_json::to_value(evidence).expect("serializes"),
    );
    let error = Registry::load(&dir).expect_err("fails");
    assert!(
        matches!(error, RegistryError::EvidenceKeyMismatch { .. }),
        "{error}"
    );
}

#[test]
fn observations_keep_scope_and_outcomes() {
    let dir = dataset_dir("observation-scope");
    valid_dataset(&dir);
    let registry = Registry::load(&dir).expect("loads");
    let observation = registry
        .evidence()
        .observations
        .get(&"example-cloud/probe-1".parse().expect("valid"))
        .expect("present");
    assert_eq!(observation.target.surface.as_str(), "example-cloud/chat");
    assert_eq!(observation.target.provider.as_str(), "example-cloud");
    assert_eq!(observation.assertions.len(), 1);
    assert_eq!(
        observation.assertions.first().expect("one").outcome,
        icr::evidence::AssertionOutcome::Passed
    );
}

#[test]
fn a_disputed_claim_with_unknown_evidence_is_rejected() {
    let dir = dataset_dir("disputed-evidence");
    valid_dataset(&dir);
    write(
        &dir,
        "offerings/example-cloud/model-x.json",
        &serde_json::json!({
            "id": "example-cloud/model-x",
            "provider": "example-cloud",
            "model": {
                "state": "disputed",
                "alternatives": [
                    { "value": "example-lab/model-x", "evidence": [{
                        "kind": "source",
                        "revision": "example-cloud/docs-r1",
                        "locator": { "kind": "section", "heading": "Models" }
                    }] },
                    { "value": "example-lab/model-y", "evidence": [{
                        "kind": "source",
                        "revision": "example-cloud/docs-r1",
                        "locator": { "kind": "section", "heading": "Models" }
                    }] }
                ]
            },
            "bindings": [{
                "surface": "example-cloud/chat",
                "model_id": "model-x-2026-01-01",
                "contract": "example-cloud/model-x-chat"
            }],
            "lifecycle": { "state": "unknown" }
        }),
    );
    let error = Registry::load(&dir).expect_err("fails");
    // The disputed model names one model the dataset does not contain.
    assert!(
        matches!(error, RegistryError::MissingReference { .. }),
        "{error}"
    );
}
