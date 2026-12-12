use super::*;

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
        proposal
            .changes
            .iter()
            .all(|change| !matches!(&change.target.entity, EntityRef::Contract(_)))
    );
    assert!(
        proposal
            .changes
            .iter()
            .all(|change| { !matches!(&change.target.entity, EntityRef::Surface(_)) })
    );
    Ok(())
}

#[test]
fn failed_endpoint_response_does_not_create_a_surface_or_wire_claim()
-> Result<(), Box<dyn std::error::Error>> {
    let reports = [report(
        8,
        "subq/raw/chat/authentication",
        "/v1/chat/completions",
        "openai.chat",
        Some("subq-savant-1.4"),
        &[],
        &["chat_message_shape"],
        "authentication_failure",
        401,
    )];
    let proposal = candidate_proposal(&reports)?;
    assert!(proposal.changes.iter().all(|change| {
        !matches!(
            &change.target.entity,
            EntityRef::Surface(id) if id.as_str() == "subq/chat"
        )
    }));
    assert!(proposal.changes.iter().all(|change| {
        !matches!(
            &change.target.entity,
            EntityRef::Contract(id) if id.as_str() == "subq/chat/generation"
        )
    }));
    Ok(())
}
