#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

//! The committed schemas are what the canonical types generate.

use std::path::Path;

#[test]
fn committed_schemas_match_generated_ones() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("schema");
    for (file, generated) in icr::schema::committed().expect("generates") {
        let path = root.join(file);
        let committed = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("reading {}: {error}", path.display()));
        assert_eq!(
            committed,
            generated,
            "{} is stale; regenerate the schemas",
            path.display()
        );
    }
}

#[test]
fn generated_schemas_are_valid_json_objects() {
    for (file, document) in icr::schema::committed().expect("generates") {
        let value: serde_json::Value =
            serde_json::from_str(&document).expect("a generated schema is JSON");
        assert!(value.is_object(), "{file}");
    }
}

#[test]
fn the_dialect_is_draft_2020_12() {
    let schema = icr::schema::schema_value_for::<icr::records::Provider>().expect("schema");
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
}
