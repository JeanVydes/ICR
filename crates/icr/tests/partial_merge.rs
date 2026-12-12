//! End-to-end regressions for domain-owned partial contribution merging.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the synthetic dataset fixture is expected to be valid"
)]

mod common;

use common::{dataset_dir, evidence, observation_evidence, valid_dataset};
use icr::{
    Registry,
    identity::RevisionId,
    integration::{
        EntityRef, PROPOSAL_SCHEMA_VERSION, Proposal, ProposalId, ProposalOrigin, merge_partial,
    },
};

#[test]
fn partial_wire_operation_update_preserves_schema_ids_claims_and_evidence() {
    let dir = dataset_dir("partial-wire-operation");
    valid_dataset(&dir);
    let original = Registry::load(&dir).expect("loads fixture registry");
    let mut base_document = serde_json::to_value(original).expect("serializes registry");
    let contract_id = "example-cloud/model-x-chat";
    let operation = &mut base_document["contracts"][contract_id]["wire"]["operations"][0];
    operation["request_schema"] = serde_json::json!("example/request-v1");
    operation["response_schema"] = serde_json::json!("example/response-v1");
    let base: Registry = serde_json::from_value(base_document.clone())
        .expect("schema identifiers are valid contract metadata");

    let incoming = serde_json::json!({
        "wire": {
            "operations": [{
                "operation": "generation",
                "transport": {
                    "state": "established",
                    "value": "http",
                    "evidence": [evidence(), observation_evidence()]
                }
            }]
        }
    });
    let entity = EntityRef::Contract(contract_id.parse().expect("valid contract id"));
    let changes = merge_partial(&base_document, entity, &incoming).expect("builds partial update");
    assert_eq!(
        changes.len(),
        1,
        "only the targeted knowledge claim changes"
    );
    assert_eq!(
        changes[0].target.pointer.as_str(),
        "/wire/operations/0/transport"
    );

    let proposal = Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: ProposalId::new("partial-operation-update").expect("valid proposal id"),
        base: "a"
            .repeat(40)
            .parse::<RevisionId>()
            .expect("valid revision"),
        origin: ProposalOrigin::Contributor {
            contributor: "synthetic-external-contributor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid timestamp"),
        changes,
    };
    let integrated = common::integration::integrate_now(&base, &proposal)
        .expect("integrates against the declared base");
    let candidate = serde_json::to_value(integrated.candidate).expect("serializes candidate");
    let updated = &candidate["contracts"][contract_id]["wire"]["operations"][0];

    assert_eq!(updated["request_schema"], "example/request-v1");
    assert_eq!(updated["response_schema"], "example/response-v1");
    assert_eq!(
        updated["execution"],
        base_document["contracts"][contract_id]["wire"]["operations"][0]["execution"]
    );
    assert_eq!(updated["transport"]["state"], "established");
    assert_eq!(updated["transport"]["value"], "http");
    assert_eq!(
        updated["transport"]["evidence"].as_array().map(Vec::len),
        Some(2)
    );
}

#[test]
fn repeated_identical_quirks_remain_mergeable_after_registry_consolidation() {
    let dir = dataset_dir("partial-identical-quirks");
    valid_dataset(&dir);
    let registry = Registry::load(&dir).expect("loads fixture registry");
    let mut document = serde_json::to_value(&registry).expect("serializes registry");
    let assertions = document["contracts"]["example-cloud/model-x-chat"]["quirks"]["assertions"]
        .as_array_mut()
        .expect("quirk assertions");
    let repeated = assertions[0].clone();
    assertions.push(repeated.clone());
    let incoming = serde_json::json!({"quirks": {"assertions": [repeated]}});

    let changes = merge_partial(
        &document,
        EntityRef::Contract("example-cloud/model-x-chat".parse().expect("contract id")),
        &incoming,
    )
    .expect("identical repeated assertions have a deterministic identity");
    assert_eq!(changes.len(), 0);
}
