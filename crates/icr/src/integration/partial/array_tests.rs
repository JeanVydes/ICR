use super::merge_value;
use crate::integration::{EntityRef, Mutation};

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
        "operation":"embeddings",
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
        "operation":"embeddings",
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

#[test]
fn offering_bindings_are_matched_by_typed_surface_identity() {
    let existing = serde_json::json!({
        "bindings": [{
            "surface": "example-cloud/chat",
            "model_id": "model-v1",
            "contract": "example-cloud/model-x-chat"
        }]
    });
    let incoming = serde_json::json!({
        "bindings": [{
            "surface": "example-cloud/chat",
            "model_id": "model-v2",
            "contract": "example-cloud/model-x-chat"
        }]
    });
    let entity = EntityRef::Offering("example-cloud/model-x".parse().expect("offering id"));
    let mut changes = Vec::new();

    merge_value(&existing, &incoming, &entity, &mut Vec::new(), &mut changes)
        .expect("merge the matching binding");

    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].target.pointer.as_str(), "/bindings/0/model_id");
    assert!(matches!(&changes[0].mutation, Mutation::Set { .. }));
}

#[test]
fn ambiguous_existing_domain_identity_is_rejected() {
    let duplicate = serde_json::json!({
        "surface": "example-cloud/chat",
        "model_id": "model-v1",
        "contract": "example-cloud/model-x-chat"
    });
    let existing = serde_json::json!({ "bindings": [duplicate.clone(), duplicate.clone()] });
    let incoming = serde_json::json!({ "bindings": [duplicate] });
    let entity = EntityRef::Offering("example-cloud/model-x".parse().expect("offering id"));

    let error = merge_value(
        &existing,
        &incoming,
        &entity,
        &mut Vec::new(),
        &mut Vec::new(),
    )
    .expect_err("ambiguous identity cannot be guessed");

    assert!(error.contains("conflicts"), "{error}");
}

#[test]
fn disputed_array_claims_are_rejected_without_dropping_alternatives() {
    let existing = serde_json::json!({
        "execution": [{
            "state":"established",
            "value":{"mode":"unary"},
            "evidence":[{"kind":"observation","observation":"test/observation/old","assertion":"execution"}]
        }]
    });
    let incoming = serde_json::json!({
        "execution": [{
            "state":"disputed",
            "alternatives":[
                {"value":{"mode":"stream"},"evidence":[{"kind":"observation","observation":"test/observation/a","assertion":"execution"}]},
                {"value":{"mode":"duplex"},"evidence":[{"kind":"observation","observation":"test/observation/b","assertion":"execution"}]}
            ]
        }]
    });
    let entity = EntityRef::Surface("example-cloud/chat".parse().expect("surface id"));
    let mut changes = Vec::new();

    let error = merge_value(&existing, &incoming, &entity, &mut Vec::new(), &mut changes)
        .expect_err("a dispute has no single value identity in this array");

    assert!(error.contains("disputed entry"), "{error}");
    assert!(
        changes.is_empty(),
        "a rejected merge yields no partial changes"
    );
}

#[test]
fn composite_append_with_knowledge_is_one_guarded_array_write() {
    let old_generation = serde_json::json!({
        "operation":"generation",
        "transport":{
            "state":"established",
            "value":"http",
            "evidence":[{"kind":"observation","observation":"test/observation/existing","assertion":"transport"}]
        },
        "execution":[],
        "request_schema":"example/request-v1",
        "response_schema":"example/response-v1"
    });
    let new_embeddings = serde_json::json!({
        "operation":"embeddings",
        "transport":{
            "state":"established",
            "value":"http",
            "evidence":[{"kind":"observation","observation":"test/observation/new","assertion":"transport"}]
        },
        "execution":[],
        "request_schema":"example/embedding-request-v1",
        "response_schema":"example/embedding-response-v1"
    });
    let existing = serde_json::json!({"wire":{"operations":[old_generation.clone()]}});
    let incoming = serde_json::json!({"wire":{"operations":[new_embeddings.clone()]}});
    let entity = EntityRef::Contract("example-cloud/chat".parse().expect("contract id"));
    let mut changes = Vec::new();

    merge_value(&existing, &incoming, &entity, &mut Vec::new(), &mut changes)
        .expect("append a complete operation");

    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].target.pointer.as_str(), "/wire/operations");
    assert!(matches!(&changes[0].mutation, Mutation::Set { .. }));
    assert_eq!(
        crate::integration::overlaps(&changes),
        Vec::<crate::integration::Overlap>::new()
    );

    let mut candidate = existing.clone();
    let target = changes[0].target.pointer.segments();
    let classified = crate::integration::classify(&candidate, &target);
    let current = crate::integration::document::get_at(&candidate, &target).cloned();
    let crate::integration::SemanticTarget::Ancestor {
        knowledge_below, ..
    } = classified
    else {
        panic!("the operation collection contains existing knowledge");
    };
    crate::integration::apply_ancestor(
        &mut candidate,
        &target,
        current.as_ref(),
        &knowledge_below,
        &changes[0].mutation,
    )
    .expect("guarded append preserves prior knowledge");

    assert_eq!(candidate["wire"]["operations"][0], old_generation);
    assert_eq!(candidate["wire"]["operations"][1], new_embeddings);
}
#[test]
fn quirk_array_identity_includes_the_domain_category() {
    let assertion = |quirk: &str| {
        serde_json::json!({
            "surface":"example-cloud/chat",
            "operation":"generation",
            "scope":{"validity":{}},
            "deviation":{
                "value":quirk,
                "evidence":[{
                    "kind":"source",
                    "revision":"example-cloud/docs-r1",
                    "locator":{"kind":"section","heading":"Quirks"}
                }]
            }
        })
    };
    let first = assertion("no_stream_usage");
    let second = assertion("no_prompt_cache_key");
    let existing = serde_json::json!({"quirks":{"assertions":[first.clone()]}});
    let incoming = serde_json::json!({"quirks":{"assertions":[second.clone()]}});
    let entity = EntityRef::Contract("example-cloud/chat".parse().expect("contract id"));
    let mut changes = Vec::new();

    merge_value(&existing, &incoming, &entity, &mut Vec::new(), &mut changes)
        .expect("distinct quirk categories coexist");

    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].target.pointer.as_str(), "/quirks/assertions");
    let Mutation::Set { payload } = &changes[0].mutation else {
        panic!("adding an assertion is one guarded collection update");
    };
    assert_eq!(payload.as_value(), &serde_json::json!([first, second]));
}
