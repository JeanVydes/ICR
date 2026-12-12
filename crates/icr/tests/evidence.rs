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

use common::{dataset_dir, observation_evidence, valid_dataset, write};
use icr::{Registry, registry::RegistryError};

fn write_observation_scope_mismatch(dir: &std::path::Path, field: &str, value: serde_json::Value) {
    valid_dataset(dir);
    if field == "provider" {
        write(
            dir,
            "providers/other-cloud.json",
            &serde_json::json!({
                "id": "other-cloud",
                "name": "Other Cloud",
                "documentation": { "sources": [] },
                "lifecycle": { "state": "unknown" }
            }),
        );
    }
    if field == "surface" {
        write(
            dir,
            "surfaces/example-cloud/responses.json",
            &serde_json::json!({
                "id": "example-cloud/responses",
                "provider": "example-cloud",
                "wire": "example-chat",
                "base_url": { "state": "unknown" },
                "routes": {}
            }),
        );
    }
    let mut evidence = common::evidence_document();
    evidence["observations"]["example-cloud/probe-1"]["target"][field] = value;
    write(dir, "evidence.json", &evidence);
}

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
    let mut evidence = common::evidence_index();
    evidence.sources.clear();
    write(
        &dir,
        "evidence.json",
        &serde_json::to_value(evidence).expect("serializes"),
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
fn an_observation_from_another_provider_cannot_support_an_offering_claim() {
    let dir = dataset_dir("observation-provider-mismatch");
    write_observation_scope_mismatch(&dir, "provider", serde_json::json!("other-cloud"));
    let error = Registry::load(&dir).expect_err("cross-provider evidence is rejected");
    assert!(
        matches!(error, RegistryError::EvidenceScopeMismatch { .. }),
        "{error}"
    );
}

#[test]
fn an_observation_from_another_surface_cannot_support_a_contract_claim() {
    let dir = dataset_dir("observation-surface-mismatch");
    write_observation_scope_mismatch(
        &dir,
        "surface",
        serde_json::json!("example-cloud/responses"),
    );
    let error = Registry::load(&dir).expect_err("cross-surface evidence is rejected");
    assert!(
        matches!(error, RegistryError::EvidenceScopeMismatch { .. }),
        "{error}"
    );
}

#[test]
fn an_observation_for_another_model_cannot_support_an_offering_claim() {
    let dir = dataset_dir("observation-model-mismatch");
    write_observation_scope_mismatch(&dir, "model_id", serde_json::json!("model-y-2026-01-01"));
    let error = Registry::load(&dir).expect_err("cross-model evidence is rejected");
    assert!(
        matches!(error, RegistryError::EvidenceScopeMismatch { .. }),
        "{error}"
    );
}

#[test]
fn model_scoped_observations_cannot_support_surface_route_claims() {
    let dir = dataset_dir("observation-model-to-surface-route");
    valid_dataset(&dir);
    let mut surface = serde_json::from_slice::<serde_json::Value>(
        &std::fs::read(dir.join("surfaces/example-cloud/chat.json")).expect("reads surface"),
    )
    .expect("parses surface");
    surface["routes"]["inference"]["evidence"] = serde_json::json!([observation_evidence()]);
    write(&dir, "surfaces/example-cloud/chat.json", &surface);
    let error = Registry::load(&dir).expect_err("model evidence cannot prove a general route");
    assert!(
        matches!(error, RegistryError::EvidenceScopeMismatch { .. }),
        "{error}"
    );
}

#[test]
fn model_scoped_observations_cannot_support_unbound_contract_claims() {
    let dir = dataset_dir("observation-model-to-unbound-contract");
    valid_dataset(&dir);
    let mut contract = serde_json::from_slice::<serde_json::Value>(
        &std::fs::read(dir.join("contracts/example-cloud/model-x-chat.json"))
            .expect("reads contract"),
    )
    .expect("parses contract");
    contract["id"] = serde_json::json!("example-cloud/general-chat");
    write(&dir, "contracts/example-cloud/general-chat.json", &contract);
    let error = Registry::load(&dir).expect_err("model evidence cannot prove an unbound contract");
    assert!(
        matches!(error, RegistryError::EvidenceScopeMismatch { .. }),
        "{error}"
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
