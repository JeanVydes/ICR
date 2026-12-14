//! Contract semantics: quirk conflicts, applicability scope and extension
//! boundaries.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::{dataset_dir, valid_dataset, write};
use icr::{
    Registry,
    knowledge::{Applicability, ValidityInterval},
    registry::RegistryError,
};

#[test]
fn incompatible_quirks_of_one_category_are_rejected() {
    let dir = dataset_dir("quirk-conflict");
    valid_dataset(&dir);
    write(
        &dir,
        "contracts/example-cloud/model-x-chat.json",
        &contract_with_quirks(&serde_json::json!([
            { "value": { "stream_framing": "sse" }, "evidence": [common::observation_evidence()] },
            { "value": { "stream_framing": "ndjson" }, "evidence": [common::observation_evidence()] }
        ])),
    );
    let error = Registry::load(&dir).expect_err("fails");
    match error {
        RegistryError::IncompatibleQuirks { detail, .. } => {
            assert!(detail.contains("StreamFraming"), "{detail}");
        }
        other => panic!("expected incompatible quirks, got {other}"),
    }
}

#[test]
fn repeated_identical_quirks_consolidate() {
    let dir = dataset_dir("quirk-identical");
    valid_dataset(&dir);
    write(
        &dir,
        "contracts/example-cloud/model-x-chat.json",
        &contract_with_quirks(&serde_json::json!([
            { "value": { "stream_framing": "sse" }, "evidence": [common::observation_evidence()] },
            { "value": { "stream_framing": "sse" }, "evidence": [common::observation_evidence()] }
        ])),
    );
    Registry::load(&dir).expect("loads");
}

fn contract_with_quirks(deviations: &serde_json::Value) -> serde_json::Value {
    let mut contract = base_contract();
    let assertions = deviations
        .as_array()
        .expect("deviations are an array")
        .iter()
        .map(|deviation| {
            serde_json::json!({
                "surface": "example-cloud/chat",
                "operation": "generation",
                "scope": { "validity": {} },
                "deviation": deviation
            })
        })
        .collect::<Vec<_>>();
    contract["quirks"] = serde_json::json!({ "assertions": assertions });
    contract
}

/// A contract that differs from the shared fixture only in its quirks.
fn base_contract() -> serde_json::Value {
    let dir = dataset_dir("quirk-base");
    valid_dataset(&dir);
    let path = dir.join("contracts/example-cloud/model-x-chat.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("reads")).expect("parses")
}

#[test]
fn an_empty_validity_interval_is_rejected() {
    let value = serde_json::json!({
        "start": "2026-02-01T00:00:00Z",
        "end": "2026-01-01T00:00:00Z"
    });
    assert!(serde_json::from_value::<ValidityInterval>(value).is_err());
    let equal = serde_json::json!({
        "start": "2026-01-01T00:00:00Z",
        "end": "2026-01-01T00:00:00Z"
    });
    assert!(serde_json::from_value::<ValidityInterval>(equal).is_err());
}

#[test]
fn a_validity_interval_is_half_open() {
    let interval = ValidityInterval::new(
        Some("2026-01-01T00:00:00Z".parse().expect("valid")),
        Some("2026-02-01T00:00:00Z".parse().expect("valid")),
    )
    .expect("valid");
    let inside: jiff::Timestamp = "2026-01-15T00:00:00Z".parse().expect("valid");
    let at_start: jiff::Timestamp = "2026-01-01T00:00:00Z".parse().expect("valid");
    let at_end: jiff::Timestamp = "2026-02-01T00:00:00Z".parse().expect("valid");
    assert!(interval.contains(&inside));
    assert!(interval.contains(&at_start));
    assert!(!interval.contains(&at_end));
}

#[test]
fn a_narrower_scope_is_within_a_wider_one() {
    let wide = Applicability::unrestricted();
    let mut narrow = Applicability::unrestricted();
    narrow.region = Some("us-east".parse().expect("valid"));
    assert!(narrow.is_within(&wide));
    assert!(!wide.is_within(&narrow));

    let mut other = Applicability::unrestricted();
    other.region = Some("eu-west".parse().expect("valid"));
    assert!(!other.is_within(&narrow));
}

#[test]
fn a_scope_cannot_exceed_its_evidence_interval() {
    let evidence = Applicability {
        validity: ValidityInterval::new(
            Some("2026-01-01T00:00:00Z".parse().expect("valid")),
            Some("2026-02-01T00:00:00Z".parse().expect("valid")),
        )
        .expect("valid"),
        ..Applicability::unrestricted()
    };
    let unbounded = Applicability::unrestricted();
    assert!(!unbounded.is_within(&evidence));
}

#[test]
fn an_extension_round_trips_without_claiming_support() {
    let document = serde_json::json!({
        "schema": "example-cloud/native-chat",
        "payload": { "vendor_flag": true, "nested": [1, 2, 3] }
    });
    let extension: icr::records::ExtensionDocument =
        serde_json::from_value(document).expect("parses");
    assert_eq!(extension.schema.as_str(), "example-cloud/native-chat");
    let again = serde_json::to_value(&extension).expect("serializes");
    assert_eq!(again["payload"]["vendor_flag"], true);
}

#[test]
fn omitted_execution_cannot_match_a_mode_restricted_contract() {
    let unrestricted = Applicability::unrestricted();
    let stream_only = Applicability {
        execution: vec![norte::ExecutionMode::Stream],
        ..Applicability::unrestricted()
    };
    let unary_only = Applicability {
        execution: vec![norte::ExecutionMode::Unary],
        ..Applicability::unrestricted()
    };
    let both = Applicability {
        execution: vec![norte::ExecutionMode::Unary, norte::ExecutionMode::Stream],
        ..Applicability::unrestricted()
    };

    assert!(stream_only.is_within(&both));
    assert!(stream_only.is_within(&unrestricted));
    assert!(!unrestricted.is_within(&stream_only));
    assert!(!unary_only.is_within(&stream_only));
    assert!(!both.is_within(&stream_only));
}
