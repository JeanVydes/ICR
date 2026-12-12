use super::*;

#[test]
fn repeat_research_attaches_new_evidence_to_existing_records()
-> Result<(), Box<dyn std::error::Error>> {
    let first_revision: RevisionId = "a".repeat(40).parse()?;
    let second_revision: RevisionId = "b".repeat(40).parse()?;
    let first_report = report(
        40,
        "subq/raw/chat/basic",
        "/v1/chat/completions",
        "openai.chat",
        Some("subq-savant-1.4"),
        &["chat_message_shape"],
        &["chat_message_shape"],
        "observed_expected_shape",
        200,
    );
    let first_reports = [first_report.clone()];
    let first_evidence = evidence_index(&first_reports)?;
    let first_phases = SubqProposalBuilder.build_phases(
        &empty_registry()?,
        &first_revision,
        "repeat-run-first",
        &first_evidence,
        &first_reports,
    )?;
    let first_candidate = integrate_phases(&empty_registry()?, &first_phases, &first_revision)?;

    let mut second_report = first_report;
    second_report.observed_at = "2026-12-11T12:01:00Z".to_owned();
    let second_reports = [second_report];
    let second_evidence = evidence_index(&second_reports)?;
    let second_phases = SubqProposalBuilder.build_phases(
        &first_candidate,
        &second_revision,
        "repeat-run-second",
        &second_evidence,
        &second_reports,
    )?;
    assert_eq!(second_phases.len(), 2);
    assert!(
        second_phases[0]
            .changes
            .iter()
            .all(|change| matches!(change.mutation, Mutation::Set { .. }))
    );
    assert!(
        second_phases[1]
            .changes
            .iter()
            .all(|change| change.mutation.is_knowledge_operation())
    );

    let second_candidate = integrate_phases(&first_candidate, &second_phases, &second_revision)?;
    let final_document = serde_json::to_value(second_candidate)?;
    let evidence = final_document
        .pointer("/contracts/subq~1chat~1generation/generation/input/text/evidence")
        .and_then(serde_json::Value::as_array)
        .ok_or("updated contract evidence is missing")?;
    assert_eq!(evidence.len(), 2);
    assert_ne!(evidence[0]["observation"], evidence[1]["observation"]);
    Ok(())
}

#[test]
fn repeat_research_can_add_a_surface_and_extend_an_existing_offering()
-> Result<(), Box<dyn std::error::Error>> {
    let first_revision: RevisionId = "c".repeat(40).parse()?;
    let second_revision: RevisionId = "d".repeat(40).parse()?;
    let chat = report(
        50,
        "subq/raw/chat/basic",
        "/v1/chat/completions",
        "openai.chat",
        Some("subq-savant-1.4"),
        &["chat_message_shape"],
        &["chat_message_shape"],
        "observed_expected_shape",
        200,
    );
    let first_reports = [chat.clone()];
    let first_evidence = evidence_index(&first_reports)?;
    let empty = empty_registry()?;
    let first_phases = SubqProposalBuilder.build_phases(
        &empty,
        &first_revision,
        "surface-run-first",
        &first_evidence,
        &first_reports,
    )?;
    let first_candidate = integrate_phases(&empty, &first_phases, &first_revision)?;

    let responses = report(
        51,
        "subq/raw/responses/basic",
        "/v1/responses",
        "openai.responses",
        Some("subq-savant-1.4"),
        &["responses_output_array", "responses_completed"],
        &["responses_output_array", "responses_completed"],
        "observed_expected_shape",
        200,
    );
    let second_reports = [chat, responses];
    let second_evidence = evidence_index(&second_reports)?;
    let second_phases = SubqProposalBuilder.build_phases(
        &first_candidate,
        &second_revision,
        "surface-run-second",
        &second_evidence,
        &second_reports,
    )?;
    let second_candidate = integrate_phases(&first_candidate, &second_phases, &second_revision)?;
    let offering = second_candidate
        .offerings()
        .get(&"subq/subq-savant-1.4".parse()?)
        .ok_or("model offering missing after repeat research")?;
    assert_eq!(offering.bindings.len(), 2);
    assert!(
        second_candidate
            .surfaces()
            .contains_key(&"subq/responses".parse()?)
    );
    assert!(
        second_candidate
            .contracts()
            .contains_key(&"subq/responses/generation".parse()?)
    );
    Ok(())
}

#[test]
fn repeat_research_can_extend_a_knowledge_array_semantically()
-> Result<(), Box<dyn std::error::Error>> {
    let first_revision: RevisionId = "e".repeat(40).parse()?;
    let second_revision: RevisionId = "f".repeat(40).parse()?;
    let chat = report(
        60,
        "subq/raw/chat/basic",
        "/v1/chat/completions",
        "openai.chat",
        Some("subq-savant-1.4"),
        &["chat_message_shape"],
        &["chat_message_shape"],
        "observed_expected_shape",
        200,
    );
    let first_reports = [chat.clone()];
    let first_evidence = evidence_index(&first_reports)?;
    let empty = empty_registry()?;
    let first_phases = SubqProposalBuilder.build_phases(
        &empty,
        &first_revision,
        "stream-run-first",
        &first_evidence,
        &first_reports,
    )?;
    let first_candidate = integrate_phases(&empty, &first_phases, &first_revision)?;

    let stream = report(
        61,
        "subq/raw/chat/stream-termination",
        "/v1/chat/completions",
        "openai.chat",
        Some("subq-savant-1.4"),
        &["choice_delta_frame", "done_terminator"],
        &["choice_delta_frame", "done_terminator"],
        "observed_expected_contract",
        200,
    );
    let second_reports = [chat, stream];
    let second_evidence = evidence_index(&second_reports)?;
    let second_phases = SubqProposalBuilder.build_phases(
        &first_candidate,
        &second_revision,
        "stream-run-second",
        &second_evidence,
        &second_reports,
    )?;
    let second_candidate = integrate_phases(&first_candidate, &second_phases, &second_revision)?;
    let contract = second_candidate
        .contracts()
        .get(&"subq/chat/generation".parse()?)
        .ok_or("generation contract missing")?;
    let execution = serde_json::to_value(contract)?;
    let execution = execution
        .pointer("/wire/operations/0/execution")
        .and_then(serde_json::Value::as_array)
        .ok_or("execution modes missing")?;
    assert_eq!(execution.len(), 2);
    assert_eq!(
        execution.get(1).and_then(|mode| mode.get("state")),
        Some(&serde_json::json!("established"))
    );
    Ok(())
}

fn integrate_phases(
    base: &Registry,
    phases: &[icr::integration::Proposal],
    revision: &RevisionId,
) -> Result<Registry, Box<dyn std::error::Error>> {
    let mut current = base.clone();
    let mut history = icr::integration::Semantics::new();
    history.record_revision(revision.clone());
    for proposal in phases {
        current = icr::integration::integrate(&current, proposal, revision, &history)?.candidate;
        history.admit(proposal)?;
    }
    Ok(current)
}

#[path = "repeat_runs/partial.rs"]
mod partial;
