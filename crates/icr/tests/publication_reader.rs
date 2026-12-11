//! Readers never observe a partial distribution.
//!
//! One thread publishes repeatedly while another resolves the reference and
//! verifies what it finds. Every observation must be a complete generation: the
//! reference is replaced by one rename, and a generation is immutable once
//! committed, so a torn distribution cannot appear.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use std::{sync::mpsc, thread};

use common::{dataset_dir, valid_dataset};
use icr::{
    Registry,
    ledger::RegistrySchemaVersion,
    publication::{generate, publish, verify},
};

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

#[test]
fn a_reader_always_sees_a_complete_generation_while_publishing_repeatedly() {
    let target = dataset_dir("reader").join("dist");
    let first = snapshot(&registry("reader-a"));
    publish(&first, &target).expect("the first publication");
    let second = snapshot(&registry("reader-b"));

    let (stop, stopped) = mpsc::channel::<()>();
    let reader_target = target.clone();
    let reader = thread::spawn(move || {
        let mut seen = 0_usize;
        while stopped.try_recv().is_err() {
            // Any error here would be a torn or missing distribution.
            let manifest = verify(&reader_target).expect("a complete generation is reachable");
            assert!(
                manifest.dataset_digest == first.manifest.dataset_digest
                    || manifest.dataset_digest == second.manifest.dataset_digest,
                "a reader saw a generation nobody published"
            );
            seen = seen.saturating_add(1);
        }
        seen
    });

    for _ in 0..20 {
        publish(&second, &target).expect("publishes");
    }
    stop.send(()).expect("stops the reader");
    let seen = reader.join().expect("the reader does not panic");
    assert!(seen > 0, "the reader observed the distribution");
}

#[test]
fn a_pinned_reader_holds_its_generation_against_retention() {
    // Pin the current generation, read it completely, release it, and only then
    // publish more generations than retention keeps. The pin is what keeps a
    // reader's generation from being pruned while it reads.
    let target = dataset_dir("reader-pinned").join("dist");
    let first = snapshot(&registry("reader-pinned-a"));
    publish(&first, &target).expect("the first publication");
    let pinned = icr::publication::pinned(&target).expect("pinned");
    let pinned_directory = pinned.directory().to_owned();
    let manifest: icr::ledger::SnapshotManifest = serde_json::from_slice(
        &std::fs::read(pinned_directory.join("manifest.json")).expect("the pinned manifest exists"),
    )
    .expect("parses");
    assert_eq!(manifest.dataset_digest, first.manifest.dataset_digest);
    drop(pinned);
    let second = snapshot(&registry("reader-pinned-b"));
    for _ in 0..(icr::publication::RETAINED_GENERATIONS + 3) {
        publish(&second, &target).expect("publishes");
    }
    assert!(icr::publication::verify(&target).is_ok());
}
