use super::*;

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
