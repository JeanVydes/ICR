//! Round-trip tests: each annotation must describe what Norte actually writes.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "test helpers may fail fast on invalid fixtures"
)]

use icr::schema::{DigestJson, ModelIdJson, ProviderIdJson, WireFamilyJson};
use norte_core::{Digest, ModelId, ProviderId, WireFamily};
use regex::Regex;
use schemars::JsonSchema;

fn assert_agrees<T: JsonSchema, N: std::fmt::Display + serde::Serialize>(norte: N) {
    let schema = icr::schema::schema_value_for::<T>().expect("schema");
    let pattern = Regex::new(schema["pattern"].as_str().expect("pattern")).expect("compiles");
    let wire = serde_json::to_value(&norte).expect("serializes");
    let text = wire
        .as_str()
        .expect("a Norte identity serializes as a string");
    let min_length = schema["minLength"].as_u64().unwrap_or(0);
    let max_length = schema["maxLength"].as_u64().unwrap_or(u64::MAX);
    let length = u64::try_from(text.len()).expect("a length fits in u64");
    assert!(pattern.is_match(text), "{text} does not match {pattern}");
    assert!(
        length >= min_length,
        "{text} is shorter than the schema allows"
    );
    assert!(
        length <= max_length,
        "{text} is longer than the schema allows"
    );
}

#[test]
fn provider_id_annotation_matches_norte() {
    assert_agrees::<ProviderIdJson, _>(ProviderId::new("example-cloud").expect("valid"));
    assert_agrees::<ProviderIdJson, _>(ProviderId::new("openai").expect("valid"));
}

#[test]
fn model_id_annotation_matches_norte() {
    assert_agrees::<ModelIdJson, _>(ModelId::new("gpt-4o-2024-08-06").expect("valid"));
    assert_agrees::<ModelIdJson, _>(ModelId::new("models/gemini-2.5-pro").expect("valid"));
    assert_agrees::<ModelIdJson, _>(ModelId::new("claude:3@beta").expect("valid"));
}

#[test]
fn wire_family_annotation_matches_norte() {
    assert_agrees::<WireFamilyJson, _>(WireFamily::new("openai-chat").expect("valid"));
    assert_agrees::<WireFamilyJson, _>(WireFamily::new("gemini.generate").expect("valid"));
}

#[test]
fn digest_annotation_matches_norte() {
    assert_agrees::<DigestJson, _>(Digest::of(b"evidence bytes"));
}

#[test]
fn annotations_reject_what_norte_rejects() {
    assert!(ProviderId::new("Example Cloud").is_err());
    assert!(ModelId::new("model id").is_err());
    assert!(WireFamily::new("openai/chat").is_err());
}
