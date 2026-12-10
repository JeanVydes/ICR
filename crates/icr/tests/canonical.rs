//! Canonical JSON: determinism, key order, and rejection of ambiguous numbers.

use icr::canonical::{CanonicalError, MAX_DEPTH, canonical_digest, canonical_json};
use serde_json::json;

#[test]
fn object_key_order_does_not_change_the_output() {
    let first = json!({ "b": 1, "a": { "y": [1, 2], "x": "é" } });
    let second = json!({ "a": { "x": "é", "y": [1, 2] }, "b": 1 });
    assert_eq!(
        canonical_json(&first).expect("canonical"),
        canonical_json(&second).expect("canonical")
    );
    assert_eq!(
        canonical_digest(&first).expect("digest"),
        canonical_digest(&second).expect("digest")
    );
}

#[test]
fn the_output_is_ordered_and_compact() {
    let value = json!({ "z": true, "a": null, "m": "text" });
    assert_eq!(
        canonical_json(&value).expect("canonical"),
        r#"{"a":null,"m":"text","z":true}"#
    );
}

#[test]
fn array_order_is_preserved_because_it_is_meaningful() {
    let ascending = json!([1, 2, 3]);
    let descending = json!([3, 2, 1]);
    assert_ne!(
        canonical_json(&ascending).expect("canonical"),
        canonical_json(&descending).expect("canonical")
    );
}

#[test]
fn strings_are_escaped_as_json_requires() {
    let value = json!({ "quote": "\"", "backslash": "\\", "newline": "\n", "unicode": "日本" });
    let text = canonical_json(&value).expect("canonical");
    assert_eq!(
        text,
        "{\"backslash\":\"\\\\\",\"newline\":\"\\n\",\"quote\":\"\\\"\",\"unicode\":\"日本\"}"
    );
    let reparsed: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    assert_eq!(reparsed, value);
}

#[test]
fn floating_point_numbers_are_rejected() {
    let value = json!({ "price": 1.5 });
    assert!(matches!(
        canonical_json(&value),
        Err(CanonicalError::Float(_))
    ));
}

#[test]
fn integers_beyond_the_exact_range_are_rejected() {
    let value: serde_json::Value = serde_json::from_str("18446744073709551615").expect("parses");
    assert!(matches!(
        canonical_json(&value),
        Err(CanonicalError::IntegerRange(_))
    ));
}

#[test]
fn nesting_is_bounded() {
    let mut value = json!(null);
    for _ in 0..=MAX_DEPTH {
        value = json!([value]);
    }
    assert!(matches!(
        canonical_json(&value),
        Err(CanonicalError::TooDeep { .. })
    ));
}

#[test]
fn digests_are_sha256_of_the_canonical_text() {
    let value = json!({ "b": [true, 2], "a": "x" });
    let text = canonical_json(&value).expect("canonical");
    assert_eq!(
        canonical_digest(&value).expect("digest"),
        norte_core::Digest::of(text.as_bytes())
    );
}
