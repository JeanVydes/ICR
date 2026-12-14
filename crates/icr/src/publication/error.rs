//! Why snapshot generation or verification failed.

use std::path::PathBuf;

use crate::{canonical::CanonicalError, ledger::ManifestError, registry::RegistryError};

/// Why snapshot generation or verification failed.
///
/// Every variant names the path involved. A failure never erases the error that
/// caused it: an I/O failure keeps its [`std::io::Error`] source.
#[derive(Debug, thiserror::Error)]
pub enum PublicationError {
    /// The Registry has no canonical form.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
    /// The manifest is invalid.
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    /// A snapshot Registry record is invalid.
    #[error(transparent)]
    Registry(#[from] RegistryError),
    /// A file could not be read.
    #[error("{path}: {source}")]
    Io {
        /// The path involved.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// A snapshot artifact does not match its recorded digest.
    #[error("{path} does not match its recorded digest")]
    Corrupted {
        /// The artifact path.
        path: String,
    },
    /// An artifact path is a directory rather than a file.
    #[error("{path} is not a file")]
    NotAFile {
        /// The artifact path.
        path: String,
    },
    /// The manifest was written by an unknown format version.
    #[error("unsupported manifest version: {version}")]
    UnsupportedManifestVersion {
        /// The declared version.
        version: String,
    },
    /// The manifest declares a record schema this build does not understand.
    #[error("unsupported schema version: {version}")]
    UnsupportedSchemaVersion {
        /// The declared version.
        version: String,
    },
    /// The manifest does not list an artifact the snapshot requires.
    #[error("the manifest does not list the required artifact {path}")]
    MissingArtifact {
        /// The required artifact path.
        path: String,
    },
    /// The manifest lists one path more than once.
    #[error("the manifest lists {path} more than once")]
    DuplicateArtifact {
        /// The repeated path.
        path: String,
    },
    /// The manifest lists more artifacts than accepted.
    #[error("the manifest lists {count} artifacts, more than the limit of {limit}")]
    TooManyArtifacts {
        /// The listed count.
        count: usize,
        /// The accepted bound.
        limit: usize,
    },
    /// The snapshot's artifacts together exceed the accepted bound.
    #[error("the snapshot is larger than {limit} bytes")]
    DistributionTooLarge {
        /// The accepted bound.
        limit: u64,
    },
    /// An artifact is larger than the accepted bound.
    #[error("{path} is larger than {limit} bytes")]
    ArtifactTooLarge {
        /// The artifact path.
        path: String,
        /// The accepted bound.
        limit: u64,
    },
    /// An artifact resolves outside the snapshot directory.
    #[error("{path} escapes the snapshot directory")]
    OutsideDirectory {
        /// The artifact path.
        path: String,
    },
    /// The Registry's canonical digest is not the one the manifest records.
    #[error("the recorded dataset digest {recorded} does not match the Registry's {computed}")]
    DatasetDigestMismatch {
        /// The digest the manifest records.
        recorded: String,
        /// The digest computed from the snapshot Registry.
        computed: String,
    },
}
