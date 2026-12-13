use super::*;

fn established(value: &str, observation: &str) -> Value {
    serde_json::json!({
        "state":"established",
        "value":value,
        "evidence":[{
            "kind":"observation",
            "observation":observation,
            "assertion":"generation"
        }]
    })
}

fn surface() -> Result<EntityRef, Box<dyn std::error::Error>> {
    Ok(EntityRef::Surface("subq/chat".parse()?))
}

#[test]
fn changed_research_disputes_without_discarding_existing_support()
-> Result<(), Box<dyn std::error::Error>> {
    let existing = established("sse", "subq/observation/old");
    let incoming = established("json", "subq/observation/new");
    let mut changes = Vec::new();
    merge_knowledge(
        &existing,
        &incoming,
        &surface()?,
        &["routes".to_owned(), "inference".to_owned()],
        &mut changes,
    )
    .map_err(std::io::Error::other)?;
    let change = changes.first().ok_or("missing dispute mutation")?;
    assert!(matches!(change.mutation, Mutation::Dispute { .. }));
    let operation = change
        .mutation
        .knowledge_operation()
        .ok_or("dispute was not semantic")?;
    let disputed = crate::integration::apply_knowledge_operation(&existing, &operation)?;
    assert_eq!(disputed["state"], "disputed");
    assert_eq!(disputed["alternatives"].as_array().map(Vec::len), Some(2));
    assert!(
        disputed["alternatives"]
            .to_string()
            .contains("subq/observation/old")
    );
    Ok(())
}

#[test]
fn matching_disputed_value_attaches_evidence_to_that_alternative()
-> Result<(), Box<dyn std::error::Error>> {
    let existing = serde_json::json!({
        "state":"disputed",
        "alternatives":[
            {"value":"sse","evidence":[{"kind":"observation","observation":"subq/observation/old","assertion":"generation"}]},
            {"value":"json","evidence":[{"kind":"observation","observation":"subq/observation/other","assertion":"generation"}]}
        ]
    });
    let incoming = established("json", "subq/observation/new");
    let mut changes = Vec::new();
    merge_knowledge(
        &existing,
        &incoming,
        &surface()?,
        &["generation".to_owned(), "wire".to_owned()],
        &mut changes,
    )
    .map_err(std::io::Error::other)?;
    let change = changes.first().ok_or("missing evidence mutation")?;
    assert!(matches!(
        &change.mutation,
        Mutation::AttachEvidence { alternative: Some(value), .. } if value == "\"json\""
    ));
    let operation = change
        .mutation
        .knowledge_operation()
        .ok_or("evidence update was not semantic")?;
    let updated = crate::integration::apply_knowledge_operation(&existing, &operation)?;
    assert!(
        updated["alternatives"][1]["evidence"]
            .to_string()
            .contains("subq/observation/new")
    );
    Ok(())
}
