//! Deterministic publication into immutable generations.
//!
//! The same Registry produces the same bytes in independent runs; publishing
//! replaces one reference atomically, so a reader always sees a complete
//! generation; the previous generation stays reachable after a republish; and
//! generations are retained up to a bound.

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
    publication::{RETAINED_GENERATIONS, generate, publish, verify},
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

/// The generation directories below an output.
fn generations(target: &std::path::Path) -> Vec<String> {
    let root = target
        .parent()
        .expect("parent")
        .join(".dist.icr/generations");
    let mut names: Vec<String> = std::fs::read_dir(root)
        .expect("reads")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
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
fn native_evidence_sidecars_are_published_and_verified_with_the_candidate() {
    let snapshot = icr::publication::generate_with_artifacts(
        &registry(),
        version(),
        None,
        vec![(
            "evidence/sha256/request.bin".to_owned(),
            b"synthetic request".to_vec(),
        )],
    )
    .expect("snapshot with evidence");
    let target = output("snapshot-evidence-sidecars");
    publish(&snapshot, &target).expect("publishes");
    let manifest = verify(&target).expect("verifies");
    assert!(
        manifest
            .artifacts
            .iter()
            .any(|artifact| artifact.path == "evidence/sha256/request.bin")
    );
    let generation = std::fs::canonicalize(&target).expect("resolves current generation");
    assert_eq!(
        std::fs::read(generation.join("evidence/sha256/request.bin")).expect("reads evidence"),
        b"synthetic request"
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
    let outcome = publish(&snapshot, &target).expect("publishes");
    let manifest = verify(&target).expect("verifies");
    assert_eq!(manifest, snapshot.manifest);
    assert!(target.join("registry.json").exists());
    assert_eq!(generations(&target), vec![outcome.generation().to_string()]);
}

#[test]
fn republishing_replaces_the_reference_and_keeps_the_previous_generation() {
    let target = output("snapshot-replace");
    let first = generate(&registry(), version(), None).expect("generates");
    let first_outcome = publish(&first, &target).expect("publishes");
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
    let second_outcome = publish(&second, &target).expect("publishes again");
    assert_ne!(first.manifest, second.manifest);
    assert_eq!(
        verify(&target).expect("verifies").dataset_digest,
        second.manifest.dataset_digest
    );
    // The previous generation is still complete on disk, unreferenced.
    let previous = target
        .parent()
        .expect("parent")
        .join(".dist.icr/generations")
        .join(first_outcome.generation().as_str());
    assert!(previous.join("manifest.json").exists());
    assert_eq!(
        generations(&target),
        vec![
            first_outcome.generation().to_string(),
            second_outcome.generation().to_string()
        ]
    );
}

#[test]
fn an_interrupted_publication_keeps_the_previous_distribution() {
    let target = output("snapshot-interrupted");
    let snapshot = generate(&registry(), version(), None).expect("generates");
    publish(&snapshot, &target).expect("publishes");
    let before = std::fs::read(target.join("manifest.json")).expect("reads");

    // Simulate an interrupted run: a leftover staging directory with partial
    // content, and the reference untouched.
    let staging = target
        .parent()
        .expect("parent")
        .join(".dist.icr/staging/000-interrupted");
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
fn generations_are_retained_up_to_a_bound() {
    let target = output("snapshot-retention");
    let snapshot = generate(&registry(), version(), None).expect("generates");
    let mut published = Vec::new();
    for _ in 0..RETAINED_GENERATIONS + 2 {
        let outcome = publish(&snapshot, &target).expect("publishes");
        published.push(outcome.generation().as_str().to_owned());
    }
    // Retention keeps the newest generations, including every recent
    // rollback target, and never the published one.
    let expected: Vec<String> = published
        .iter()
        .rev()
        .take(RETAINED_GENERATIONS)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    assert_eq!(generations(&target), {
        let mut expected = expected;
        expected.sort();
        expected
    });
    verify(&target).expect("the published generation verifies");
}

#[test]
fn a_machine_crash_publication_synchronizes_and_verifies() {
    let target = output("snapshot-durable");
    let snapshot = generate(&registry(), version(), None).expect("generates");
    let outcome = icr::publication::publish_with(
        &snapshot,
        &target,
        icr::publication::Durability::MachineCrash,
    )
    .expect("publishes durably");
    assert_eq!(verify(&target).expect("verifies"), snapshot.manifest);
    assert_eq!(generations(&target), vec![outcome.generation().to_string()]);
}

#[test]
fn two_concurrent_publishers_leave_one_complete_generation() {
    let target = output("snapshot-concurrent");
    let snapshot = generate(&registry(), version(), None).expect("generates");
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let target = target.clone();
            let snapshot = snapshot.clone();
            std::thread::spawn(move || publish(&snapshot, &target))
        })
        .collect();
    for handle in handles {
        handle
            .join()
            .expect("no panic")
            .expect("both publishers succeed");
    }
    verify(&target).expect("the reference names a complete generation");
    assert!(generations(&target).len() <= RETAINED_GENERATIONS);
}
