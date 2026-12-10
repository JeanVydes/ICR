//! Why a dataset could not be loaded or validated.

use std::path::PathBuf;

use thiserror::Error;

use crate::identity::{ObservationId, OfferingId, SourceRevisionId, SurfaceId};

/// Why a dataset could not be loaded or validated.
#[derive(Debug, Error)]
pub enum RegistryError {
    /// A record could not be read.
    #[error("reading {path}: {source}")]
    Io {
        /// The record path.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// A record was larger than the accepted bound.
    #[error("{path} is larger than {limit} bytes")]
    RecordTooLarge {
        /// The record path.
        path: PathBuf,
        /// The accepted bound.
        limit: u64,
    },
    /// A record was not valid JSON, or did not match its type.
    #[error("parsing {path}: {source}")]
    Malformed {
        /// The record path.
        path: PathBuf,
        /// The parser's error.
        source: serde_json::Error,
    },
    /// A JSON object repeats a key, so its meaning would depend on order.
    #[error("{path} repeats the object key `{key}`")]
    DuplicateKey {
        /// The record path.
        path: PathBuf,
        /// The repeated key.
        key: String,
    },
    /// The dataset declares an unknown format.
    #[error("unsupported dataset format: {format}")]
    UnsupportedFormat {
        /// The declared format.
        format: String,
    },
    /// The dataset declares an unknown schema version.
    #[error("unsupported schema version: {version}")]
    UnsupportedSchemaVersion {
        /// The declared version.
        version: String,
    },
    /// A record's identity field disagrees with its file location.
    #[error("{path} declares a different identity: {declared}")]
    KeyMismatch {
        /// The record location.
        path: String,
        /// The identity the record declares.
        declared: String,
    },
    /// A record references something the dataset does not contain.
    #[error("{from} references missing {to}")]
    MissingReference {
        /// The referring record.
        from: String,
        /// The absent target.
        to: String,
    },
    /// An offering binds a surface that belongs to another provider.
    #[error(
        "offering {offering} binds surface {surface} of another provider ({offering_provider} vs {surface_provider})"
    )]
    ProviderMismatch {
        /// The offering.
        offering: OfferingId,
        /// The surface.
        surface: SurfaceId,
        /// The offering's provider.
        offering_provider: String,
        /// The surface's provider.
        surface_provider: String,
    },
    /// An offering binds the same surface twice.
    #[error("offering {offering} binds surface {surface} more than once")]
    DuplicateBinding {
        /// The offering.
        offering: OfferingId,
        /// The repeated surface.
        surface: SurfaceId,
    },
    /// Two records declare the same identity.
    #[error("duplicate identity in {path}")]
    DuplicateIdentity {
        /// The later record.
        path: String,
    },
    /// An offering binds no surface, so nothing can resolve it.
    #[error("offering {offering} binds no surface")]
    UnboundOffering {
        /// The offering.
        offering: OfferingId,
    },
    /// A record names an evidence source or observation the dataset lacks.
    #[error("{from} references missing evidence {to}")]
    MissingEvidence {
        /// The referring record.
        from: String,
        /// The absent evidence.
        to: String,
    },
    /// A source revision names a source the dataset lacks.
    #[error("source revision {revision} references missing source {source_id}")]
    MissingSource {
        /// The revision.
        revision: SourceRevisionId,
        /// The absent source, as written.
        source_id: String,
    },
    /// A contract asserts incompatible payloads of one quirk category.
    #[error("contract {contract} has incompatible quirks: {detail}")]
    IncompatibleQuirks {
        /// The contract.
        contract: crate::identity::ContractId,
        /// The conflict.
        detail: String,
    },
    /// An observation assertion has an empty identifier.
    #[error("observation {observation} has an assertion with an empty identifier")]
    EmptyAssertion {
        /// The observation.
        observation: ObservationId,
    },
    /// An evidence index key disagrees with the record's own identity.
    #[error("evidence record {path} declares a different identity: {declared}")]
    EvidenceKeyMismatch {
        /// The record location.
        path: String,
        /// The identity the record declares.
        declared: String,
    },
}
