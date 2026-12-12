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
