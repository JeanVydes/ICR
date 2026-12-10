//! Deterministic, atomic snapshot publication.
//!
//! The same Registry produces the same bytes in independent runs; an
//! interrupted publication leaves the previous distribution intact; a
//! corrupted artifact is detected rather than served.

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
    ledger::RegistrySchemaVersion,
    publication::{PublicationError, generate, publish, verify},
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("snapshot");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// A scratch output directory.
fn output(name: &str) -> std::path::PathBuf {
    dataset_dir(name).join("dist")
}

/// The current schema version.
fn version() -> RegistrySchemaVersion {
    RegistrySchemaVersion::new(RegistrySchemaVersion::CURRENT).expect("valid")
}

#[test]
fn the_same_revision_produces_identical_bytes() {
    let registry = registry();
    let first = generate(&registry, version(), None).expect("generates");
    let second = generate(&registry, version(), None).expect("generates");
    assert_eq!(first, second);
    assert_eq!(
        first.manifest.dataset_digest,
        second.manifest.dataset_digest
    );
}

#[test]
fn the_manifest_does_not_contain_its_own_digest() {
    let snapshot = generate(&registry(), version(), None).expect("generates");
    let manifest = serde_json::to_value(&snapshot.manifest).expect("serializes");
    let own = snapshot.manifest.digest().expect("digest").to_hex();
    assert!(!manifest.to_string().contains(&own));
}

#[test]
fn a_source_revision_changes_the_manifest_but_not_the_dataset_digest() {
    let registry = registry();
    let without = generate(&registry, version(), None).expect("generates");
    let revision: icr::identity::RevisionId = "a".repeat(40).parse().expect("valid");
    let with = generate(&registry, version(), Some(revision)).expect("generates");
    assert_eq!(
        without.manifest.dataset_digest,
        with.manifest.dataset_digest
    );
    assert_ne!(without.manifest, with.manifest);
}

#[test]
fn publishing_then_verifying_succeeds() {
    let snapshot = generate(&registry(), version(), None).expect("generates");
    let target = output("snapshot-publish");
    publish(&snapshot, &target).expect("publishes");
    let manifest = verify(&target).expect("verifies");
    assert_eq!(manifest, snapshot.manifest);
    assert!(target.join("registry.json").exists());
}

#[test]
fn republishing_replaces_the_previous_distribution() {
    let target = output("snapshot-replace");
    let first = generate(&registry(), version(), None).expect("generates");
    publish(&first, &target).expect("publishes");
    let dir = dataset_dir("snapshot-changed");
    valid_dataset(&dir);
    common::write(
        &dir,
        "providers/example-cloud.json",
        &serde_json::json!({
            "id": "example-cloud",
            "name": "Changed",
            "documentation": { "sources": ["example-cloud/docs"] },
            "lifecycle": { "state": "unknown" }
        }),
    );
    let changed = Registry::load(&dir).expect("loads");
    let second = generate(&changed, version(), None).expect("generates");
    publish(&second, &target).expect("publishes again");
    assert_ne!(first.manifest, second.manifest);
    verify(&target).expect("verifies the replacement");
    // No staging or backup directory is left behind.
    let parent = target.parent().expect("has a parent");
    let leftovers: Vec<_> = std::fs::read_dir(parent)
        .expect("reads")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains("staging") || name.contains("previous"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn an_interrupted_publication_keeps_the_previous_distribution() {
    let target = output("snapshot-interrupted");
    let snapshot = generate(&registry(), version(), None).expect("generates");
    publish(&snapshot, &target).expect("publishes");
    let before = std::fs::read(target.join("manifest.json")).expect("reads");

    // Simulate an interrupted run: a leftover staging directory with partial
    // content, and the destination untouched.
    let staging = target.parent().expect("parent").join(".dist.staging");
    std::fs::create_dir_all(&staging).expect("creates");
    std::fs::write(staging.join("manifest.json"), b"partial").expect("writes");

    verify(&target).expect("the published distribution is still valid");
    publish(&snapshot, &target).expect("recovers and publishes");
    assert_eq!(
        std::fs::read(target.join("manifest.json")).expect("reads"),
        before
    );
    assert!(!staging.exists(), "the stale staging directory is gone");
}

#[test]
fn a_corrupted_artifact_is_detected() {
    let target = output("snapshot-corrupted");
    let snapshot = generate(&registry(), version(), None).expect("generates");
    publish(&snapshot, &target).expect("publishes");
    std::fs::write(target.join("registry.json"), b"{}").expect("corrupts");
    let error = verify(&target).expect_err("fails");
    assert!(
        matches!(error, PublicationError::Corrupted { .. }),
        "{error}"
    );
}

#[test]
fn a_corrupted_manifest_is_detected() {
    let target = output("snapshot-corrupted-manifest");
    let snapshot = generate(&registry(), version(), None).expect("generates");
    publish(&snapshot, &target).expect("publishes");
    std::fs::write(target.join("manifest.json"), b"{ not json").expect("corrupts");
    assert!(verify(&target).is_err());
}
