#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

//! Identifier grammar, deserialization and schema agreement.

use icr::identity::{
    InvalidIdentifier, MAX_IDENTIFIER_BYTES, ModelKey, RevisionId, SourceId, validate_name,
};
use regex::Regex;

/// The pattern the identifier schema publishes.
const SCHEMA_PATTERN: &str = "^[a-z0-9][a-z0-9._-]*(/[a-z0-9][a-z0-9._-]*)*$";

#[test]
fn grammar_accepts_expected_names() {
    for value in [
        "a",
        "example",
        "openai/gpt-4o",
        "a.b_c-1/2x",
        "0",
        "a-9_z.0",
    ] {
        assert!(validate_name(value).is_ok(), "{value}");
    }
}

#[test]
fn grammar_rejects_invalid_names() {
    for value in [
        "", "..", "../etc", "a/../b", "a//b", "/a", "a/", "A", "a b", "-a", "_a", ".a", "a/../",
        "é",
    ] {
        assert!(validate_name(value).is_err(), "{value:?}");
    }
}

#[test]
fn oversized_identifiers_are_rejected() {
    let at_limit = "a".repeat(MAX_IDENTIFIER_BYTES);
    let over_limit = "a".repeat(MAX_IDENTIFIER_BYTES + 1);
    assert!(validate_name(&at_limit).is_ok());
    assert!(validate_name(&over_limit).is_err());
}

#[test]
fn schema_pattern_agrees_with_the_constructor() {
    let pattern = Regex::new(SCHEMA_PATTERN).expect("the published pattern compiles");
    let alphabet = ['a', '0', '-', '_', '.', '/', 'Z', ' '];
    let mut corpus = vec![
        String::new(),
        "a".repeat(MAX_IDENTIFIER_BYTES),
        "a".repeat(MAX_IDENTIFIER_BYTES + 1),
        "../etc".to_owned(),
    ];
    for length in 0..=4 {
        let mut current = vec![String::new()];
        for _ in 0..length {
            current = current
                .into_iter()
                .flat_map(|prefix| {
                    alphabet.iter().map(move |byte| {
                        let mut next = prefix.clone();
                        next.push(*byte);
                        next
                    })
                })
                .collect();
        }
        corpus.extend(current);
    }
    for value in corpus {
        let by_constructor = validate_name(&value).is_ok();
        let by_schema =
            pattern.is_match(&value) && !value.is_empty() && value.len() <= MAX_IDENTIFIER_BYTES;
        assert_eq!(by_constructor, by_schema, "{value:?}");
    }
}

#[test]
fn identifiers_deserialize_through_the_constructor() {
    let parsed: ModelKey = serde_json::from_str("\"example-lab/model-x\"").expect("valid");
    assert_eq!(parsed.as_str(), "example-lab/model-x");
    assert!(serde_json::from_str::<ModelKey>("\"../model-x\"").is_err());
    assert!(serde_json::from_str::<ModelKey>("\"\"").is_err());
    assert!(serde_json::from_str::<SourceId>("\"a//b\"").is_err());
}

#[test]
fn identifiers_serialize_as_plain_strings() {
    let id: SourceId = "example/docs".parse().expect("valid");
    assert_eq!(
        serde_json::to_string(&id).expect("serializes"),
        "\"example/docs\""
    );
}

#[test]
fn invalid_identifier_is_reported_by_the_constructor() {
    let error: InvalidIdentifier = "A".parse::<ModelKey>().expect_err("invalid");
    assert_eq!(error, InvalidIdentifier);
}

#[test]
fn revision_ids_accept_git_object_widths() {
    assert!("a".repeat(40).parse::<RevisionId>().is_ok());
    assert!("b".repeat(64).parse::<RevisionId>().is_ok());
    for value in [
        String::new(),
        "a".repeat(39),
        "A".repeat(40),
        "g".repeat(40),
        "a".repeat(65),
    ] {
        assert!(value.parse::<RevisionId>().is_err(), "{value}");
    }
}

#[test]
fn revision_id_schema_matches_the_constructor() {
    let schema = icr::schema::schema_value_for::<RevisionId>().expect("schema");
    let sha1 =
        Regex::new(schema["anyOf"][0]["pattern"].as_str().expect("pattern")).expect("compiles");
    let sha256 =
        Regex::new(schema["anyOf"][1]["pattern"].as_str().expect("pattern")).expect("compiles");
    assert!(sha1.is_match(&"a".repeat(40)));
    assert!(sha256.is_match(&"a".repeat(64)));
    assert!(!sha1.is_match(&"A".repeat(40)));
}

#[test]
fn identifier_schema_publishes_the_grammar() {
    let schema = icr::schema::schema_value_for::<ModelKey>().expect("schema");
    assert_eq!(schema["type"], "string");
    assert_eq!(schema["maxLength"], MAX_IDENTIFIER_BYTES);
    assert_eq!(schema["pattern"], SCHEMA_PATTERN);
}
