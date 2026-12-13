//! Dataset loading and validation, over an illustrative dataset.
//!
//! The entities are fictitious and exist only to exercise the loader. Shared
//! fixtures live in `common`, so each test file stays focused.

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
fn a_valid_dataset_loads_deterministically() {
    let dir = dataset_dir("valid");
    valid_dataset(&dir);
    let first = Registry::load(&dir).expect("loads");
    let second = Registry::load(&dir).expect("loads again");
    assert_eq!(first, second);
    assert_eq!(first.providers().len(), 1);
    assert_eq!(first.offerings().len(), 1);
    assert_eq!(first.surfaces().len(), 1);
    assert_eq!(first.models().len(), 1);
    assert_eq!(first.evidence().revisions.len(), 1);
    assert_eq!(first.evidence().observations.len(), 1);
}

#[test]
fn a_missing_manifest_is_reported() {
    let dir = dataset_dir("no-manifest");
    let error = Registry::load(&dir).expect_err("fails");
    assert!(matches!(error, RegistryError::Io { .. }), "{error}");
}

#[test]
fn an_unsupported_schema_version_is_reported() {
    let dir = dataset_dir("version");
    write(
        &dir,
        "manifest.json",
        &serde_json::json!({ "schema_version": "9.0.0", "format": "icr" }),
    );
    let error = Registry::load(&dir).expect_err("fails");
    assert!(
        matches!(error, RegistryError::UnsupportedSchemaVersion { .. }),
        "{error}"
    );
}

#[test]
fn malformed_json_is_reported_with_its_path() {
    let dir = dataset_dir("malformed");
    write(
        &dir,
        "manifest.json",
        &serde_json::json!({ "schema_version": "0.1.0", "format": "icr" }),
    );
    std::fs::create_dir_all(dir.join("providers")).expect("creates providers");
    std::fs::write(dir.join("providers/broken.json"), "{ not json").expect("writes");
    let error = Registry::load(&dir).expect_err("fails");
    assert!(matches!(error, RegistryError::Malformed { .. }), "{error}");
}

#[test]
fn duplicate_json_keys_are_rejected() {
    let dir = dataset_dir("duplicate-keys");
    valid_dataset(&dir);
    std::fs::write(
        dir.join("providers/example-cloud.json"),
        r#"{
            "id": "example-cloud",
            "name": "Example Cloud",
            "name": "Example Cloud Renamed",
            "documentation": { "sources": [] },
            "lifecycle": { "state": "unknown" }
        }"#,
    )
    .expect("writes");
    let error = Registry::load(&dir).expect_err("fails");
    match error {
        RegistryError::DuplicateKey { key, .. } => assert_eq!(key, "name"),
        other => panic!("expected a duplicate key, got {other}"),
    }
}

#[test]
fn oversized_records_are_rejected() {
    let dir = dataset_dir("oversized");
    write(
        &dir,
        "manifest.json",
        &serde_json::json!({ "schema_version": "0.1.0", "format": "icr" }),
    );
    std::fs::create_dir_all(dir.join("providers")).expect("creates providers");
    std::fs::write(
        dir.join("providers/huge.json"),
        " ".repeat(4 * 1024 * 1024 + 1),
    )
    .expect("writes");
    let error = Registry::load(&dir).expect_err("fails");
    assert!(
        matches!(error, RegistryError::RecordTooLarge { .. }),
        "{error}"
    );
}

#[test]
fn duplicate_identities_are_rejected() {
    let dir = dataset_dir("duplicate");
    valid_dataset(&dir);
    let duplicate = std::fs::read(dir.join("providers/example-cloud.json")).expect("reads");
    std::fs::write(dir.join("providers/example-cloud-copy.json"), duplicate).expect("writes");
    let error = Registry::load(&dir).expect_err("fails");
    assert!(
        matches!(error, RegistryError::DuplicateIdentity { .. }),
        "{error}"
    );
}

#[test]
fn a_missing_model_reference_is_rejected() {
    let dir = dataset_dir("missing-model");
    valid_dataset(&dir);
    std::fs::remove_dir_all(dir.join("models")).expect("removes models");
    let error = Registry::load(&dir).expect_err("fails");
    assert!(
        matches!(error, RegistryError::MissingReference { .. }),
        "{error}"
    );
}

#[test]
fn a_missing_surface_reference_is_rejected() {
    let dir = dataset_dir("missing-surface");
    valid_dataset(&dir);
    std::fs::remove_dir_all(dir.join("surfaces")).expect("removes surfaces");
    let error = Registry::load(&dir).expect_err("fails");
    assert!(
        matches!(error, RegistryError::MissingReference { .. }),
        "{error}"
    );
}
