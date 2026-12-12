//! Provider-neutral report shapes emitted by live raw and SDK probes.

use serde::{Deserialize, Serialize};

/// Direct synthetic provider response with native JSON bodies and no auth headers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveProbeReport {
    /// Stable identity of the probe case.
    pub probe_id: String,
    /// Assertions that were evaluated or left inconclusive.
    pub expected_assertions: Vec<String>,
    /// The raw endpoint path.
    pub endpoint: String,
    /// Model id when the operation is model-specific; absent for provider resources.
    pub model_id: Option<String>,
    /// Wire or API family observed.
    pub wire: String,
    /// Provider status code.
    pub status: u16,
    /// Observation outcome classification.
    pub classification: String,
    /// SHA-256 digest of the exact response bytes.
    pub response_sha256: String,
    /// Digest of the exact synthetic HTTP request body.
    pub request_sha256: String,
    /// Native JSON request body; no authorization headers are present.
    pub request: serde_json::Value,
    /// Native JSON response body before SDK decoding.
    pub response: serde_json::Value,
    /// Base64-encoded request evidence bytes, without authentication headers.
    pub request_evidence_base64: String,
    /// Base64-encoded exact response body bytes, including stream framing when used.
    pub response_evidence_base64: String,
    /// Provider, model and wire scope for this observation.
    pub scope: String,
    /// The UTC time the live request was executed.
    pub observed_at: String,
    /// Parsed response fields useful to verify contract structure.
    pub checks: Vec<String>,
    /// Provider request ID, when present.
    pub request_id: Option<String>,
    /// Cleanup result for a provider resource created by this probe.
    pub resource_cleanup: Option<String>,
}

/// Result of a separate SDK integration probe; it is not wire evidence by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkProbeReport {
    /// The model and wire exercised through the SDK adapter.
    pub scope: String,
    /// Whether the SDK returned a complete stream.
    pub completed: bool,
    /// Whether concatenated assistant text exactly matched the synthetic expected answer.
    pub output_matches_expectation: bool,
    /// Number of accumulated output parts.
    pub output_parts: usize,
    /// Token accounting provided by the SDK decoder, if present.
    pub input_tokens: Option<u64>,
    /// Token accounting provided by the SDK decoder, if present.
    pub output_tokens: Option<u64>,
    /// Cleanup result for a provider resource created by the probe.
    pub resource_cleanup: Option<String>,
}
