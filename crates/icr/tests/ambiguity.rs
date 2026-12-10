//! Distinguishing invalidity from uncertainty, through public paths.
//!
//! The cases are the ones the architecture requires: a valid Registry may hold
//! legitimate disputes, while an executable projection may not combine
//! incompatible quirks.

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
    knowledge::Applicability,
    registry::RegistryError,
    resolution::{ResolutionOutcome, ResolutionRequest, resolve},
};

#[test]
fn established_compatible_knowledge_resolves_successfully() {
    let registry = load_plain();
    let outcome = resolve(&registry, &request()).expect("well formed");
    let ResolutionOutcome::Resolved(contract) = outcome else {
        panic!("expected a resolved contract, got {outcome:?}");
    };
    assert_eq!(contract.quirks.len(), 1);
}

#[test]
fn conflicting_evidence_stays_representable() {
    // Two assertions of one category with overlapping but distinct scopes.
    let registry = load_with(&serde_json::json!([
        quirk(
            "stream_framing",
            "sse",
            &serde_json::json!({ "region": "us-east" })
        ),
        quirk(
            "stream_framing",
            "ndjson",
            &serde_json::json!({ "region": "us-west" })
        )
    ]));
    // The dataset is accepted: the contradiction is knowledge, not malformation.
    assert_eq!(registry.contracts().len(), 1);
}

#[test]
fn overlapping_incompatible_claims_are_a_typed_ambiguity() {
    let registry = load_with(&serde_json::json!([
        quirk(
            "stream_framing",
            "sse",
            &serde_json::json!({ "region": "us-east" })
        ),
        quirk(
            "stream_framing",
            "ndjson",
            &serde_json::json!({ "region": "us-west" })
        )
    ]));
    // Under conditions that match neither region, both can apply.
    let outcome = resolve(&registry, &request()).expect("well formed");
    assert!(
        matches!(outcome, ResolutionOutcome::Ambiguous(_)),
        "{outcome:?}"
    );
}

#[test]
fn disjoint_applicable_claims_resolve_without_a_false_conflict() {
    let registry = load_with(&serde_json::json!([
        quirk(
            "stream_framing",
            "sse",
            &serde_json::json!({ "region": "us-east" })
        ),
        quirk(
            "stream_framing",
            "ndjson",
            &serde_json::json!({ "region": "us-west" })
        )
    ]));
    let mut in_east = request();
    in_east.conditions.region = Some("us-east".parse().expect("valid"));
    let outcome = resolve(&registry, &in_east).expect("well formed");
    let ResolutionOutcome::Resolved(contract) = outcome else {
        panic!("expected a resolved contract, got {outcome:?}");
    };
    assert_eq!(contract.quirks.len(), 1);

    let mut in_west = request();
    in_west.conditions.region = Some("us-west".parse().expect("valid"));
    let outcome = resolve(&registry, &in_west).expect("well formed");
    let ResolutionOutcome::Resolved(contract) = outcome else {
        panic!("expected a resolved contract, got {outcome:?}");
    };
    assert_eq!(contract.quirks.len(), 1);
}

#[test]
fn structurally_invalid_quirk_declarations_are_rejected() {
    // Same category, different payloads, exactly the same scope: nothing could
    // ever select between them, so the declaration is inconsistent.
    let dir = dataset_dir("quirk-identical-scope");
    valid_dataset(&dir);
    write(
        &dir,
        "contracts/example-cloud/model-x-chat.json",
        &contract_with(&serde_json::json!([
            quirk("stream_framing", "sse", &serde_json::json!({})),
            quirk("stream_framing", "ndjson", &serde_json::json!({}))
        ])),
    );
    let error = Registry::load(&dir).expect_err("fails");
    assert!(
        matches!(error, RegistryError::IncompatibleQuirks { .. }),
        "{error}"
    );
}

#[test]
fn unknown_knowledge_remains_unknown() {
    let registry = load_plain();
    let outcome = resolve(&registry, &request()).expect("well formed");
    let ResolutionOutcome::Resolved(contract) = outcome else {
        panic!("expected a resolved contract, got {outcome:?}");
    };
    assert!(
        matches!(
            contract
                .generation
                .as_ref()
                .expect("generation")
                .tools
                .calling,
            icr::knowledge::Knowledge::Unknown
        ),
        "an unknown property must not become a negative assertion"
    );
    assert!(matches!(
        contract
            .generation
            .as_ref()
            .expect("generation")
            .limits
            .context_window,
        icr::knowledge::Knowledge::Unknown
    ));
}

#[test]
fn required_ambiguous_executable_configuration_fails_projection() {
    let registry = load_with(&serde_json::json!([
        quirk("stream_framing", "sse", &serde_json::json!({})),
        quirk(
            "stream_framing",
            "ndjson",
            &serde_json::json!({ "validity": {
            "start": "2026-01-01T00:00:00Z"
        } })
        )
    ]));
    // Both apply at the evaluation time, and their scopes differ, so the
    // Registry keeps them; the executable projection refuses to combine them.
    let outcome = resolve(&registry, &request()).expect("well formed");
    assert!(
        matches!(outcome, ResolutionOutcome::Ambiguous(_)),
        "{outcome:?}"
    );
}

/// Loads the plain fixture.
fn load_plain() -> Registry {
    let dir = dataset_dir("ambiguity-plain");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// Loads the fixture with the given quirk assertions on its contract.
fn load_with(assertions: &serde_json::Value) -> Registry {
    let dir = dataset_dir("ambiguity-scoped");
    valid_dataset(&dir);
    write(
        &dir,
        "contracts/example-cloud/model-x-chat.json",
        &contract_with(assertions),
    );
    Registry::load(&dir).expect("loads")
}

/// One assertion of a quirk payload with a scope.
fn quirk(field: &str, value: &str, scope: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "surface": "example-cloud/chat",
        "operation": "generation",
        "scope": scope,
        "deviation": {
            "value": { field: value },
            "evidence": [common::observation_evidence()]
        }
    })
}

/// The fixture's contract, with its quirks replaced.
fn contract_with(assertions: &serde_json::Value) -> serde_json::Value {
    let dir = dataset_dir("ambiguity-base");
    valid_dataset(&dir);
    let mut contract: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("contracts/example-cloud/model-x-chat.json"))
            .expect("reads"),
    )
    .expect("parses");
    contract["quirks"] = serde_json::json!({ "assertions": assertions });
    contract
}

/// A request under unrestricted conditions at the fixture's evaluation time.
fn request() -> ResolutionRequest {
    ResolutionRequest {
        offering: "example-cloud/model-x".parse().expect("valid"),
        surface: "example-cloud/chat".parse().expect("valid"),
        operation: norte_types::InferenceOperation::Generation,
        conditions: Applicability::unrestricted(),
        as_of: "2026-06-01T00:00:00Z".parse().expect("valid"),
    }
}
