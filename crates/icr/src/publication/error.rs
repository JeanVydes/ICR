//! Why publication or verification failed.

use std::path::PathBuf;

use crate::{canonical::CanonicalError, ledger::ManifestError, registry::RegistryError};

/// Why a publication or verification failed.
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
    /// A published Registry record is invalid.
    #[error(transparent)]
    Registry(#[from] RegistryError),
    /// A file or directory could not be read, written, moved or removed.
    #[error("{path}: {source}")]
    Io {
        /// The path involved.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The publication lock could not be acquired.
    #[error("locking {path}: {source}")]
    Lock {
        /// The lock file.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// A staged artifact does not match its recorded digest.
    #[error("{path} does not match its recorded digest")]
    Corrupted {
        /// The artifact path.
        path: String,
    },
    /// The distribution directory exists but is not a directory.
    #[error("{path} is not a directory")]
    NotADirectory {
        /// The path.
        path: PathBuf,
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
    /// The manifest does not list an artifact the distribution requires.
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
    /// The distribution's artifacts together exceed the accepted bound.
    #[error("the distribution is larger than {limit} bytes")]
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
    /// An artifact resolves outside the publication directory.
    #[error("{path} escapes the publication directory")]
    OutsideDirectory {
        /// The artifact path.
        path: String,
    },
    /// The Registry's canonical digest is not the one the manifest records.
    #[error("the recorded dataset digest {recorded} does not match the Registry's {computed}")]
    DatasetDigestMismatch {
        /// The digest the manifest records.
        recorded: String,
        /// The digest computed from the published Registry.
        computed: String,
    },
    /// The publication reference names no existing generation.
    #[error("{path} has no published generation")]
    NoGeneration {
        /// The reference or generation path.
        path: PathBuf,
    },
    /// The publication reference is unreadable or malformed.
    #[error("{path} is not a valid publication reference")]
    InvalidReference {
        /// The reference path.
        path: PathBuf,
    },
    /// The output path has no file name to publish under.
    #[error("{path} is not a valid output path")]
    InvalidOutput {
        /// The output path.
        path: PathBuf,
    },
}
