//! Verification rejects everything a self-consistent untrusted manifest could
//! claim: an unknown format, a wrong schema version, a missing or repeated
//! artifact, a traversing or escaping path, an oversized or corrupted artifact,
//! an invalid Registry and a wrong dataset digest.
//!
//! Each test writes a valid snapshot, then tampers with one aspect of
//! it. Verification must reject exactly that aspect.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use std::path::{Path, PathBuf};

use common::{dataset_dir, valid_dataset, write_snapshot};
use icr::{
    Registry,
    ledger::RegistrySchemaVersion,
    publication::{PublicationError, generate, verify},
};
use serde_json::{Value, json};

/// A loaded fixture Registry.
fn registry(name: &str) -> Registry {
    let dir = dataset_dir(name);
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// The snapshot of a Registry.
fn snapshot(registry: &Registry) -> icr::publication::Snapshot {
    generate(
        registry,
        RegistrySchemaVersion::new(RegistrySchemaVersion::CURRENT).expect("valid"),
        None,
    )
    .expect("generates")
}

/// A snapshot directory, ready to be tampered with.
fn snapshot_directory(name: &str) -> PathBuf {
    let target = dataset_dir(name).join("dist");
    write_snapshot(&snapshot(&registry(name)), &target);
    target
}

/// Reads the snapshot manifest as an editable value.
fn manifest(target: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(target.join("manifest.json")).expect("reads"))
        .expect("parses")
}

/// Writes an edited manifest back.
fn write_manifest(target: &Path, manifest: &Value) {
    std::fs::write(
        target.join("manifest.json"),
        serde_json::to_vec_pretty(manifest).expect("serializes"),
    )
    .expect("writes");
}

#[test]
fn a_valid_distribution_verifies() {
    let target = snapshot_directory("verify-valid");
    let manifest = verify(&target).expect("verifies");
    assert_eq!(manifest.manifest_version, icr::ledger::MANIFEST_VERSION);
}

#[test]
fn an_unknown_manifest_version_is_rejected() {
    let target = snapshot_directory("verify-manifest-version");
    let mut manifest = manifest(&target);
    manifest["manifest_version"] = json!("2");
    write_manifest(&target, &manifest);
    assert!(matches!(
        verify(&target),
        Err(PublicationError::UnsupportedManifestVersion { .. })
    ));
}

#[test]
fn an_unknown_schema_version_is_rejected() {
    let target = snapshot_directory("verify-schema-version");
    let mut manifest = manifest(&target);
    manifest["schema_version"] = json!("9.9.9");
    write_manifest(&target, &manifest);
    assert!(matches!(
        verify(&target),
        Err(PublicationError::UnsupportedSchemaVersion { .. })
    ));
}

#[test]
fn a_missing_required_artifact_is_rejected() {
    let target = snapshot_directory("verify-missing");
    let mut manifest = manifest(&target);
    manifest["artifacts"] = json!([]);
    write_manifest(&target, &manifest);
    assert!(matches!(
        verify(&target),
        Err(PublicationError::MissingArtifact { .. })
    ));
}

#[test]
fn a_duplicate_artifact_is_rejected() {
    let target = snapshot_directory("verify-duplicate");
    let mut manifest = manifest(&target);
    let artifacts = manifest["artifacts"].as_array().expect("an array").clone();
    manifest["artifacts"] = Value::Array(vec![artifacts[0].clone(), artifacts[0].clone()]);
    write_manifest(&target, &manifest);
    assert!(matches!(
        verify(&target),
        Err(PublicationError::DuplicateArtifact { .. })
    ));
}

#[test]
fn a_traversing_artifact_path_is_rejected() {
    let target = snapshot_directory("verify-traversal");
    let outside = target.parent().expect("parent").join("secret.json");
    std::fs::write(&outside, b"{}").expect("writes");
    let mut manifest = manifest(&target);
    let digest = icr::canonical::canonical_digest(&json!("{}")).expect("digest");
    manifest["artifacts"] = json!([{
        "path": "../secret.json",
        "digest": digest.to_hex(),
    }]);
    write_manifest(&target, &manifest);
    assert!(matches!(
        verify(&target),
        Err(PublicationError::OutsideDirectory { .. })
    ));
}

#[test]
fn a_symlinked_artifact_escaping_the_directory_is_rejected() {
    let target = snapshot_directory("verify-symlink");
    let outside = target.parent().expect("parent").join("elsewhere.json");
    std::fs::write(&outside, b"{}").expect("writes");
    std::fs::remove_file(target.join("registry.json")).expect("removes");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, target.join("registry.json")).expect("links");
    let error = verify(&target);
    assert!(
        matches!(
            error,
            Err(PublicationError::OutsideDirectory { .. } | PublicationError::Io { .. })
        ),
        "{error:?}"
    );
}

#[test]
fn a_corrupted_artifact_is_rejected() {
    let target = snapshot_directory("verify-corrupted");
    std::fs::write(target.join("registry.json"), b"{}").expect("corrupts");
    assert!(matches!(
        verify(&target),
        Err(PublicationError::Corrupted { .. })
    ));
}

#[test]
fn a_wrong_dataset_digest_is_rejected() {
    let target = snapshot_directory("verify-dataset-digest");
    let mut manifest = manifest(&target);
    manifest["dataset_digest"] = json!("0".repeat(64));
    // Recompute every listed digest, so only the dataset digest is wrong.
    let artifacts = manifest["artifacts"].as_array().expect("an array").clone();
    let mut artifacts: Vec<Value> = artifacts;
    for artifact in &mut artifacts {
        let path = artifact["path"].as_str().expect("a path");
        if path == "manifest.json" {
            continue;
        }
        let bytes = std::fs::read(target.join(path)).expect("reads");
        artifact["digest"] = json!(sha256_hex(&bytes));
    }
    manifest["artifacts"] = Value::Array(artifacts);
    write_manifest(&target, &manifest);
    assert!(matches!(
        verify(&target),
        Err(PublicationError::DatasetDigestMismatch { .. })
    ));
}

/// The SHA-256 of `bytes` in lowercase hex.
///
/// The manifest's digest type has no public constructor, so a forged digest is
/// computed with the `sha2` crate the Registry already depends on.
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    use std::fmt::Write as _;
    sha2::Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

#[test]
fn an_invalid_registry_is_rejected() {
    let target = snapshot_directory("verify-registry");
    // A Registry that parses but is not a coherent graph: an offering binding a
    // surface that does not exist.
    let mut registry = manifest(&target);
    let bytes = std::fs::read(target.join("registry.json")).expect("reads");
    let mut document: Value = serde_json::from_slice(&bytes).expect("parses");
    let offerings = document["offerings"].as_object_mut().expect("offerings");
    let (_, offering) = offerings.iter_mut().next().expect("one offering");
    offering["bindings"] = json!([{
        "surface": "absent/chat",
        "model_id": "model-x",
        "contract": "absent/model-x-chat"
    }]);
    let registry_bytes = serde_json::to_vec_pretty(&document).expect("serializes");
    std::fs::write(target.join("registry.json"), &registry_bytes).expect("writes");
    let artifacts = registry["artifacts"].as_array().expect("an array").clone();
    let mut artifacts: Vec<Value> = artifacts;
    for artifact in &mut artifacts {
        if artifact["path"] == json!("registry.json") {
            artifact["digest"] = json!(sha256_hex(&registry_bytes));
        }
    }
    registry["artifacts"] = Value::Array(artifacts);
    write_manifest(&target, &registry);
    let error = verify(&target);
    assert!(
        matches!(error, Err(PublicationError::Registry(_))),
        "{error:?}"
    );
}

#[test]
fn a_manifest_without_the_required_registry_artifact_is_rejected() {
    let target = dataset_dir("verify-self-consistent").join("dist");
    std::fs::create_dir_all(&target).expect("creates snapshot directory");
    std::fs::write(target.join("evil.json"), b"{}").expect("writes");
    let manifest = json!({
        "manifest_version": "1",
        "schema_version": RegistrySchemaVersion::CURRENT,
        "generator_version": "forged",
        "dataset_digest": "0".repeat(64),
        "artifacts": [{ "path": "evil.json", "digest": sha256_hex(b"{}") }],
    });
    std::fs::write(
        target.join("manifest.json"),
        serde_json::to_vec(&manifest).expect("serializes"),
    )
    .expect("writes");
    assert!(matches!(
        verify(&target),
        Err(PublicationError::MissingArtifact { .. })
    ));
}

#[cfg(unix)]
#[test]
fn an_external_manifest_symlink_is_rejected() {
    let target = dataset_dir("verify-manifest-symlink").join("dist");
    std::fs::create_dir_all(&target).expect("creates snapshot directory");
    let outside = target
        .parent()
        .expect("parent")
        .join("outside-manifest.json");
    std::fs::write(&outside, b"{}").expect("writes outside manifest");
    std::os::unix::fs::symlink(&outside, target.join("manifest.json")).expect("links");
    assert!(matches!(
        verify(&target),
        Err(PublicationError::OutsideDirectory { .. })
    ));
}

#[test]
fn an_artifact_larger_than_the_bound_is_rejected() {
    let target = snapshot_directory("verify-too-large");
    // Sparse extension keeps the oversized artifact cheap to test.
    let oversized = target.join("oversized.json");
    let file = std::fs::File::create(&oversized).expect("creates");
    file.set_len(icr::publication::MAX_ARTIFACT_BYTES + 1)
        .expect("extends sparsely");
    let mut manifest = manifest(&target);
    let artifacts = manifest["artifacts"].as_array().expect("an array").clone();
    let mut artifacts: Vec<Value> = artifacts;
    artifacts.push(json!({ "path": "oversized.json", "digest": "0".repeat(64) }));
    manifest["artifacts"] = Value::Array(artifacts);
    write_manifest(&target, &manifest);
    assert!(matches!(
        verify(&target),
        Err(PublicationError::ArtifactTooLarge { .. })
    ));
}
