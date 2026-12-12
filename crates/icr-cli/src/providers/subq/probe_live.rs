//! SubQ-specific raw HTTP, documentation and Norte SDK probes.

mod cases;
mod documentation;
mod evidence;
mod raw;
mod sdk;

pub use cases::probe_subq_extended;
pub use documentation::probe_subq_documentation;
pub use evidence::evidence_index;
pub use raw::{probe_subq_chat, probe_subq_responses};
pub use sdk::{probe_subq_norte_chat, probe_subq_norte_responses};

pub use icr::probe::{LiveProbeReport, SdkProbeReport};

/// Errors from bounded `SubQ` probes; values never include credentials or bodies.
#[derive(Debug, thiserror::Error)]
pub enum SubqProbeError {
    /// The configured credential is absent.
    #[error("SubQ credential is empty")]
    MissingCredential,
    /// The fixed `SubQ` destination could not be built.
    #[error("invalid fixed SubQ URL")]
    Url,
    /// Provider transport failed.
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
