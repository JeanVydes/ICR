//! Deterministic snapshot generation.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::{dataset_dir, valid_dataset};
use icr::{Registry, ledger::RegistrySchemaVersion, publication::generate};

fn registry(name: &str) -> Registry {
    let dir = dataset_dir(name);
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

fn version() -> RegistrySchemaVersion {
    RegistrySchemaVersion::new(RegistrySchemaVersion::CURRENT).expect("valid")
}

#[test]
fn the_same_registry_produces_identical_snapshot_bytes() {
    let registry = registry("snapshot-deterministic");
    let first = generate(&registry, version(), None).expect("generates");
    let second = generate(&registry, version(), None).expect("generates");
    assert_eq!(first, second);
    assert_eq!(
        first.manifest.dataset_digest,
        second.manifest.dataset_digest
    );
}

#[test]
fn sidecar_evidence_is_hashed_without_changing_the_dataset_digest() {
    let registry = registry("snapshot-sidecar");
    let plain = generate(&registry, version(), None).expect("generates");
    let with_sidecar = icr::publication::generate_with_artifacts(
        &registry,
        version(),
        None,
        vec![(
            "evidence/sha256/request.bin".to_owned(),
            b"synthetic request".to_vec(),
        )],
    )
    .expect("generates with sidecar");
    assert_eq!(
        plain.manifest.dataset_digest,
        with_sidecar.manifest.dataset_digest
    );
    assert!(
        with_sidecar
            .manifest
            .artifacts
            .iter()
            .any(|artifact| artifact.path == "evidence/sha256/request.bin")
    );
}

#[test]
fn the_manifest_does_not_contain_its_own_digest() {
    let snapshot = generate(&registry("snapshot-manifest"), version(), None).expect("generates");
    let manifest = serde_json::to_value(&snapshot.manifest).expect("serializes");
    let own = snapshot.manifest.digest().expect("digest").to_hex();
    assert!(!manifest.to_string().contains(&own));
}

#[test]
fn a_source_revision_changes_manifest_identity_but_not_dataset_digest() {
    let registry = registry("snapshot-revision");
    let without = generate(&registry, version(), None).expect("generates");
    let revision: icr::identity::RevisionId = "a".repeat(40).parse().expect("valid");
    let with = generate(&registry, version(), Some(revision)).expect("generates");
    assert_eq!(
        without.manifest.dataset_digest,
        with.manifest.dataset_digest
    );
    assert_ne!(without.manifest, with.manifest);
}
