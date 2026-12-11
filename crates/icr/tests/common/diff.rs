//! Helpers for the semantic-diff tests.
//!
//! Each helper builds one Registry from the shared fictitious fixture with a
//! single record mutated, so a test states exactly one semantic transition.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use icr::{
    Registry,
    ledger::{ChangeSet, SemanticChange, diff},
};
use serde_json::Value;

use super::{dataset_dir, valid_dataset, write};

/// The fixture Registry.
#[allow(
    dead_code,
    reason = "shared diff helper used by some test binaries only"
)]
pub fn registry() -> Registry {
    let dir = dataset_dir("diff");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// A revision identifier for tests.
#[allow(
    dead_code,
    reason = "shared diff helper used by some test binaries only"
)]
pub fn revision(byte: char) -> icr::identity::RevisionId {
    std::iter::repeat_n(byte, 40)
        .collect::<String>()
        .parse()
        .expect("valid")
}

/// The fixture dataset with one record mutated.
#[allow(
    dead_code,
    reason = "shared diff helper used by some test binaries only"
)]
pub fn changed(name: &str, relative: &str, mutate: impl FnOnce(&mut Value)) -> Registry {
    let dir = dataset_dir(name);
    valid_dataset(&dir);
    let path = dir.join(relative);
    let mut document: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("reads")).expect("parses");
    mutate(&mut document);
    write(&dir, relative, &document);
    Registry::load(&dir).expect("loads")
}

/// The changes from the fixture to `after`.
#[allow(
    dead_code,
    reason = "shared diff helper used by some test binaries only"
)]
pub fn changes_from(after: &Registry) -> ChangeSet {
    diff(&registry(), after, revision('a'), revision('b')).expect("diffs")
}

/// The changes from `before` to the fixture.
#[allow(
    dead_code,
    reason = "shared diff helper used by some test binaries only"
)]
pub fn changes_to(before: &Registry) -> ChangeSet {
    diff(before, &registry(), revision('a'), revision('b')).expect("diffs")
}

/// Asserts there is exactly one change and returns it.
#[allow(
    dead_code,
    reason = "shared diff helper used by some test binaries only"
)]
pub fn only(changes: &ChangeSet) -> &SemanticChange {
    assert_eq!(changes.changes.len(), 1, "{:?}", changes.changes);
    changes.changes.first().expect("one change")
}

/// A surface base URL in dispute, with incompatible alternatives.
#[allow(
    dead_code,
    reason = "shared diff helper used by some test binaries only"
)]
pub fn disputed_base_url(surface: &mut Value, values: &[(&str, Value)]) {
    surface["base_url"] = serde_json::json!({
        "state": "disputed",
        "alternatives": values
            .iter()
            .map(|(value, evidence)| serde_json::json!({ "value": value, "evidence": [evidence] }))
            .collect::<Vec<_>>()
    });
}

/// The changes between two Registries.
#[allow(
    dead_code,
    reason = "shared diff helper used by some test binaries only"
)]
pub fn changes_between(before: &Registry, after: &Registry) -> ChangeSet {
    diff(before, after, revision('a'), revision('b')).expect("diffs")
}
