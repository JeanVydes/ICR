//! Probe execution against recorded responses.
//!
//! A probe's outcome is evidence of one specific kind. These cases pin the
//! distinctions that matter: a failure is never a missing capability, and an
//! absent value is never a contradiction.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use std::collections::BTreeMap;

use icr::{
    evidence::AssertionOutcome,
    probe::{
        Expectation, Observation, ProbeClass, ProbeOutcome, ProbeSpec, evaluate_observation,
        evaluations_by_name,
    },
};

/// A probe specification with `expectations`.
fn spec(expectations: BTreeMap<String, Expectation>) -> ProbeSpec {
    ProbeSpec {
        id: "generation/stream".parse().expect("valid"),
        version: "1".to_owned(),
        class: ProbeClass::RawProtocol,
        operation: norte::InferenceOperation::Generation,
        surface: "example-cloud/chat".to_owned(),
        request: serde_json::json!({}),
        expectations,
        max_requests: 1,
        max_response_bytes: 1024,
        timeout_ms: 1000,
    }
}

/// A status expectation named `status`.
fn status(code: u16) -> BTreeMap<String, Expectation> {
    BTreeMap::from([("status".to_owned(), Expectation::Status { code })])
}

/// A recorded response with `status`.
fn response(status: u16) -> Observation {
    Observation {
        status,
        body: serde_json::json!({}),
        framing: None,
    }
}

#[test]
fn a_matching_response_is_verified() {
    let report = evaluate_observation(&spec(status(200)), &response(200));
    assert_eq!(report.outcome, ProbeOutcome::Verified);
    assert!(report.outcome.is_positive_evidence());
}

#[test]
fn a_rate_limit_is_not_an_unsupported_capability() {
    let report = evaluate_observation(&spec(status(200)), &response(429));
    assert_eq!(report.outcome, ProbeOutcome::RateLimited);
    assert!(!report.outcome.says_unsupported());
    assert!(!report.outcome.is_positive_evidence());
}

#[test]
fn an_authentication_failure_is_not_an_unsupported_capability() {
    let report = evaluate_observation(&spec(status(200)), &response(401));
    assert_eq!(report.outcome, ProbeOutcome::AuthenticationFailure);
    assert!(!report.outcome.says_unsupported());
}

#[test]
fn a_provider_outage_is_not_an_unsupported_capability() {
    let report = evaluate_observation(&spec(status(200)), &response(503));
    assert_eq!(report.outcome, ProbeOutcome::ProviderUnavailable);
    assert!(!report.outcome.says_unsupported());
}

#[test]
fn an_explicit_refusal_of_the_route_is_unsupported() {
    let report = evaluate_observation(&spec(status(200)), &response(404));
    assert_eq!(report.outcome, ProbeOutcome::UnsupportedProbe);
    assert!(report.outcome.says_unsupported());
}

#[test]
fn a_timeout_is_not_a_contradiction() {
    let report = evaluate_observation(&spec(status(200)), &response(408));
    assert_eq!(report.outcome, ProbeOutcome::Timeout);
    assert!(!matches!(report.outcome, ProbeOutcome::Contradicted { .. }));
}

#[test]
fn a_different_value_contradicts_the_expectation() {
    let expectations = BTreeMap::from([(
        "context".to_owned(),
        Expectation::JsonPointer {
            pointer: "/data/context_window".to_owned(),
            value: serde_json::json!(131_072),
        },
    )]);
    let mut recorded = response(200);
    recorded.body = serde_json::json!({ "data": { "context_window": 65536 } });
    let report = evaluate_observation(&spec(expectations), &recorded);
    assert!(matches!(report.outcome, ProbeOutcome::Contradicted { .. }));
    assert!(matches!(
        evaluations_by_name(&report).get("context"),
        Some(AssertionOutcome::Failed { .. })
    ));
}

#[test]
fn an_absent_value_is_inconclusive_not_a_contradiction() {
    let expectations = BTreeMap::from([(
        "context".to_owned(),
        Expectation::JsonPointer {
            pointer: "/data/context_window".to_owned(),
            value: serde_json::json!(131_072),
        },
    )]);
    let report = evaluate_observation(&spec(expectations), &response(200));
    assert!(matches!(report.outcome, ProbeOutcome::Inconclusive { .. }));
    assert!(matches!(
        evaluations_by_name(&report).get("context"),
        Some(AssertionOutcome::Inconclusive { .. })
    ));
}

#[test]
fn a_non_streamed_response_skips_the_framing_assertion() {
    let expectations = BTreeMap::from([(
        "framing".to_owned(),
        Expectation::StreamFraming {
            framing: "sse".to_owned(),
        },
    )]);
    let report = evaluate_observation(&spec(expectations), &response(200));
    assert!(matches!(
        evaluations_by_name(&report).get("framing"),
        Some(AssertionOutcome::Skipped { .. })
    ));
}
