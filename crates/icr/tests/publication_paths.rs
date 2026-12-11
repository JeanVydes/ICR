//! Artifact paths cannot escape a distribution, and a distribution written by
//! the previous publisher layout is not silently replaced.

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
    ledger::{ManifestError, RegistrySchemaVersion, SnapshotArtifact},
    publication::{PublicationError, generate, publish},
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
fn ordinary_artifact_paths_are_accepted() {
    let artifact = SnapshotArtifact::new("schema/registry.schema.json", b"{}".to_vec())
        .expect("an ordinary relative path");
    assert_eq!(artifact.path(), "schema/registry.schema.json");
    assert_eq!(artifact.bytes(), b"{}");
}

#[test]
fn escaping_artifact_paths_are_rejected() {
    for path in [
        "",
        "..",
        "../outside.json",
        "schema/../../outside.json",
        "/absolute.json",
        "schema//empty.json",
        "./dot.json",
        "back\\slash.json",
        "nul\0.json",
    ] {
        let error = SnapshotArtifact::new(path, Vec::new()).expect_err(path);
        assert!(
            matches!(error, ManifestError::UnsafePath { .. }),
            "{path}: {error}"
        );
    }
}

#[test]
fn a_previous_layout_distribution_is_not_replaced() {
    // The previous publisher wrote a real directory at the output path. It
    // cannot be replaced atomically, so it is refused rather than half-moved.
    let target = dataset_dir("legacy-layout").join("dist");
    std::fs::create_dir_all(&target).expect("creates");
    std::fs::write(target.join("manifest.json"), b"{}").expect("writes");
    let error = publish(&snapshot(&registry("legacy-layout")), &target)
        .expect_err("a directory at the reference is refused");
    assert!(
        matches!(error, PublicationError::NotADirectory { .. }),
        "{error}"
    );
    assert_eq!(
        std::fs::read(target.join("manifest.json")).expect("reads"),
        b"{}",
        "the previous distribution is untouched"
    );
}
