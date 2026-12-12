use super::merge_value;
use icr::integration::{EntityRef, Mutation};

#[test]
fn sparse_knowledge_array_updates_the_matching_value_not_the_first_index() {
    let existing = serde_json::json!({
        "execution": [
            {"state":"established","value":"unary","evidence":[{"kind":"observation","observation":"subq/observation/old-unary","assertion":"execution"}]},
            {"state":"established","value":"stream","evidence":[{"kind":"observation","observation":"subq/observation/old-stream","assertion":"execution"}]}
        ]
    });
    let incoming = serde_json::json!({
        "execution": [
            {"state":"established","value":"stream","evidence":[{"kind":"observation","observation":"subq/observation/new-stream","assertion":"execution"}]}
        ]
    });
    let entity = EntityRef::Surface("subq/chat".parse().expect("surface id"));
    let mut changes = Vec::new();

    merge_value(&existing, &incoming, &entity, &mut Vec::new(), &mut changes)
        .expect("merge sparse array");

    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].target.pointer.as_str(), "/execution/1");
    assert!(matches!(&changes[0].mutation, Mutation::Establish { .. }));
}

#[test]
fn sparse_composite_array_updates_the_matching_operation() {
    let old_generation = serde_json::json!({
        "operation":"generation",
        "transport":{
            "state":"established",
            "value":"http",
            "evidence":[{"kind":"observation","observation":"subq/observation/old-generation","assertion":"transport"}]
        },
        "execution":[],
        "request_schema":null,
        "response_schema":null
    });
    let old_embedding = serde_json::json!({
        "operation":"embedding",
        "transport":{
            "state":"established",
            "value":"http",
            "evidence":[{"kind":"observation","observation":"subq/observation/old-embedding","assertion":"transport"}]
        },
        "execution":[],
        "request_schema":null,
        "response_schema":null
    });
    let incoming_embedding = serde_json::json!({
        "operation":"embedding",
        "transport":{
            "state":"established",
            "value":"http",
            "evidence":[{"kind":"observation","observation":"subq/observation/new-embedding","assertion":"transport"}]
        },
        "execution":[],
        "request_schema":null,
        "response_schema":null
    });
    let existing = serde_json::json!({"wire":{"operations":[old_generation, old_embedding]}});
    let incoming = serde_json::json!({"wire":{"operations":[incoming_embedding]}});
    let entity = EntityRef::Contract("subq/chat/generation".parse().expect("contract id"));
    let mut changes = Vec::new();

    merge_value(&existing, &incoming, &entity, &mut Vec::new(), &mut changes)
        .expect("merge sparse composite array");

    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].target.pointer.as_str(),
        "/wire/operations/1/transport"
    );
    assert!(matches!(&changes[0].mutation, Mutation::Establish { .. }));
    assert_eq!(
        existing.pointer("/wire/operations/0"),
        Some(&old_generation),
        "Generation must remain unchanged"
    );
}

#[test]
fn partial_operation_update_preserves_existing_schema_ids() {
    let existing = serde_json::json!({
        "wire":{"operations":[{
            "operation":"generation",
            "transport":{
                "state":"established",
                "value":"http",
                "evidence":[{"kind":"observation","observation":"subq/observation/old","assertion":"transport"}]
            },
            "execution":[],
            "request_schema":"subq/schema/request-v1",
            "response_schema":"subq/schema/response-v1"
        }]}
    });
    let incoming = serde_json::json!({
        "wire":{"operations":[{
            "operation":"generation",
            "transport":{
                "state":"established",
                "value":"http",
                "evidence":[{"kind":"observation","observation":"subq/observation/new","assertion":"transport"}]
            },
            "execution":[]
        }]}
    });
    let entity = EntityRef::Contract("subq/chat/generation".parse().expect("contract id"));
    let mut changes = Vec::new();

    merge_value(&existing, &incoming, &entity, &mut Vec::new(), &mut changes)
        .expect("merge partial operation");

    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].target.pointer.as_str(),
        "/wire/operations/0/transport"
    );
    assert!(matches!(&changes[0].mutation, Mutation::Establish { .. }));
}
