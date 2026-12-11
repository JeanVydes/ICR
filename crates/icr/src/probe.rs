//! Verification probes: reproducible observations of an inference API.
//!
//! Two evidentiary classes exist and are never conflated:
//!
//! - A **raw protocol probe** observes what the provider's wire does,
//!   independently of any codec being evaluated. It is the evidence that a
//!   documented behavior is real.
//! - An **SDK integration probe** observes whether a particular client
//!   implementation interoperates with that behavior. It is not evidence that
//!   the wire behaves as documented: it tests the client.
//!
//! A probe specification is versioned and complete before execution: what it
//! targets, what it sends, what it expects, and within which budget. An
//! outcome is never inferred from a request alone: a refused request, a rate
//! limit or a timeout is not evidence that a capability is unsupported.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

mod execute;
mod live;

pub use execute::{ProbeAssertion, ProbeReport, RecordedResponse, assertions_by_name, execute};
pub use live::{
    LiveProbeReport, SdkProbeReport, SubqProbeError, evidence_index, probe_subq_chat,
    probe_subq_norte_chat, probe_subq_responses,
};

use crate::identity::ProbeId;

/// What class of evidence a probe produces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProbeClass {
    /// Observes the provider's wire directly.
    RawProtocol,
    /// Observes whether a client implementation interoperates.
    SdkIntegration,
}

/// A versioned, reproducible verification procedure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProbeSpec {
    /// The stable probe identity.
    pub id: ProbeId,
    /// The specification's own version.
    pub version: String,
    /// What kind of evidence it produces.
    pub class: ProbeClass,
    /// The operation it targets.
    pub operation: norte_types::InferenceOperation,
    /// The API surface it targets, by identity.
    pub surface: String,
    /// The request it sends, as the wire document.
    pub request: serde_json::Value,
    /// What it asserts about the response, by assertion name.
    pub expectations: BTreeMap<String, Expectation>,
    /// The most requests it may send.
    pub max_requests: u32,
    /// The most bytes it may read from one response.
    pub max_response_bytes: u64,
    /// How long one request may take, in milliseconds.
    pub timeout_ms: u64,
}

/// What one assertion expects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Expectation {
    /// The response status is exactly this.
    Status {
        /// The expected status code.
        code: u16,
    },
    /// The response body contains this JSON Pointer with this value.
    JsonPointer {
        /// The pointer, RFC 6901.
        pointer: String,
        /// The expected value.
        value: serde_json::Value,
    },
    /// The stream frames are delimited as declared.
    StreamFraming {
        /// The expected framing name.
        framing: String,
    },
}

/// The result of one probe, which is evidence of a specific kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ProbeOutcome {
    /// Every assertion held.
    Verified,
    /// An assertion was evaluated and did not hold.
    Contradicted {
        /// The failing assertion.
        assertion: String,
        /// What was observed instead.
        observed: String,
    },
    /// The probe could not establish anything either way.
    Inconclusive {
        /// Why.
        reason: String,
    },
    /// The provider does not implement what the probe exercises.
    UnsupportedProbe,
    /// The request itself was invalid.
    InvalidRequest {
        /// Why.
        reason: String,
    },
    /// The provider rejected the credentials.
    AuthenticationFailure,
    /// The credentials are valid but not permitted for this operation.
    PermissionFailure,
    /// The provider asked to slow down.
    RateLimited,
    /// The network failed before an answer arrived.
    NetworkFailure {
        /// What failed.
        reason: String,
    },
    /// No answer arrived within the deadline.
    Timeout,
    /// The request budget was spent.
    BudgetExhausted,
    /// The provider is unavailable, which says nothing about the feature.
    ProviderUnavailable,
    /// The provider answered in a way the specification does not describe.
    UnexpectedProtocolBehavior {
        /// What was observed.
        detail: String,
    },
}

impl ProbeOutcome {
    /// Whether this outcome is positive evidence for the probed behavior.
    ///
    /// Only a verified outcome is. A contradiction is evidence against, and
    /// every other outcome is evidence of nothing.
    #[must_use]
    pub const fn is_positive_evidence(&self) -> bool {
        matches!(self, Self::Verified)
    }

    /// Whether this outcome says the capability is unsupported.
    ///
    /// Only an explicit unsupported answer does. A rate limit, a timeout, an
    /// outage or a failed request is not a missing capability.
    #[must_use]
    pub const fn says_unsupported(&self) -> bool {
        matches!(self, Self::UnsupportedProbe)
    }
}
