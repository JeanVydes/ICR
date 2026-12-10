//! Why a dataset could not be loaded or validated.

use std::path::PathBuf;

use thiserror::Error;

use crate::identity::{OfferingId, SurfaceId};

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
}
