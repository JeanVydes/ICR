//! Evaluating a recorded observation against a probe specification.
//!
//! The evaluator compares a [`ProbeSpec`] with an observed response and
//! produces an outcome that says exactly what was established. It never
//! upgrades a failure into support: an authentication failure, a rate limit, a
//! timeout or an unexpected shape is reported as itself.
//!
//! A live provider is not needed to test the architecture: a fixture response
//! exercises the same evaluation path that a real response would, and loopback
//! transport tests exercise the protocol without paid credentials.

use std::collections::BTreeMap;

use crate::{
    evidence::AssertionOutcome,
    probe::{Expectation, ProbeOutcome, ProbeSpec},
};

/// An observed provider response recorded for later evaluation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// The HTTP status.
    pub status: u16,
    /// The parsed body, when it is JSON.
    pub body: serde_json::Value,
    /// The framing of a stream body, when it was streamed.
    pub framing: Option<String>,
}

/// One assertion and what it concluded.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct EvaluatedAssertion {
    /// The assertion name from the specification.
    pub assertion: String,
    /// What was concluded.
    pub outcome: AssertionOutcome,
}

/// The evaluation of a probe specification against one observation.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ObservationEvaluation {
    /// The probe's identity.
    pub probe: crate::identity::ProbeId,
    /// The overall outcome.
    pub outcome: ProbeOutcome,
    /// Every assertion that was evaluated, in name order.
    pub assertions: Vec<EvaluatedAssertion>,
}

/// Evaluates `spec` against `response` without performing network activity.
///
/// Every declared assertion is evaluated; the first contradiction decides the
/// outcome, since one failing assertion already refutes the expectation.
#[must_use]
pub fn evaluate_observation(spec: &ProbeSpec, response: &Observation) -> ObservationEvaluation {
    let mut assertions = Vec::new();
    let mut outcome = ProbeOutcome::Verified;
    for (name, expectation) in &spec.expectations {
        let (assertion_outcome, overall) = evaluate(expectation, response);
        if overall != ProbeOutcome::Verified && outcome == ProbeOutcome::Verified {
            outcome = overall;
        }
        assertions.push(EvaluatedAssertion {
            assertion: name.clone(),
            outcome: assertion_outcome,
        });
    }
    ObservationEvaluation {
        probe: spec.id.clone(),
        outcome,
        assertions,
    }
}

/// Evaluates one expectation, returning its assertion outcome and any
/// overall outcome it establishes.
fn evaluate(expectation: &Expectation, response: &Observation) -> (AssertionOutcome, ProbeOutcome) {
    match expectation {
        Expectation::Status { code } => {
            if response.status == *code {
                (AssertionOutcome::Passed, ProbeOutcome::Verified)
            } else {
                let overall = classify_status(response.status);
                (
                    AssertionOutcome::Failed {
                        reason: format!("expected status {code}, observed {}", response.status),
                    },
                    overall,
                )
            }
        }
        Expectation::JsonPointer { pointer, value } => match resolve(&response.body, pointer) {
            Some(observed) if observed == value => {
                (AssertionOutcome::Passed, ProbeOutcome::Verified)
            }
            Some(observed) => (
                AssertionOutcome::Failed {
                    reason: format!("at {pointer}: expected {value}, observed {observed}"),
                },
                ProbeOutcome::Contradicted {
                    assertion: pointer.clone(),
                    observed: observed.to_string(),
                },
            ),
            None => (
                AssertionOutcome::Inconclusive {
                    reason: format!("{pointer} is absent from the response"),
                },
                ProbeOutcome::Inconclusive {
                    reason: format!("{pointer} is absent from the response"),
                },
            ),
        },
        Expectation::StreamFraming { framing } => match &response.framing {
            Some(observed) if observed == framing => {
                (AssertionOutcome::Passed, ProbeOutcome::Verified)
            }
            Some(observed) => (
                AssertionOutcome::Failed {
                    reason: format!("expected framing {framing}, observed {observed}"),
                },
                ProbeOutcome::Contradicted {
                    assertion: "stream_framing".to_owned(),
                    observed: observed.clone(),
                },
            ),
            None => (
                AssertionOutcome::Skipped {
                    reason: "the response was not streamed".to_owned(),
                },
                ProbeOutcome::Inconclusive {
                    reason: "the response was not streamed".to_owned(),
                },
            ),
        },
    }
}

/// What a status alone establishes.
///
/// A refusal is classified by what it says, never as a missing capability.
fn classify_status(status: u16) -> ProbeOutcome {
    match status {
        401 => ProbeOutcome::AuthenticationFailure,
        403 => ProbeOutcome::PermissionFailure,
        404 | 405 | 501 => ProbeOutcome::UnsupportedProbe,
        400 | 422 => ProbeOutcome::InvalidRequest {
            reason: format!("the provider rejected the request with {status}"),
        },
        408 | 504 => ProbeOutcome::Timeout,
        429 => ProbeOutcome::RateLimited,
        500..=599 => ProbeOutcome::ProviderUnavailable,
        other => ProbeOutcome::UnexpectedProtocolBehavior {
            detail: format!("unexpected status {other}"),
        },
    }
}

/// The value at an RFC 6901 pointer, if it exists.
fn resolve<'a>(document: &'a serde_json::Value, pointer: &str) -> Option<&'a serde_json::Value> {
    let mut current = document;
    for segment in pointer.split('/').skip(1) {
        let segment = segment.replace("~1", "/").replace("~0", "~");
        current = match current {
            serde_json::Value::Object(fields) => fields.get(&segment)?,
            serde_json::Value::Array(items) => {
                items.get(crate::integration::parse_index(&segment)?)?
            }
            serde_json::Value::Null
            | serde_json::Value::Bool(_)
            | serde_json::Value::Number(_)
            | serde_json::Value::String(_) => return None,
        };
    }
    Some(current)
}

/// The assertions of a report keyed by name, for lookup in tests and callers.
#[must_use]
pub fn evaluations_by_name(report: &ObservationEvaluation) -> BTreeMap<&str, &AssertionOutcome> {
    report
        .assertions
        .iter()
        .map(|assertion| (assertion.assertion.as_str(), &assertion.outcome))
        .collect()
}
