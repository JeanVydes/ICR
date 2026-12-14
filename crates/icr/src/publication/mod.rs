//! Deterministic generation and verification of Registry snapshots.
//!
//! A snapshot is a projection of one authoritative Registry revision, never
//! another source of knowledge. Generation is deterministic; verification
//! checks the manifest, artifact digests and Registry graph. Storing, distributing
//! and serving snapshot files are responsibilities of the surrounding system.

mod artifact;
mod error;
mod generate;
mod verify;

pub use error::PublicationError;
pub use generate::{GENERATOR_VERSION, generate, generate_with_artifacts};
pub use verify::{
    MAX_ARTIFACT_BYTES, MAX_ARTIFACTS, MAX_DISTRIBUTION_BYTES, MAX_MANIFEST_BYTES, verify,
};

use crate::ledger::{SnapshotArtifact, SnapshotManifest};

/// A deterministic snapshot held in memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// The manifest, excluding itself from the artifacts.
    pub manifest: SnapshotManifest,
    /// The artifacts, including the manifest's own file, in path order.
    pub artifacts: Vec<SnapshotArtifact>,
}
