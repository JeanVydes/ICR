use super::SubqProposalBuilder;
use crate::providers::subq::probe_live::evidence_index;
use crate::research_candidate::ProposalBuilder;
use icr::{
    Registry,
    evidence::{AssertionOutcome, EvidenceIndex},
    identity::RevisionId,
    integration::{EntityRef, Mutation},
    probe::{LiveProbeReport, SdkProbeReport},
};
use std::collections::BTreeMap;

#[allow(
    clippy::too_many_arguments,
    reason = "synthetic reports expose each wire and assertion input explicitly"
)]
fn report(
    index: u64,
    probe_id: &str,
    endpoint: &str,
    wire: &str,
    model_id: Option<&str>,
    checks: &[&str],
    expected: &[&str],
    classification: &str,
    status: u16,
) -> LiveProbeReport {
    let response_sha256 = format!("{index:064x}");
    LiveProbeReport {
        probe_id: probe_id.to_owned(),
        expected_assertions: expected.iter().map(|value| (*value).to_owned()).collect(),
        endpoint: endpoint.to_owned(),
        model_id: model_id.map(str::to_owned),
        wire: wire.to_owned(),
        status,
        classification: classification.to_owned(),
        response_sha256,
        request_sha256: format!("{index:064x}"),
        request: serde_json::json!({"synthetic":true}),
        response: serde_json::json!({"synthetic":true}),
        request_evidence_base64: String::new(),
        response_evidence_base64: String::new(),
        scope: format!("subq.ai/{endpoint}"),
        observed_at: "2026-12-11T12:00:00Z".to_owned(),
        checks: checks.iter().map(|value| (*value).to_owned()).collect(),
        request_id: None,
        resource_cleanup: None,
    }
}

fn empty_registry() -> Result<Registry, Box<dyn std::error::Error>> {
    Ok(Registry::validate(
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        EvidenceIndex::default(),
    )?)
}

fn candidate_proposal(
    reports: &[LiveProbeReport],
) -> Result<icr::integration::Proposal, Box<dyn std::error::Error>> {
    let evidence = evidence_index(reports)?;
    let base = empty_registry()?;
    let revision: RevisionId = "a".repeat(40).parse()?;
    Ok(SubqProposalBuilder.build_proposal(
        &base,
        &revision,
        "synthetic-review-run",
        &evidence,
        reports,
    )?)
}

fn contract_payload(
    proposal: &icr::integration::Proposal,
    surface: &str,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    for change in &proposal.changes {
        if matches!(&change.target.entity, EntityRef::Contract(id) if id.as_str() == format!("{surface}/generation"))
            && let Mutation::Set { payload } = &change.mutation
        {
            return Ok(payload.as_value().clone());
        }
    }
    Err(format!("no generation contract for {surface}").into())
}

#[test]
fn observed_knowledge_is_integrated_after_structural_creation()
-> Result<(), Box<dyn std::error::Error>> {
    let reports = vec![report(
        10,
        "subq/raw/chat/basic",
        "/v1/chat/completions",
        "openai.chat",
        Some("subq-savant-1.4"),
        &["chat_message_shape"],
        &["chat_message_shape"],
        "observed_expected_shape",
        200,
    )];
    let evidence = evidence_index(&reports)?;
    let base = empty_registry()?;
    let revision: RevisionId = "a".repeat(40).parse()?;
    let phases = SubqProposalBuilder.build_phases(
        &base,
        &revision,
        "synthetic-phased-run",
        &evidence,
        &reports,
    )?;
    assert_eq!(phases.len(), 2);
    assert!(phases[0].changes.iter().all(|change| matches!(
        &change.mutation,
        Mutation::Set { payload } if !contains_established(payload.as_value())
    )));
    assert!(phases[1].changes.iter().all(|change| matches!(
        (&change.expected, &change.mutation),
        (
            icr::integration::ExpectedState::Present { .. },
            Mutation::Establish { .. }
        )
    )));
    assert!(phases[0].changes.iter().all(|structural| {
        phases[1]
            .changes
            .iter()
            .all(|semantic| structural.target.address() != semantic.target.address())
    }));

    let mut history = icr::integration::Semantics::new();
    history.record_revision(revision.clone());
    let first = icr::integration::integrate(&base, &phases[0], &revision, &history)?;
    history.admit(&phases[0])?;
    let final_state =
        icr::integration::integrate(&first.candidate, &phases[1], &revision, &history)?;
    let final_document = serde_json::to_value(&final_state.candidate)?;
    assert_eq!(
        final_document["contracts"]["subq/chat/generation"]["generation"]["input"]["text"]["state"],
        "established"
    );
    Ok(())
}

#[test]
fn one_model_offering_binds_chat_and_responses_contracts() -> Result<(), Box<dyn std::error::Error>>
{
    let reports = vec![
        report(
            20,
            "subq/raw/chat/basic",
            "/v1/chat/completions",
            "openai.chat",
            Some("subq-savant-1.4"),
            &["chat_message_shape"],
            &["chat_message_shape"],
            "observed_expected_shape",
            200,
        ),
        report(
            21,
            "subq/raw/responses/basic",
            "/v1/responses",
            "openai.responses",
            Some("subq-savant-1.4"),
            &["responses_output_array", "responses_completed"],
            &["responses_output_array", "responses_completed"],
            "observed_expected_shape",
            200,
        ),
    ];
    let evidence = evidence_index(&reports)?;
    let base = empty_registry()?;
    let revision: RevisionId = "a".repeat(40).parse()?;
    let phases = SubqProposalBuilder.build_phases(
        &base,
        &revision,
        "synthetic-two-surface-run",
        &evidence,
        &reports,
    )?;
    let mut history = icr::integration::Semantics::new();
    history.record_revision(revision.clone());
    let first = icr::integration::integrate(&base, &phases[0], &revision, &history)?;
    history.admit(&phases[0])?;
    let final_state =
        icr::integration::integrate(&first.candidate, &phases[1], &revision, &history)?;
    let offering = final_state
        .candidate
        .offerings()
        .get(&"subq/subq-savant-1.4".parse()?)
        .ok_or("model offering missing")?;
    assert_eq!(offering.bindings.len(), 2);
    Ok(())
}

fn contains_established(value: &serde_json::Value) -> bool {
    if value.get("state").and_then(serde_json::Value::as_str) == Some("established") {
        return true;
    }
    match value {
        serde_json::Value::Object(fields) => fields.values().any(contains_established),
        serde_json::Value::Array(items) => items.iter().any(contains_established),
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => false,
    }
}

#[test]
fn candidate_capabilities_use_only_passed_raw_assertions() -> Result<(), Box<dyn std::error::Error>>
{
    let reports = vec![
        report(
            1,
            "subq/raw/chat/basic",
            "/v1/chat/completions",
            "openai.chat",
            Some("subq-savant-1.4"),
            &["chat_message_shape"],
            &["chat_message_shape"],
            "observed_expected_shape",
            200,
        ),
        report(
            2,
            "subq/raw/chat/tool-call",
            "/v1/chat/completions",
            "openai.chat",
            Some("subq-savant-1.4"),
            &[
                "tool_call_finish_reason",
                "named_tool_call",
                "valid_tool_arguments",
            ],
            &[
                "tool_call_finish_reason",
                "named_tool_call",
                "valid_tool_arguments",
            ],
            "observed_expected_contract",
            200,
        ),
        report(
            3,
            "subq/raw/chat/stream-termination",
            "/v1/chat/completions",
            "openai.chat",
            Some("subq-savant-1.4"),
            &["choice_delta_frame", "done_terminator"],
            &["choice_delta_frame", "done_terminator"],
            "observed_expected_contract",
            200,
        ),
    ];
    let proposal = candidate_proposal(&reports)?;
    let contract = contract_payload(&proposal, "subq/chat")?;
    let generation = &contract["generation"];
    assert_eq!(generation["input"]["text"]["state"], "established");
    assert!(
        generation["input"]["text"]["value"]
            .as_bool()
            .is_some_and(|value| value)
    );
    assert_eq!(generation["output"]["text"]["state"], "established");
    assert!(
        generation["tools"]["calling"]["value"]
            .as_bool()
            .is_some_and(|value| value)
    );
    assert_eq!(generation["tools"]["arguments"]["value"], "json_string");
    assert_eq!(generation["streaming"]["framing"]["value"], "sse");
    assert_eq!(generation["streaming"]["termination"]["state"], "unknown");
    assert_eq!(generation["reasoning"]["format"]["state"], "unknown");
    assert_eq!(
        generation["limits"]["max_output_tokens"]["state"],
        "unknown"
    );
    Ok(())
}

#[test]
fn unsupported_and_indeterminate_assertions_remain_distinct_and_unclaimed()
-> Result<(), Box<dyn std::error::Error>> {
    let reports = vec![
        report(
            4,
            "subq/raw/chat/unsupported-temperature",
            "/v1/chat/completions",
            "openai.chat",
            Some("subq-savant-1.4"),
            &["precise_rejection:temperature"],
            &["parameter_supported:temperature"],
            "observed_unsupported_parameter",
            400,
        ),
        report(
            5,
            "subq/raw/chat/authentication",
            "/v1/chat/completions",
            "openai.chat",
            Some("subq-savant-1.4"),
            &[],
            &["response_has_id"],
            "authentication_failure",
            401,
        ),
    ];
    let evidence = evidence_index(&reports)?;
    let outcomes: Vec<_> = evidence
        .observations
        .values()
        .flat_map(|observation| {
            observation
                .assertions
                .iter()
                .map(|assertion| &assertion.outcome)
        })
        .collect();
    assert!(
        outcomes
            .iter()
            .any(|outcome| matches!(outcome, AssertionOutcome::Failed { .. }))
    );
    assert!(
        outcomes
            .iter()
            .any(|outcome| matches!(outcome, AssertionOutcome::Inconclusive { .. }))
    );
    let proposal = candidate_proposal(&reports)?;
    assert!(
        !proposal
            .changes
            .iter()
            .any(|change| matches!(&change.target.entity, EntityRef::Contract(_)))
    );
    Ok(())
}

#[test]
fn responses_capability_and_sdk_report_keep_distinct_scopes()
-> Result<(), Box<dyn std::error::Error>> {
    let reports = vec![report(
        6,
        "subq/raw/responses/basic",
        "/v1/responses",
        "openai.responses",
        Some("subq-savant-1.4"),
        &["responses_output_array", "responses_completed"],
        &["responses_output_array", "responses_completed"],
        "observed_expected_shape",
        200,
    )];
    let proposal = candidate_proposal(&reports)?;
    let contract = contract_payload(&proposal, "subq/responses")?;
    assert_eq!(contract["wire"]["family"], "openai.responses");
    assert_eq!(
        contract["generation"]["output"]["text"]["state"],
        "established"
    );

    let sdk_report = SdkProbeReport {
        scope: "subq.ai/subq-savant-1.4/openai.responses".to_owned(),
        completed: true,
        output_matches_expectation: true,
        output_parts: 1,
        input_tokens: Some(5),
        output_tokens: Some(1),
        resource_cleanup: Some("conversation_deleted_or_absent".to_owned()),
    };
    let encoded = serde_json::to_value(sdk_report)?;
    assert_eq!(encoded["scope"], "subq.ai/subq-savant-1.4/openai.responses");
    assert!(
        encoded["output_matches_expectation"]
            .as_bool()
            .is_some_and(|value| value)
    );
    assert_eq!(
        encoded["resource_cleanup"],
        "conversation_deleted_or_absent"
    );

    let incomplete = vec![report(
        7,
        "subq/raw/responses/basic",
        "/v1/responses",
        "openai.responses",
        Some("subq-savant-1.4"),
        &["responses_output_array"],
        &["responses_output_array", "responses_completed"],
        "observed_unexpected_shape",
        200,
    )];
    let incomplete_proposal = candidate_proposal(&incomplete)?;
    assert!(!incomplete_proposal.changes.iter().any(|change| matches!(
        &change.target.entity,
        EntityRef::Surface(id) if id.as_str() == "subq/responses"
    )));
    Ok(())
}
