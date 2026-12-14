//! Resolution: deterministic effective contracts and typed outcomes.
//!
//! Every entity here is fictitious and illustrative.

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
    resolution::{ResolutionOutcome, ResolutionRequest, resolve},
};

fn request(offering: &str, surface: &str) -> ResolutionRequest {
    ResolutionRequest {
        offering: offering.parse().expect("valid"),
        surface: surface.parse().expect("valid"),
        operation: norte::InferenceOperation::Generation,
        conditions: Applicability::unrestricted(),
        as_of: "2026-06-01T00:00:00Z".parse().expect("valid"),
    }
}
use common::diff::{changes_from, only, revision};
use icr::ledger::{SemanticChange, diff};
use serde_json::{Value, json};

fn load(facts: Value) -> Result<Registry, icr::registry::RegistryError> {
    let dir = dataset_dir("operation-facts");
    valid_dataset(&dir);
    let path = "contracts/example-cloud/model-x-chat.json";
    let mut c: Value = serde_json::from_slice(&std::fs::read(dir.join(path)).unwrap()).unwrap();
    c["wire"]["operations"][0]["facts"] = facts;
    write(&dir, path, &c);
    Registry::load(&dir)
}

fn established(value: &Value) -> Value {
    json!({"state":"established","value":value,"evidence":[common::evidence()]})
}

#[test]
fn empty_facts_are_compatible_with_legacy_records() {
    let registry = load(json!({})).unwrap();
    assert_eq!(
        changes_from(&registry).changes,
        Vec::<SemanticChange>::new()
    );
    let data = serde_json::to_value(registry).unwrap();
    assert!(!data.to_string().contains("\"facts\""));
}

#[test]
fn conditional_facts_keep_their_own_evidence_and_diff_address() {
    let requirement = json!({"kind":"function_requirement","reasoning":{"mode":"disabled"}});
    let before = load(json!({"functions":{"state":"unknown"}})).unwrap();
    let after = load(json!({"functions":established(&requirement)})).unwrap();
    let changes = diff(&before, &after, revision('a'), revision('b')).unwrap();
    assert!(
        matches!(only(&changes),SemanticChange::UnknownToEstablished{target,..} if target.address()=="contracts/example-cloud/model-x-chat/wire/operations/generation/facts/functions")
    );
    let ResolutionOutcome::Resolved(result) = resolve(
        &after,
        &request("example-cloud/model-x", "example-cloud/chat"),
    )
    .unwrap() else {
        panic!("must resolve")
    };
    let fact = &result.operation_description.as_ref().unwrap().facts["functions"];
    assert_eq!(
        serde_json::to_value(fact).unwrap(),
        established(&requirement)
    );
    let source = result
        .provenance
        .iter()
        .find(|p| p.property == "operation_description.facts/functions")
        .unwrap();
    assert_eq!(
        serde_json::to_value(&source.knowledge).unwrap(),
        established(&requirement)
    );
}

#[test]
fn invalid_fact_scope_and_malformed_conditions_fail_closed() {
    for value in [
        json!({"kind":"batch_output_tokens","max":300_000,"beta":"new-limit"}),
        json!({"kind":"decision_questions","min":1,"max":5}),
        json!({"kind":"embedding_dimensions","min":128,"max":3072}),
        json!({"kind":"input_tokens","max":0}),
        json!({"kind":"prior_thinking","source":"other/no-such-model","readable":true}),
        json!({"kind":"reasoning_efforts","levels":["high","high"]}),
        json!({"kind":"function_requirement","reasoning":{"mode":"automatic"}}),
        json!({"kind":"thinking_policy","policy":"disable_allowed"}),
        json!({"kind":"incompatible","left":"conversation","right":"conversation"}),
        json!({"kind":"input_tokens","max":5,"custom_expression":"yes"}),
    ] {
        assert!(
            load(json!({"slot":established(&value)})).is_err(),
            "{value:?}"
        );
    }
    assert!(load(json!({"bad/id":{"state":"unknown"}})).is_err());
    assert!(load(json!({"broken":{"state":"established","value":{"kind":"input_tokens","max":5},"evidence":[]}})).is_err());
}

#[test]
fn contradictions_require_one_disputed_slot() {
    let a = json!({"kind":"input_tokens","max":5});
    let b = json!({"kind":"input_tokens","max":10});
    assert!(load(json!({"a":established(&a),"b":established(&b)})).is_err());
    let disputed = |other: Value| {
        json!({"bounds":{"state":"disputed","alternatives":[
           {"value":a,"evidence":[common::evidence()]},{"value":other,"evidence":[common::evidence()]}
        ]}})
    };
    assert!(load(disputed(b)).is_ok());
    assert!(load(disputed(json!({"kind":"segment_tokens","max":10}))).is_err());
}
