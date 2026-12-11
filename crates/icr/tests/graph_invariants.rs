//! Graph and evidence invariants: a validated dataset is one coherent graph,
//! not merely a set of well-typed records.
//!
//! Each case corrupts one relationship of the fixture and asserts the typed
//! rejection, so a validator that stopped checking it would fail here.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::{dataset_dir, valid_dataset};
use icr::{Registry, RegistryError, evidence::AssertionOutcome};

/// A fixture directory where `mutate` has rewritten one record.
///
/// The fixture is written file by file, so a test replaces the parsed JSON of
/// one record and re-serializes it, exercising the loader's real path.
fn corrupted(name: &str, mutate: impl FnOnce(&mut Fixture)) -> std::path::PathBuf {
    let dir = dataset_dir(name);
    valid_dataset(&dir);
    let mut fixture = Fixture::read(&dir);
    mutate(&mut fixture);
    fixture.write(&dir);
    dir
}

/// The mutable JSON of every fixture record.
struct Fixture {
    contract: serde_json::Value,
    offering: serde_json::Value,
    evidence: serde_json::Value,
    surface: serde_json::Value,
}

impl Fixture {
    fn read(dir: &std::path::Path) -> Self {
        let read = |path: &str| -> serde_json::Value {
            serde_json::from_slice(
                &std::fs::read(dir.join(path)).expect("the fixture record exists"),
            )
            .expect("valid JSON")
        };
        Self {
            contract: read("contracts/example-cloud/model-x-chat.json"),
            offering: read("offerings/example-cloud/model-x.json"),
            evidence: read("evidence.json"),
            surface: read("surfaces/example-cloud/chat.json"),
        }
    }

    fn write(self, dir: &std::path::Path) {
        for (path, value) in [
            ("contracts/example-cloud/model-x-chat.json", self.contract),
            ("offerings/example-cloud/model-x.json", self.offering),
            ("evidence.json", self.evidence),
            ("surfaces/example-cloud/chat.json", self.surface),
        ] {
            std::fs::write(
                dir.join(path),
                serde_json::to_vec_pretty(&value).expect("serializes"),
            )
            .expect("writes");
        }
    }
}

#[test]
fn a_binding_cannot_select_one_surface_and_name_a_contract_for_another() {
    // A second surface, and a contract that describes it, so the binding's
    // surface and the contract's surface genuinely differ.
    let dir = corrupted("graph-surface", |fixture| {
        let mut other = fixture.offering.clone();
        other["id"] = serde_json::json!("example-cloud/model-x-alt");
        other["bindings"][0]["surface"] = serde_json::json!("example-cloud/alt");
        fixture.offering = other;
        // The contract stays on example-cloud/chat while the binding now
        // selects example-cloud/alt, which must be rejected.
    });
    let error = Registry::load(&dir).expect_err("the mismatch is rejected");
    assert!(
        matches!(
            error,
            RegistryError::ContractSurfaceMismatch { .. }
                | RegistryError::MissingReference { .. }
                | RegistryError::ProviderMismatch { .. }
        ),
        "{error}"
    );
}

#[test]
fn a_contract_cannot_speak_a_wire_its_surface_does_not() {
    let dir = corrupted("graph-wire", |fixture| {
        fixture.contract["wire"]["family"] = serde_json::json!("another-wire");
    });
    let error = Registry::load(&dir).expect_err("the mismatch is rejected");
    assert!(
        matches!(error, RegistryError::WireFamilyMismatch { .. }),
        "{error}"
    );
}

#[test]
fn an_observation_cannot_record_one_assertion_twice() {
    let dir = corrupted("graph-assertions", |fixture| {
        let assertions = fixture.evidence["observations"]["example-cloud/probe-1"]["assertions"]
            .as_array_mut()
            .expect("assertions");
        let first = assertions.first().expect("one assertion").clone();
        assertions.push(first);
    });
    let error = Registry::load(&dir).expect_err("the duplicate is rejected");
    assert!(
        matches!(error, RegistryError::DuplicateAssertion { .. }),
        "{error}"
    );
}

#[test]
fn a_source_index_key_must_match_its_record() {
    let dir = corrupted("graph-source-key", |fixture| {
        let sources = fixture.evidence["sources"]
            .as_object_mut()
            .expect("sources object");
        let record = sources
            .remove("example-cloud/docs")
            .expect("the fixture source");
        sources.insert("example-cloud/renamed".to_owned(), record);
    });
    let error = Registry::load(&dir).expect_err("the mismatch is rejected");
    assert!(
        matches!(error, RegistryError::EvidenceKeyMismatch { .. }),
        "{error}"
    );
}

#[test]
fn a_failed_assertion_is_not_positive_evidence() {
    let dir = corrupted("graph-outcome", |fixture| {
        fixture.evidence["observations"]["example-cloud/probe-1"]["assertions"][0]["outcome"] =
            serde_json::to_value(AssertionOutcome::Failed {
                reason: "the stream did not terminate".to_owned(),
            })
            .expect("serializes");
    });
    let error = Registry::load(&dir).expect_err("the citation is rejected");
    assert!(
        matches!(error, RegistryError::UnsupportedEvidence { .. }),
        "{error}"
    );
}

#[test]
fn an_observation_targets_real_records() {
    let dir = corrupted("graph-target", |fixture| {
        fixture.evidence["observations"]["example-cloud/probe-1"]["target"]["surface"] =
            serde_json::json!("example-cloud/missing");
    });
    let error = Registry::load(&dir).expect_err("the target is rejected");
    assert!(
        matches!(error, RegistryError::MissingObservationTarget { .. }),
        "{error}"
    );
}
