//! Live provider probes, evidence records, and SDK probe reports.

mod evidence;
mod raw;
mod sdk;

pub use evidence::evidence_index;
pub use raw::{probe_subq_chat, probe_subq_responses};
pub use sdk::probe_subq_norte_chat;

use serde::{Deserialize, Serialize};

/// Direct synthetic provider response with native JSON bodies and no auth headers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveProbeReport {
    /// The raw endpoint path.
    pub endpoint: String,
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

/// Result of a separate Norte SDK integration probe. It is not a raw wire
/// observation and carries no authority about provider behavior by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkProbeReport {
    /// The model and wire exercised through Norte.
    pub scope: String,
    /// Whether the SDK returned a complete stream.
    pub completed: bool,
    /// Number of accumulated output parts.
    pub output_parts: usize,
    /// Token accounting provided by Norte's decoder, if present.
    pub input_tokens: Option<u64>,
    /// Token accounting provided by Norte's decoder, if present.
    pub output_tokens: Option<u64>,
}

/// Errors from bounded raw provider probing. Error values never include request
/// headers or credentials.
#[derive(Debug, thiserror::Error)]
pub enum SubqProbeError {
    /// The configured credential is absent.
    #[error("SubQ credential is empty")]
    MissingCredential,
    /// The fixed `SubQ` destination could not be built.
    #[error("invalid fixed SubQ URL")]
    Url,
    /// Norte transport construction or execution failed.
    #[error("SubQ transport failed")]
    Transport,
    /// Response body exceeded the probe's hard limit.
    #[error("SubQ response exceeded the 1 MiB bound")]
    ResponseTooLarge,
    /// A successful response did not contain valid JSON.
    #[error("SubQ returned malformed JSON")]
    InvalidJson,
    /// Norte could not configure or consume the SDK integration probe.
    #[error("Norte SDK probe failed")]
    Sdk,
}
