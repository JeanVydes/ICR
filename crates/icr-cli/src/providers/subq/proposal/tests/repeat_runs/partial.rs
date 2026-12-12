use super::*;

#[test]
fn partial_surface_research_preserves_prior_offering_bindings()
-> Result<(), Box<dyn std::error::Error>> {
    let first_revision: RevisionId = "1".repeat(40).parse()?;
    let second_revision: RevisionId = "2".repeat(40).parse()?;
    let chat = report(
        52,
        "subq/raw/chat/basic",
        "/v1/chat/completions",
        "openai.chat",
        Some("subq-savant-1.4"),
        &["chat_message_shape"],
        &["chat_message_shape"],
        "observed_expected_shape",
        200,
    );
    let responses = report(
        53,
        "subq/raw/responses/basic",
        "/v1/responses",
        "openai.responses",
        Some("subq-savant-1.4"),
        &["responses_output_array", "responses_completed"],
        &["responses_output_array", "responses_completed"],
        "observed_expected_shape",
        200,
    );
    let first_reports = [chat.clone(), responses];
    let first_evidence = evidence_index(&first_reports)?;
    let empty = empty_registry()?;
    let first_phases = SubqProposalBuilder.build_phases(
        &empty,
        &first_revision,
        "partial-surface-first",
        &first_evidence,
        &first_reports,
    )?;
    let first_candidate = integrate_phases(&empty, &first_phases, &first_revision)?;

    let mut partial_chat = chat;
    partial_chat.observed_at = "2026-12-11T12:02:00Z".to_owned();
    let second_reports = [partial_chat];
    let second_evidence = evidence_index(&second_reports)?;
    let second_phases = SubqProposalBuilder.build_phases(
        &first_candidate,
        &second_revision,
        "partial-surface-second",
        &second_evidence,
        &second_reports,
    )?;
    let second_candidate = integrate_phases(&first_candidate, &second_phases, &second_revision)?;
    let offering = second_candidate
        .offerings()
        .get(&"subq/subq-savant-1.4".parse()?)
        .ok_or("model offering missing after partial research")?;
    assert_eq!(offering.bindings.len(), 2);
    assert!(
        offering
            .bindings
            .iter()
            .any(|binding| binding.surface.as_str() == "subq/responses")
    );
    Ok(())
}

#[test]
fn partial_stream_research_preserves_prior_execution_knowledge()
-> Result<(), Box<dyn std::error::Error>> {
    let first_revision: RevisionId = "3".repeat(40).parse()?;
    let second_revision: RevisionId = "4".repeat(40).parse()?;
    let chat = report(
        62,
        "subq/raw/chat/basic",
        "/v1/chat/completions",
        "openai.chat",
        Some("subq-savant-1.4"),
        &["chat_message_shape"],
        &["chat_message_shape"],
        "observed_expected_shape",
        200,
    );
    let stream = report(
        63,
        "subq/raw/chat/stream-termination",
        "/v1/chat/completions",
        "openai.chat",
        Some("subq-savant-1.4"),
        &["choice_delta_frame", "done_terminator"],
        &["choice_delta_frame", "done_terminator"],
        "observed_expected_contract",
        200,
    );
    let first_reports = [chat.clone(), stream];
    let first_evidence = evidence_index(&first_reports)?;
    let empty = empty_registry()?;
    let first_phases = SubqProposalBuilder.build_phases(
        &empty,
        &first_revision,
        "partial-stream-first",
        &first_evidence,
        &first_reports,
    )?;
    let first_candidate = integrate_phases(&empty, &first_phases, &first_revision)?;

    let mut basic_chat = chat;
    basic_chat.observed_at = "2026-12-11T12:03:00Z".to_owned();
    let second_reports = [basic_chat];
    let second_evidence = evidence_index(&second_reports)?;
    let second_phases = SubqProposalBuilder.build_phases(
        &first_candidate,
        &second_revision,
        "partial-stream-second",
        &second_evidence,
        &second_reports,
    )?;
    let second_candidate = integrate_phases(&first_candidate, &second_phases, &second_revision)?;
    let contract = second_candidate
        .contracts()
        .get(&"subq/chat/generation".parse()?)
        .ok_or("generation contract missing after partial research")?;
    let execution = serde_json::to_value(contract)?;
    let execution = execution
        .pointer("/wire/operations/0/execution")
        .and_then(serde_json::Value::as_array)
        .ok_or("execution modes missing")?;
    assert_eq!(execution.len(), 2);
    assert_eq!(execution[1]["value"]["mode"], "stream");
    Ok(())
}
