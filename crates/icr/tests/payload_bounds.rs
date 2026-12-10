//! The bounds the proposal boundary documents.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use icr::integration::{MAX_PAYLOAD_BYTES, MAX_PAYLOAD_DEPTH, ProposalPayload};

#[test]
fn a_normal_payload_is_accepted() {
    let payload =
        ProposalPayload::new(serde_json::json!({ "name": "Example Cloud" })).expect("accepted");
    assert_eq!(payload.as_value()["name"], "Example Cloud");
}

#[test]
fn an_oversized_payload_is_rejected() {
    let large = serde_json::json!({ "text": "x".repeat(MAX_PAYLOAD_BYTES) });
    assert!(ProposalPayload::new(large).is_err());
}

#[test]
fn a_deeply_nested_payload_is_rejected() {
    let mut value = serde_json::json!(null);
    for _ in 0..=MAX_PAYLOAD_DEPTH {
        value = serde_json::json!([value]);
    }
    assert!(ProposalPayload::new(value).is_err());
}

#[test]
fn the_bounds_apply_on_deserialization_too() {
    let large = serde_json::json!({ "text": "x".repeat(MAX_PAYLOAD_BYTES) });
    assert!(serde_json::from_value::<ProposalPayload>(large).is_err());
    let mut deep = serde_json::json!(null);
    for _ in 0..=MAX_PAYLOAD_DEPTH {
        deep = serde_json::json!([deep]);
    }
    assert!(serde_json::from_value::<ProposalPayload>(deep).is_err());
    let valid = serde_json::json!({ "ok": true });
    let parsed: ProposalPayload = serde_json::from_value(valid.clone()).expect("accepted");
    assert_eq!(parsed.as_value(), &valid);
}
