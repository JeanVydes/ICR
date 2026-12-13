//! Runnable, synthetic examples of harness-independent domain contributions.
//!
//! These records exist only in the test fixture; they are never added to the
//! canonical Registry.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "synthetic example fixtures are expected to be well-formed"
)]

mod common;

use common::{dataset_dir, evidence, observation_evidence, valid_dataset};
use icr::{
    Registry,
    canonical::canonical_digest,
    evidence::EvidenceRefs,
    identity::RevisionId,
    integration::{
        EntityRef, ExpectedState, Mutation, PROPOSAL_SCHEMA_VERSION, PropertyPointer, PropertyRef,
        Proposal, ProposalId, ProposalOrigin, ProposalPayload, ProposedChange, merge_partial,
    },
};

fn proposal(id: &str, changes: Vec<ProposedChange>) -> Proposal {
    Proposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: ProposalId::new(id).expect("valid synthetic proposal id"),
        base: "a".repeat(40).parse::<RevisionId>().expect("valid base"),
        origin: ProposalOrigin::Contributor {
            contributor: "independent-synthetic-contributor".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid timestamp"),
        changes,
    }
}

fn partial(base: &Registry, entity: EntityRef, value: &serde_json::Value, id: &str) -> Registry {
    let document = serde_json::to_value(base).expect("serializes base Registry");
    let changes = merge_partial(&document, entity, value).expect("builds partial proposal");
    let proposal = proposal(id, changes);
    common::integration::integrate_now(base, &proposal)
        .expect("validates and integrates synthetic contribution")
        .candidate
}
fn lifecycle(registry: &Registry) -> serde_json::Value {
    serde_json::to_value(
        &registry
            .providers()
            .get(&"example-cloud".parse().expect("provider id"))
            .expect("synthetic provider")
            .lifecycle,
    )
    .expect("serializes lifecycle")
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one synthetic walkthrough intentionally exercises the entire domain contribution flow"
)]
fn synthetic_contributor_updates_records_attaches_evidence_and_resolves_a_dispute() {
    let dir = dataset_dir("contribution-domain-examples");
    valid_dataset(&dir);
    let base = Registry::load(&dir).expect("loads synthetic Registry");

    // Renaming a global model leaves its knowledge untouched.
    let model_id: icr::identity::ModelKey = "example-lab/model-x".parse().expect("model id");
    let model = partial(
        &base,
        EntityRef::Model(model_id.clone()),
        &serde_json::json!({"name":"Model X Revised"}),
        "synthetic/model-name",
    );
    let model_record = serde_json::to_value(
        model
            .models()
            .get(&model_id)
            .expect("model remains present"),
    )
    .expect("serializes model");
    assert_eq!(model_record["name"], "Model X Revised");
    assert_eq!(
        model_record["lifecycle"],
        serde_json::json!({"state":"unknown"})
    );

    // Add an offering binding to an existing synthetic surface and contract.
    let offering_id: icr::identity::OfferingId =
        "example-cloud/unlisted-model".parse().expect("offering id");
    let offering = partial(
        &base,
        EntityRef::Offering(offering_id.clone()),
        &serde_json::json!({
            "id":"example-cloud/unlisted-model",
            "provider":"example-cloud",
            "model":{"state":"unknown"},
            "bindings":[{
                "surface":"example-cloud/chat",
                "model_id":"unlisted-model-id",
                "contract":"example-cloud/model-x-chat"
            }],
            "lifecycle":{"state":"unknown"}
        }),
        "synthetic/new-offering",
    );
    let offering_record = serde_json::to_value(
        offering
            .offerings()
            .get(&offering_id)
            .expect("offering remains present"),
    )
    .expect("serializes offering");
    assert_eq!(
        offering_record["bindings"][0]["model_id"],
        "unlisted-model-id"
    );
    assert_eq!(
        offering_record["lifecycle"],
        serde_json::json!({"state":"unknown"})
    );

    // Attach a second source locator while preserving the established route.
    let surface_id: icr::identity::SurfaceId = "example-cloud/chat".parse().expect("surface id");
    let surface = partial(
        &base,
        EntityRef::Surface(surface_id.clone()),
        &serde_json::json!({"routes":{"inference":{
            "state":"established",
            "value":"/chat/completions",
            "evidence":[evidence(), {
                "kind":"source",
                "revision":"example-cloud/docs-r1",
                "locator":{"kind":"section","heading":"Inference route"}
            }]
        }}}),
        "synthetic/route-evidence",
    );
    let surface_record = serde_json::to_value(
        surface
            .surfaces()
            .get(&surface_id)
            .expect("surface remains present"),
    )
    .expect("serializes surface");
    assert_eq!(
        surface_record["routes"]["inference"]["value"],
        "/chat/completions"
    );
    assert_eq!(
        surface_record["routes"]["inference"]["evidence"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );

    // Establish an unknown contract capability and reload the Registry.
    let contract_id: icr::identity::ContractId =
        "example-cloud/model-x-chat".parse().expect("contract id");
    let contract = partial(
        &base,
        EntityRef::Contract(contract_id.clone()),
        &serde_json::json!({"generation":{"tools":{"calling":{
            "state":"established",
            "value":true,
            "evidence":[evidence()]
        }}}}),
        "synthetic/tool-capability",
    );
    let contract_record = serde_json::to_value(
        contract
            .contracts()
            .get(&contract_id)
            .expect("contract remains present"),
    )
    .expect("serializes contract");
    assert_eq!(
        contract_record["generation"]["tools"]["calling"]["value"],
        true
    );
    assert_eq!(
        contract_record["wire"]["operations"][0]["request_schema"],
        serde_json::Value::Null
    );
    let reloaded: Registry = serde_json::from_value(
        serde_json::to_value(contract).expect("serializes candidate Registry"),
    )
    .expect("reloads the candidate Registry");
    assert_eq!(reloaded.contracts().len(), 1);

    // Add an independently evidenced, synthetic quirk assertion.
    let quirk = partial(
        &base,
        EntityRef::Contract(contract_id.clone()),
        &serde_json::json!({"quirks":{"assertions":[{
            "surface":"example-cloud/chat",
            "operation":"generation",
            "scope":{"validity":{}},
            "deviation":{"value":"no_seed","evidence":[observation_evidence()]}
        }]}}),
        "synthetic/quirk-assertion",
    );
    let quirk_record = serde_json::to_value(
        quirk
            .contracts()
            .get(&contract_id)
            .expect("contract remains present"),
    )
    .expect("serializes contract");
    assert_eq!(
        quirk_record["quirks"]["assertions"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert!(
        quirk_record["quirks"]["assertions"]
            .as_array()
            .expect("assertions")
            .iter()
            .any(|assertion| assertion["deviation"]["value"] == "no_seed")
    );

    // Record a contradiction, then explicitly resolve one alternative.
    let provider = EntityRef::Provider("example-cloud".parse().expect("provider id"));
    let lifecycle_before = lifecycle(&base);
    assert_eq!(lifecycle_before["state"], "established");
    let evidence_refs = EvidenceRefs::new([
        serde_json::from_value(observation_evidence()).expect("valid observation reference")
    ])
    .expect("non-empty evidence");
    let disputed = common::integration::integrate_now(
        &base,
        &proposal(
            "synthetic/lifecycle-dispute",
            vec![ProposedChange {
                target: PropertyRef::new(
                    provider.clone(),
                    PropertyPointer::parse("/lifecycle").expect("pointer"),
                ),
                expected: ExpectedState::Present {
                    digest: canonical_digest(&lifecycle_before).expect("canonical state"),
                },
                mutation: Mutation::Dispute {
                    payload: ProposalPayload::new(serde_json::json!("retired"))
                        .expect("bounded claim"),
                    evidence: evidence_refs.clone(),
                },
            }],
        ),
    )
    .expect("records contradictory evidence");
    assert_eq!(
        serde_json::to_value(&disputed.candidate).expect("serializes dispute")["providers"]["example-cloud"]
            ["lifecycle"]["state"],
        "disputed"
    );
    let disputed_value = serde_json::to_value(
        &disputed
            .candidate
            .providers()
            .get(&"example-cloud".parse().expect("provider id"))
            .expect("provider")
            .lifecycle,
    )
    .expect("serializes disputed knowledge");
    let alternative = disputed_value["alternatives"]
        .as_array()
        .expect("alternatives")
        .iter()
        .find(|item| item["value"] == "retired")
        .expect("new alternative");
    let alternative_value =
        serde_json::to_string(&alternative["value"]).expect("canonical alternative value");
    let resolved = common::integration::integrate_now(
        &disputed.candidate,
        &proposal(
            "synthetic/lifecycle-resolution",
            vec![ProposedChange {
                target: PropertyRef::new(
                    provider,
                    PropertyPointer::parse("/lifecycle").expect("pointer"),
                ),
                expected: ExpectedState::Present {
                    digest: canonical_digest(&disputed_value).expect("dispute digest"),
                },
                mutation: Mutation::ResolveDispute {
                    alternative: alternative_value,
                    evidence: evidence_refs,
                },
            }],
        ),
    )
    .expect("explicitly resolves dispute");
    let resolved_lifecycle = lifecycle(&resolved.candidate);
    assert_eq!(resolved_lifecycle["state"], "established");
    assert_eq!(resolved_lifecycle["value"], "retired");
}
