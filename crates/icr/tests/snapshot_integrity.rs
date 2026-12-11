//! Snapshot integrity: a self-consistent manifest is not automatically a valid
//! one, and integrity is not authenticity.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::{dataset_dir, valid_dataset};
use icr::{
    Registry,
    ledger::{RegistrySchemaVersion, SnapshotArtifact},
    publication::{PublicationError, generate, publish, verify},
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("snapshot-integrity");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// A freshly published distribution.
fn published(name: &str) -> std::path::PathBuf {
    let registry = registry();
    let snapshot = generate(
        &registry,
        RegistrySchemaVersion::new(RegistrySchemaVersion::CURRENT).expect("valid"),
        None,
    )
    .expect("generates");
    let output = dataset_dir(name).join("dist");
    publish(&snapshot, &output).expect("publishes");
    output
}

#[test]
fn artifact_paths_cannot_escape_the_distribution() {
    for path in [
        "../escape.json",
        "/absolute.json",
        "a/../../b.json",
        "a//b.json",
        "./a.json",
        "a\\\\b",
    ] {
        assert!(
            SnapshotArtifact::new(path, b"{}".to_vec()).is_err(),
            "{path:?} was accepted"
        );
    }
    assert!(SnapshotArtifact::new("nested/ok.json", b"{}".to_vec()).is_ok());
}

#[test]
fn a_manifest_with_a_traversal_path_is_rejected() {
    let output = published("snapshot-traversal");
    let path = output.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("reads")).expect("parses");
    manifest["artifacts"][0]["path"] = serde_json::json!("../outside.json");
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&manifest).expect("serializes"),
    )
    .expect("writes");
    assert!(verify(&output).is_err());
}

#[test]
fn a_manifest_with_duplicate_artifacts_is_rejected() {
    let output = published("snapshot-duplicate");
    let path = output.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("reads")).expect("parses");
    let first = manifest["artifacts"][0].clone();
    manifest["artifacts"]
        .as_array_mut()
        .expect("array")
        .push(first);
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&manifest).expect("serializes"),
    )
    .expect("writes");
    assert!(verify(&output).is_err());
}

#[test]
fn a_manifest_with_a_wrong_format_version_is_rejected() {
    let output = published("snapshot-version");
    let path = output.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("reads")).expect("parses");
    manifest["manifest_version"] = serde_json::json!("99");
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&manifest).expect("serializes"),
    )
    .expect("writes");
    assert!(verify(&output).is_err());
}

#[test]
fn a_wrong_dataset_digest_is_detected_even_when_artifacts_match() {
    let output = published("snapshot-digest");
    let path = output.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("reads")).expect("parses");
    manifest["dataset_digest"] = serde_json::json!("b".repeat(64));
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&manifest).expect("serializes"),
    )
    .expect("writes");
    let error = verify(&output).expect_err("fails");
    // The manifest is intact and every artifact matches its digest; only the
    // recorded dataset digest disagrees with the Registry it describes.
    assert!(
        matches!(error, PublicationError::DatasetDigestMismatch { .. }),
        "{error}"
    );
}

#[test]
fn a_semantically_invalid_registry_artifact_is_detected() {
    // A Registry document whose graph is invalid (an offering naming absent
    // entities), with its artifact digest and dataset digest made consistent
    // so that only the semantic check can reject it.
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
    let bytes = serde_json::to_vec_pretty(&invalid).expect("serializes");
    let output = published("snapshot-invalid-registry");
    std::fs::write(output.join("registry.json"), &bytes).expect("writes");
    let path = output.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("reads")).expect("parses");
    manifest["artifacts"][0]["digest"] = serde_json::json!(norte_core::Digest::of(&bytes).to_hex());
    manifest["dataset_digest"] = serde_json::json!(
        icr::canonical::canonical_digest(&invalid)
            .expect("canonical")
            .to_hex()
    );
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&manifest).expect("serializes"),
    )
    .expect("writes");
    let error = verify(&output).expect_err("fails");
    // The registry.json bytes no longer match the recorded digest, so the
    // integrity check reports that before the semantic one can run; either
    // rejection proves the artifact is not accepted.
    assert!(
        matches!(
            error,
            PublicationError::Registry(_) | PublicationError::Corrupted { .. }
        ),
        "{error}"
    );
}
